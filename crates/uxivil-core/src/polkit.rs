use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, watch};
use zbus::zvariant::{OwnedValue, Value};
use zbus::Connection;

use crate::lock::held;

const AUTHORITY: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const AUTHORITY_IFACE: &str = "org.freedesktop.PolicyKit1.Authority";
const AGENT_PATH: &str = "/org/uxivil/PolicyKit1/AuthenticationAgent";
const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
const HELPERS: [&str; 4] = [
    "/run/wrappers/bin/polkit-agent-helper-1",
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];
const RETRY: Duration = Duration::from_secs(60);
pub const TRY_AGAIN: &str = "That didn't work. Try again.";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Auth {
    pub answering: bool,
    pub asks: Vec<Ask>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub message: String,
    pub user: String,
    pub question: Option<Question>,
    pub asked: u32,
    pub info: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub label: String,
    pub echo: bool,
}

enum Reply {
    Answer(String),
    Cancel,
}

#[derive(Debug, PartialEq)]
enum Said {
    Ask(Question),
    Info(String),
    Error(String),
    Done(bool),
}

enum Outcome {
    Granted,
    Refused { engaged: bool },
    Cancelled,
}

static FEED: OnceLock<watch::Sender<Auth>> = OnceLock::new();
static WAITING: Mutex<Vec<(u64, String, mpsc::UnboundedSender<Reply>)>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

pub fn answer(id: u64, text: String) {
    send(id, Reply::Answer(text));
}

pub fn cancel(id: u64) {
    send(id, Reply::Cancel);
}

fn send(id: u64, reply: Reply) {
    if let Some((_, _, tx)) = held(&WAITING).iter().find(|(i, _, _)| *i == id) {
        let _ = tx.send(reply);
    }
}

fn answering(on: bool) {
    if let Some(feed) = FEED.get() {
        feed.send_if_modified(|auth| std::mem::replace(&mut auth.answering, on) != on);
    }
}

fn edit(id: u64, change: impl FnOnce(&mut Ask)) {
    if let Some(feed) = FEED.get() {
        feed.send_if_modified(|auth| match auth.asks.iter_mut().find(|a| a.id == id) {
            Some(ask) => {
                let was = ask.clone();
                change(ask);
                *ask != was
            }
            None => false,
        });
    }
}

fn unescaped(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some(d @ '0'..='7') => {
                let mut v = d.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    match chars.peek().and_then(|c| c.to_digit(8)) {
                        Some(n) => {
                            v = v * 8 + n;
                            chars.next();
                        }
                        None => break,
                    }
                }
                out.extend(char::from_u32(v));
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn heard(line: &str) -> Said {
    let line = unescaped(line.trim_end_matches('\n'));
    let tail = |p: &str| line.strip_prefix(p).map(|s| s.trim().to_string());
    if let Some(s) = tail("PAM_PROMPT_ECHO_OFF ") {
        Said::Ask(Question { label: s, echo: false })
    } else if let Some(s) = tail("PAM_PROMPT_ECHO_ON ") {
        Said::Ask(Question { label: s, echo: true })
    } else if let Some(s) = tail("PAM_ERROR_MSG ") {
        Said::Error(s)
    } else if let Some(s) = tail("PAM_TEXT_INFO ") {
        Said::Info(s)
    } else {
        Said::Done(line.starts_with("SUCCESS"))
    }
}

type Pipe = (Box<dyn AsyncRead + Unpin + Send>, Box<dyn AsyncWrite + Unpin + Send>, Option<tokio::process::Child>);

async fn helper(user: &str) -> std::io::Result<Pipe> {
    if std::path::Path::new(HELPER_SOCKET).exists() {
        match tokio::net::UnixStream::connect(HELPER_SOCKET).await {
            Ok(stream) => {
                let (read, mut write) = stream.into_split();
                write.write_all(format!("{user}\n").as_bytes()).await?;
                return Ok((Box::new(read), Box::new(write), None));
            }
            Err(e) => tracing::warn!(%e, "the polkit helper socket refused; trying the setuid helper"),
        }
    }
    let bin = HELPERS.iter().find(|p| std::path::Path::new(p).exists()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no polkit-agent-helper-1"))?;
    let mut child = tokio::process::Command::new(bin)
        .arg(user)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let (Some(read), Some(write)) = (child.stdout.take(), child.stdin.take()) else {
        return Err(std::io::Error::other("the polkit helper has no pipes"));
    };
    Ok((Box::new(read), Box::new(write), Some(child)))
}

async fn attempt(id: u64, user: &str, cookie: &str, replies: &mut mpsc::UnboundedReceiver<Reply>) -> Outcome {
    let (read, mut write, _child) = match helper(user).await {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(%e, "no way to reach the polkit helper");
            return Outcome::Refused { engaged: false };
        }
    };
    if write.write_all(format!("{cookie}\n").as_bytes()).await.is_err() {
        return Outcome::Refused { engaged: false };
    }
    let mut lines = BufReader::new(read).lines();
    let mut engaged = false;
    loop {
        let line = tokio::select! {
            line = lines.next_line() => line,
            reply = replies.recv() => match reply {
                Some(Reply::Answer(_)) => continue,
                Some(Reply::Cancel) | None => return Outcome::Cancelled,
            },
        };
        let Ok(Some(line)) = line else { return Outcome::Refused { engaged } };
        match heard(&line) {
            Said::Ask(q) => {
                edit(id, |a| {
                    a.question = Some(q);
                    a.asked += 1;
                });
                let text = match replies.recv().await {
                    Some(Reply::Answer(text)) => text,
                    Some(Reply::Cancel) | None => return Outcome::Cancelled,
                };
                engaged = true;
                edit(id, |a| {
                    a.question = None;
                    a.error = None;
                    a.info = None;
                });
                if write.write_all(format!("{text}\n").as_bytes()).await.is_err() {
                    return Outcome::Refused { engaged };
                }
            }
            Said::Info(s) => {
                engaged = true;
                edit(id, |a| a.info = Some(s));
            }
            Said::Error(s) => {
                engaged = true;
                edit(id, |a| a.error = Some(s));
            }
            Said::Done(true) => return Outcome::Granted,
            Said::Done(false) => return Outcome::Refused { engaged },
        }
    }
}

async fn authenticate(message: String, user: String, cookie: String) -> Result<(), Refused> {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, mut replies) = mpsc::unbounded_channel();
    held(&WAITING).push((id, cookie.clone(), tx));
    if let Some(feed) = FEED.get() {
        feed.send_modify(|auth| auth.asks.push(Ask { id, message, user: user.clone(), ..Default::default() }));
    }
    let outcome = loop {
        match attempt(id, &user, &cookie, &mut replies).await {
            Outcome::Refused { engaged: true } => edit(id, |a| {
                a.question = None;
                a.error.get_or_insert_with(|| TRY_AGAIN.to_string());
            }),
            other => break other,
        }
    };
    held(&WAITING).retain(|(i, _, _)| *i != id);
    if let Some(feed) = FEED.get() {
        feed.send_modify(|auth| auth.asks.retain(|a| a.id != id));
    }
    match outcome {
        Outcome::Granted => Ok(()),
        Outcome::Cancelled => Err(Refused::Cancelled("the user dismissed the prompt".into())),
        Outcome::Refused { .. } => Err(Refused::Failed("the polkit helper could not be reached".into())),
    }
}

fn uid_of(identity: &(String, HashMap<String, OwnedValue>)) -> Option<u32> {
    let (kind, props) = identity;
    (kind == "unix-user").then(|| crate::bus::property::<u32>(props, "uid")).flatten()
}

fn chosen(identities: &[(String, HashMap<String, OwnedValue>)], me: Option<u32>) -> Option<u32> {
    let uids: Vec<u32> = identities.iter().filter_map(uid_of).collect();
    me.filter(|m| uids.contains(m)).or_else(|| uids.iter().copied().find(|u| *u == 0)).or_else(|| uids.first().copied())
}

fn my_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

fn name_in_passwd(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 2 && f[2].parse::<u32>().ok() == Some(uid)).then(|| f[0].to_string())
    })
}

async fn user_name(uid: u32) -> Option<String> {
    if let Some(line) = crate::poll::cmd("getent", &["passwd", &uid.to_string()]).await {
        if let Some(name) = name_in_passwd(&line, uid) {
            return Some(name);
        }
    }
    name_in_passwd(&std::fs::read_to_string("/etc/passwd").ok()?, uid)
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Refused {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    Cancelled(String),
}

struct Agent;

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(
        &self,
        _action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> Result<(), Refused> {
        let uid = chosen(&identities, my_uid()).ok_or_else(|| Refused::Failed("no user to authenticate as".into()))?;
        let user = user_name(uid).await.ok_or_else(|| Refused::Failed(format!("no name for uid {uid}")))?;
        authenticate(message, user, cookie).await
    }

    async fn cancel_authentication(&self, cookie: String) {
        let id = held(&WAITING).iter().find(|(_, c, _)| *c == cookie).map(|(i, _, _)| *i);
        if let Some(id) = id {
            cancel(id);
        }
    }
}

async fn session_id(conn: &Connection) -> Option<String> {
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        return Some(id);
    }
    let login = zbus::Proxy::new(conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager").await.ok()?;
    let path: zbus::zvariant::OwnedObjectPath = login.call("GetSessionByPID", &(std::process::id())).await.ok()?;
    let session = zbus::Proxy::new(conn, "org.freedesktop.login1", path, "org.freedesktop.login1.Session").await.ok()?;
    session.get_property::<String>("Id").await.ok()
}

async fn register(conn: &Connection) -> zbus::Result<()> {
    let id = session_id(conn).await.ok_or_else(|| zbus::Error::Failure("no login session to speak for".into()))?;
    let subject: (&str, HashMap<&str, Value>) = ("unix-session", HashMap::from([("session-id", Value::from(id))]));
    let locale = std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).unwrap_or_else(|_| "C".into());
    let authority = zbus::Proxy::new(conn, AUTHORITY, AUTHORITY_PATH, AUTHORITY_IFACE).await?;
    authority.call_method("RegisterAuthenticationAgent", &(subject, locale.as_str(), AGENT_PATH)).await?;
    Ok(())
}

async fn serve() -> zbus::Result<Connection> {
    let conn = zbus::connection::Builder::system()?.serve_at(AGENT_PATH, Agent)?.build().await?;
    register(&conn).await?;
    Ok(conn)
}

async fn polkit_restarts(conn: &Connection) {
    use zbus::export::futures_util::StreamExt;
    let Ok(dbus) = zbus::fdo::DBusProxy::new(conn).await else { return std::future::pending().await };
    let Ok(mut changes) = dbus.receive_name_owner_changed_with_args(&[(0, AUTHORITY)]).await else { return std::future::pending().await };
    while let Some(change) = changes.next().await {
        if change.args().is_ok_and(|a| a.new_owner().is_some()) {
            return;
        }
    }
}

pub fn spawn() -> watch::Receiver<Auth> {
    let (tx, rx) = watch::channel(Auth::default());
    if FEED.set(tx).is_err() {
        return FEED.get().map(|f| f.subscribe()).unwrap_or(rx);
    }
    tokio::spawn(async move {
        let mut said = false;
        loop {
            match serve().await {
                Ok(conn) => {
                    tracing::info!("answering polkit for this session");
                    said = false;
                    answering(true);
                    polkit_restarts(&conn).await;
                    answering(false);
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Err(e) => {
                    if !said {
                        tracing::info!(%e, "not answering polkit; another agent may hold this session");
                        said = true;
                    }
                    tokio::time::sleep(RETRY).await;
                }
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_the_helper_writes_is_read_for_what_it_means() {
        assert_eq!(heard("PAM_PROMPT_ECHO_OFF Password: "), Said::Ask(Question { label: "Password:".into(), echo: false }));
        assert_eq!(heard("PAM_PROMPT_ECHO_ON Login:"), Said::Ask(Question { label: "Login:".into(), echo: true }));
        assert_eq!(heard("PAM_TEXT_INFO Place your finger on the fingerprint reader"), Said::Info("Place your finger on the fingerprint reader".into()));
        assert_eq!(heard("PAM_ERROR_MSG Failed to match fingerprint"), Said::Error("Failed to match fingerprint".into()));
        assert_eq!(heard("SUCCESS"), Said::Done(true));
        assert_eq!(heard("FAILURE"), Said::Done(false));
        assert_eq!(heard("something new"), Said::Done(false), "a line the agent does not understand ends the try, as polkit's own agent does");
    }

    #[test]
    fn the_helper_escapes_are_undone_like_g_strcompress() {
        assert_eq!(unescaped(r"two\nlines"), "two\nlines");
        assert_eq!(unescaped(r"a\\b"), r"a\b");
        assert_eq!(unescaped(r"tab\there"), "tab\there");
        assert_eq!(unescaped(r"\101\102"), "AB");
        assert_eq!(unescaped(r"end\"), "end");
    }

    fn user(uid: u32) -> (String, HashMap<String, OwnedValue>) {
        ("unix-user".into(), HashMap::from([("uid".to_string(), OwnedValue::try_from(Value::U32(uid)).unwrap())]))
    }

    fn group(gid: u32) -> (String, HashMap<String, OwnedValue>) {
        ("unix-group".into(), HashMap::from([("gid".to_string(), OwnedValue::try_from(Value::U32(gid)).unwrap())]))
    }

    #[test]
    fn the_prompt_speaks_for_the_person_at_the_seat_then_root_then_whoever_polkit_named_first() {
        assert_eq!(chosen(&[user(0), user(1000)], Some(1000)), Some(1000), "an admin authenticates as themselves");
        assert_eq!(chosen(&[user(1001), user(0)], Some(1000)), Some(0), "someone who is not an admin is asked for root's password");
        assert_eq!(chosen(&[user(1001), user(1002)], Some(1000)), Some(1001));
        assert_eq!(chosen(&[group(10)], Some(1000)), None, "a group cannot type a password");
        assert_eq!(chosen(&[], Some(1000)), None);
    }

    #[test]
    fn a_name_is_found_by_its_uid_not_its_place_in_the_file() {
        let passwd = "root:x:0:0::/root:/bin/sh\nuser:x:1000:100::/home/user:/bin/sh\n";
        assert_eq!(name_in_passwd(passwd, 1000).as_deref(), Some("user"));
        assert_eq!(name_in_passwd(passwd, 0).as_deref(), Some("root"));
        assert_eq!(name_in_passwd(passwd, 7), None);
        assert_eq!(name_in_passwd("broken", 0), None);
    }
}

#[cfg(test)]
mod live {
    use super::*;

    #[tokio::test]
    #[ignore = "talks to the machine's polkit; run by hand with --ignored"]
    async fn a_real_request_reaches_the_question_and_a_cancel_refuses_it() {
        let mut feed = spawn();
        let answering = tokio::time::timeout(Duration::from_secs(10), feed.wait_for(|a| a.answering)).await.map(|r| r.is_ok()).unwrap_or(false);
        assert!(answering, "uxivil registered as this session's agent");
        let mut pkexec = tokio::process::Command::new("pkexec").arg("true").env("SHELL", "/run/current-system/sw/bin/bash").kill_on_drop(true).spawn().expect("pkexec runs");
        let asked = tokio::time::timeout(Duration::from_secs(20), feed.wait_for(|a| a.asks.first().is_some_and(|x| x.question.is_some()))).await.map(|r| r.map(|a| a.asks[0].clone()));
        let ask = asked.expect("PAM asked a question in time").expect("the feed is open");
        eprintln!("asked: {:?} / {:?}", ask.message, ask.question);
        cancel(ask.id);
        let status = tokio::time::timeout(Duration::from_secs(10), pkexec.wait()).await.expect("pkexec gave up").expect("pkexec status");
        assert!(!status.success(), "a cancelled request runs nothing");
        assert!(feed.borrow().asks.is_empty(), "and leaves the queue");
    }
}
