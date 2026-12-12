
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::OnceLock;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::{watch, Notify};
use tracing::{debug, warn};

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Workspace {
    pub id: i32,
    pub name: String,
    pub windows: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    pub address: String,
    pub class: String,
    pub title: String,
    pub workspace_id: i32,
    pub focused: bool,
    pub pid: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub workspaces: Vec<Workspace>,
    pub active: i32,
    pub title: String,
    pub windows: Vec<Window>,
}

#[derive(Deserialize, Default)]
struct ClientWorkspace {
    #[serde(default)]
    id: i32,
}

#[derive(Deserialize)]
struct Client {
    address: String,
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    mapped: bool,
    #[serde(default)]
    workspace: ClientWorkspace,
    #[serde(default)]
    pid: i32,
}

pub fn parse_clients(json: &str, focused: &str) -> Vec<Window> {
    let Ok(list) = serde_json::from_str::<Vec<Client>>(json) else { return Vec::new() };
    let mut out: Vec<Window> = list
        .into_iter()
        .filter(|c| c.mapped && !c.title.trim().is_empty() && !c.address.is_empty())
        .map(|c| Window {
            focused: !focused.is_empty() && c.address == focused,
            address: c.address,
            class: c.class,
            title: c.title,
            workspace_id: c.workspace.id,
            pid: c.pid,
        })
        .collect();
    out.sort_by(|a, b| {
        a.focused
            .cmp(&b.focused)
            .then(a.workspace_id.cmp(&b.workspace_id))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    out
}

pub fn socket_dir() -> Option<PathBuf> {
    let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(crate::config::runtime_dir().join("hypr").join(sig))
}

async fn request(cmd: &str) -> std::io::Result<String> {
    let dir = socket_dir().ok_or_else(|| std::io::Error::other("no hyprland instance"))?;
    let mut s = UnixStream::connect(dir.join(".socket.sock")).await?;
    s.write_all(cmd.as_bytes()).await?;
    let mut out = String::new();
    s.read_to_string(&mut out).await?;
    Ok(out)
}

async fn active_window() -> (String, String) {
    let Ok(json) = request("j/activewindow").await else { return Default::default() };
    #[derive(Deserialize, Default)]
    struct W { title: Option<String>, address: Option<String> }
    let w = serde_json::from_str::<W>(&json).unwrap_or_default();
    (w.title.unwrap_or_default(), w.address.unwrap_or_default())
}

async fn clients(focused: &str) -> Vec<Window> {
    let Ok(json) = request("j/clients").await else { return Vec::new() };
    parse_clients(&json, focused)
}

pub fn parse_workspaces(json: &str) -> Vec<Workspace> {
    let mut ws: Vec<Workspace> = serde_json::from_str::<Vec<Workspace>>(json).unwrap_or_default().into_iter().filter(|w| !w.name.starts_with("special:")).collect();
    ws.sort_by_key(|w| w.id);
    ws
}

async fn snapshot() -> State {
    let mut st = State::default();
    if let Ok(json) = request("j/workspaces").await {
        st.workspaces = parse_workspaces(&json);
    }
    if let Ok(json) = request("j/activeworkspace").await {
        if let Ok(w) = serde_json::from_str::<Workspace>(&json) {
            st.active = w.id;
        }
    }
    let (title, focused) = active_window().await;
    st.title = title;
    st.windows = clients(&focused).await;
    st
}

pub async fn screens() -> Vec<String> {
    request("j/monitors").await.map(|json| screen_names(&json)).unwrap_or_default()
}

pub fn screen_names(json: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Monitor {
        name: String,
    }
    let mut names: Vec<String> = serde_json::from_str::<Vec<Monitor>>(json).unwrap_or_default().into_iter().map(|m| m.name).filter(|n| n != "FALLBACK").collect();
    names.sort();
    names
}

fn kick() -> &'static Notify {
    static KICK: OnceLock<Notify> = OnceLock::new();
    KICK.get_or_init(Notify::new)
}

pub async fn refresh() {
    kick().notify_one();
}

fn output_gone() -> &'static Notify {
    static GONE: OnceLock<Notify> = OnceLock::new();
    GONE.get_or_init(Notify::new)
}

pub async fn output_recreated() {
    output_gone().notified().await;
}

#[derive(Debug, PartialEq, Eq)]
enum Heard {
    Nothing,
    Windows,
    Layout,
    OutputGone,
}

fn heard(line: &str) -> Heard {
    match line.split(">>").next().unwrap_or("") {
        "monitoradded" => Heard::OutputGone,
        "activelayout" => Heard::Layout,
        "workspace" | "workspacev2" | "focusedmon" | "activewindow" | "activewindowv2" | "createworkspace"
        | "destroyworkspace" | "openwindow" | "closewindow" | "movewindow" | "movewindowv2" | "windowtitle"
        | "windowtitlev2" | "monitorremoved" | "monitorremovedv2" => Heard::Windows,
        _ => Heard::Nothing,
    }
}

pub fn spawn() -> watch::Receiver<State> {
    let (tx, rx) = watch::channel(State::default());
    tokio::spawn(async move {
        let _ = tx.send(snapshot().await);
        let Some(dir) = socket_dir() else {
            warn!("HYPRLAND_INSTANCE_SIGNATURE unset; workspace module idle");
            return;
        };
        let Ok(sock) = UnixStream::connect(dir.join(".socket2.sock")).await else {
            warn!("cannot connect to hyprland event socket");
            return;
        };
        let mut lines = BufReader::new(sock).lines();
        loop {
            let worth = tokio::select! {
                _ = kick().notified() => true,
                line = lines.next_line() => match line {
                    Ok(Some(line)) => {
                        debug!(%line, "hypr event");
                        match heard(&line) {
                            Heard::OutputGone => {
                                warn!(%line, "output recreated; layer surfaces are gone, asking the shell to exit so the runner restarts it");
                                output_gone().notify_one();
                                false
                            }
                            Heard::Layout => {
                                crate::keyboard::kick();
                                false
                            }
                            Heard::Windows => true,
                            Heard::Nothing => false,
                        }
                    }
                    _ => break,
                },
            };
            if worth && tx.send(snapshot().await).is_err() {
                break;
            }
        }
    });
    rx
}

pub fn lua_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn workspace_dispatcher(id: i32) -> String {
    format!("hl.dsp.focus({{ workspace = {id} }})")
}

fn window_dispatcher(address: &str) -> String {
    format!("hl.dsp.focus({{ window = {} }})", lua_string(&format!("address:{address}")))
}

fn exec_dispatcher(command: &str) -> String {
    format!("hl.dsp.exec_cmd({})", lua_string(command))
}

fn dispatched(dispatcher: &str, reply: std::io::Result<String>) -> bool {
    match reply {
        Ok(reply) if reply.trim() == "ok" => true,
        Ok(reply) => {
            warn!(dispatcher, reply = reply.trim(), "hyprland refused the dispatch");
            false
        }
        Err(error) => {
            warn!(dispatcher, %error, "hyprland never answered the dispatch");
            false
        }
    }
}

async fn dispatch(dispatcher: String) -> bool {
    let reply = request(&format!("dispatch {dispatcher}")).await;
    dispatched(&dispatcher, reply)
}

pub fn exec(command: &str) -> bool {
    let dispatcher = exec_dispatcher(command);
    let reply = std::process::Command::new("hyprctl")
        .args(["dispatch", &dispatcher])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
    dispatched(&dispatcher, reply)
}

pub async fn switch_workspace(id: i32) {
    dispatch(workspace_dispatcher(id)).await;
}

pub async fn focus_window(address: String) {
    dispatch(window_dispatcher(&address)).await;
}

fn pick_by_pid(windows: &[Window], pid: u32) -> Option<&Window> {
    let mut matches = windows.iter().filter(|w| w.pid as u32 == pid);
    let first = matches.next()?;
    Some(matches.fold(first, |best, w| if w.focused && !best.focused { w } else { best }))
}

pub async fn focus_pid(pid: u32) -> bool {
    let (_, focused) = active_window().await;
    let windows = clients(&focused).await;
    let Some(window) = pick_by_pid(&windows, pid) else {
        warn!(pid, "no hyprland window owned by this pid");
        return false;
    };
    focus_window(window.address.clone()).await;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENTS: &str = r#"[
        {"address":"0xaaa","mapped":true,"class":"firefox","title":"Bugzilla - Mozilla Firefox","workspace":{"id":2,"name":"2"},"pid":2934},
        {"address":"0xbbb","mapped":true,"class":"foot","title":"~/proj/uxivil","workspace":{"id":1,"name":"1"},"pid":1001},
        {"address":"0xccc","mapped":true,"class":"Alacritty","title":"","workspace":{"id":1,"name":"1"},"pid":1002},
        {"address":"0xddd","mapped":false,"class":"steam","title":"Steam","workspace":{"id":3,"name":"3"},"pid":1003},
        {"address":"0xeee","mapped":true,"class":"foot","title":"btop","workspace":{"id":1,"name":"1"},"pid":1004}
    ]"#;

    #[test]
    fn the_screens_are_named_by_the_compositor_and_its_stand_in_is_not_one() {
        let json = r#"[{"id":1,"name":"HDMI-A-1","description":"TV"},{"id":0,"name":"DP-1","description":"Desk"},{"id":2,"name":"FALLBACK"}]"#;
        assert_eq!(screen_names(json), ["DP-1", "HDMI-A-1"]);
        assert!(screen_names("not json").is_empty());
        assert_eq!(heard("monitorremoved>>DP-1"), Heard::Windows, "a screen leaving shortens the list without a restart");
    }

    #[test]
    fn one_event_stream_feeds_both_the_windows_and_the_keyboard_layout() {
        for line in ["workspace>>2", "workspacev2>>2,two", "focusedmon>>DP-1,2", "activewindow>>foot,btop", "activewindowv2>>0xbbb", "createworkspace>>4", "destroyworkspace>>4", "openwindow>>0xaaa,1,foot,btop", "closewindow>>0xaaa", "movewindow>>0xaaa,2", "movewindowv2>>0xaaa,2,two", "windowtitle>>0xaaa", "windowtitlev2>>0xaaa,btop"] {
            assert_eq!(heard(line), Heard::Windows, "{line:?} changes what the island draws");
        }
        assert_eq!(heard("activelayout>>AT Translated Set 2 keyboard,English (US)"), Heard::Layout, "the layout badge is fed by this same socket");
        assert_eq!(heard("monitoradded>>DP-1"), Heard::OutputGone);
        for line in ["", ">>", "submap>>resize", "screencast>>1,0", "configreloaded>>", "workspacev>>2", "urgent>>0xaaa", "activelayou>>x"] {
            assert_eq!(heard(line), Heard::Nothing, "{line:?} is not worth a round trip to hyprctl");
        }
    }

    #[test]
    fn a_special_workspace_is_hidden_by_design_and_never_offered_as_a_desk() {
        let json = r#"[{"id":2,"name":"2","windows":4},{"id":-98,"name":"special:mail","windows":1},{"id":-1337,"name":"dev","windows":1},{"id":1,"name":"1","windows":0}]"#;
        let ids: Vec<i32> = parse_workspaces(json).iter().map(|w| w.id).collect();
        assert_eq!(ids, [-1337, 1, 2], "a scratchpad is left out; a named workspace, negative id and all, is a desk like any other");
        assert!(parse_workspaces("not json").is_empty());
    }

    #[test]
    fn an_untitled_or_unmapped_client_is_not_a_window() {
        let ws = parse_clients(CLIENTS, "");
        let addrs: Vec<&str> = ws.iter().map(|w| w.address.as_str()).collect();
        assert!(!addrs.contains(&"0xccc"), "a client with an empty title is skipped");
        assert!(!addrs.contains(&"0xddd"), "an unmapped client is skipped");
        assert_eq!(ws.len(), 3);
        assert_eq!(ws[0].class, "foot");
        assert_eq!(ws[0].workspace_id, 1);
        assert_eq!(ws[0].pid, 1004);
        assert!(ws.iter().all(|w| !w.focused), "with no active window nothing is focused");
    }

    #[test]
    fn windows_sort_by_workspace_then_title_with_the_focused_one_last() {
        let ws = parse_clients(CLIENTS, "0xbbb");
        let order: Vec<&str> = ws.iter().map(|w| w.title.as_str()).collect();
        assert_eq!(order, vec!["btop", "Bugzilla - Mozilla Firefox", "~/proj/uxivil"]);
        assert!(ws.last().expect("a window").focused);
        assert_eq!(ws.iter().filter(|w| w.focused).count(), 1);
    }

    #[test]
    fn a_reply_that_is_not_a_client_list_yields_no_windows() {
        assert!(parse_clients("not json", "").is_empty());
        assert!(parse_clients("[]", "0xaaa").is_empty());
    }

    #[test]
    fn picking_by_pid_finds_the_owning_window() {
        let ws = parse_clients(CLIENTS, "");
        let found = pick_by_pid(&ws, 2934).expect("firefox owns this pid");
        assert_eq!(found.address, "0xaaa");
        assert!(pick_by_pid(&ws, 9999).is_none(), "no window owns an unknown pid");
    }

    #[test]
    fn picking_by_pid_prefers_the_focused_window_among_several() {
        const MULTI: &str = r#"[
            {"address":"0x111","mapped":true,"class":"foot","title":"one","workspace":{"id":1,"name":"1"},"pid":42},
            {"address":"0x222","mapped":true,"class":"foot","title":"two","workspace":{"id":2,"name":"2"},"pid":42}
        ]"#;
        let ws = parse_clients(MULTI, "0x222");
        let found = pick_by_pid(&ws, 42).expect("either window owns this pid");
        assert!(found.focused);
        assert_eq!(found.address, "0x222");
    }

    #[test]
    fn a_dispatch_is_written_in_lua_with_every_argument_quoted_whole() {
        assert_eq!(workspace_dispatcher(3), "hl.dsp.focus({ workspace = 3 })");
        assert_eq!(workspace_dispatcher(-1337), "hl.dsp.focus({ workspace = -1337 })", "a named desk's negative id stays an id, not a step back");
        assert_eq!(window_dispatcher("0xaaa"), r#"hl.dsp.focus({ window = "address:0xaaa" })"#);
        assert_eq!(
            exec_dispatcher(r#"tilix -e sh -c "echo \"hi\" 'there'""#),
            r#"hl.dsp.exec_cmd("tilix -e sh -c \"echo \\\"hi\\\" 'there'\"")"#,
            "quotes and backslashes in a launch command reach the compositor as one Lua string"
        );
        assert_eq!(lua_string("a\nb\r\0c"), r#""a\nb\r\0c""#, "a line break cannot end the string early");
        assert_eq!(lua_string(""), r#""""#);
    }

    #[test]
    fn only_ok_is_a_dispatch_that_happened() {
        assert!(dispatched("d", Ok("ok".into())));
        assert!(dispatched("d", Ok("ok\n".into())));
        assert!(!dispatched("d", Ok("eval is only supported with the lua config manager".into())), "a compositor still on the old config refuses Lua");
        assert!(!dispatched("d", Ok("[string \"hl.dispatch(workspace 3)\"]:1: ')' expected near '3'".into())), "an old-style dispatch is a Lua syntax error");
        assert!(!dispatched("d", Ok(String::new())));
        assert!(!dispatched("d", Err(std::io::Error::other("no hyprland instance"))));
    }
}
