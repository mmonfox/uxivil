
mod history;
mod server;

pub use server::{from_raw, image_of, owned, ICON_PX};

use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Notify};

use crate::poll::{cmd, has_bin, read_sys};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Notifications {
    pub available: bool,
    pub paused: bool,
    pub waiting: u32,
    pub items: Vec<Notif>,
}

pub const HISTORY_MAX: usize = 40;
pub const TAKEOVER_EVERY: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub placeholder: String,
    pub submit: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Notif {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    pub age_secs: u64,
    pub urgent: bool,
    pub icon: Option<crate::apps::Icon>,
    pub entry: Option<String>,
    pub timeout_ms: Option<u64>,
    pub transient: bool,
    pub default_action: bool,
    pub actions: Vec<(String, String)>,
    pub reply: Option<Reply>,
    pub fresh: bool,
    pub serial: u32,
}

impl Notif {
    pub fn age(&self) -> String {
        crate::clock::age(self.age_secs)
    }
}

static KICK: OnceLock<Arc<Notify>> = OnceLock::new();

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

fn s(v: &serde_json::Value, key: &str) -> String {
    plain(v[key]["data"].as_str().unwrap_or(""))
}

fn tag_end(chars: &[char], open: usize) -> Option<usize> {
    let head = *chars.get(open + 1)?;
    if !head.is_ascii_alphabetic() && head != '/' {
        return None;
    }
    chars[open + 1..].iter().position(|c| *c == '>' || *c == '<').filter(|p| chars[open + 1 + p] == '>').map(|p| open + 1 + p)
}

pub fn plain(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            if let Some(close) = tag_end(&chars, i) {
                i = close + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    let out = out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_history(json: &str, uptime_secs: f64) -> Vec<Notif> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(list) = v["data"][0].as_array() else { return Vec::new() };
    let mut items: Vec<(i64, Notif)> = list
        .iter()
        .map(|n| {
            let ts = n["timestamp"]["data"].as_i64().unwrap_or(0);
            let age = (uptime_secs - ts as f64 / 1e6).max(0.0) as u64;
            let mut body = s(n, "body");
            if body == s(n, "summary") {
                body.clear();
            }
            (
                ts,
                Notif {
                    id: n["id"]["data"].as_u64().unwrap_or(0) as u32,
                    app: s(n, "appname"),
                    summary: s(n, "summary"),
                    body,
                    age_secs: age,
                    urgent: s(n, "urgency") == "CRITICAL",
                    ..Notif::default()
                },
            )
        })
        .collect();
    items.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    items.into_iter().map(|(_, n)| n).take(40).collect()
}

async fn probe() -> Notifications {
    if !has_bin("dunstctl") {
        return Notifications::default();
    }
    let Some(paused) = cmd("dunstctl", &["is-paused"]).await else { return Notifications::default() };
    let waiting = cmd("dunstctl", &["count", "waiting"]).await.and_then(|s| s.parse().ok()).unwrap_or(0);
    let uptime = read_sys("/proc/uptime").and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0);
    let items = cmd("dunstctl", &["history"]).await.map(|j| parse_history(&j, uptime)).unwrap_or_default();
    Notifications { available: true, paused: paused == "true", waiting, items }
}

pub fn spawn() -> watch::Receiver<Notifications> {
    let (tx, rx) = watch::channel(Notifications::default());
    let dunst = tx.clone();
    tokio::spawn(async move {
        loop {
            if server::serve(tx.clone()).await.is_ok() {
                tracing::info!("serving org.freedesktop.Notifications");
                return;
            }
            tokio::time::sleep(TAKEOVER_EVERY).await;
        }
    });
    tokio::spawn(async move {
        let (poll, kick) = crate::poll::spawn_kickable(Duration::from_secs(3), probe);
        let _ = KICK.set(kick);
        relay_until_owned(poll, dunst, TAKEOVER_EVERY, owned).await;
    });
    rx
}

async fn relay_until_owned(mut poll: watch::Receiver<Notifications>, out: watch::Sender<Notifications>, every: Duration, owned: impl Fn() -> bool) {
    while !owned() {
        tokio::select! {
            heard = poll.changed() => {
                if heard.is_err() {
                    return;
                }
                let v = poll.borrow_and_update().clone();
                crate::poll::publish(&out, v);
                if out.is_closed() {
                    return;
                }
            }
            _ = tokio::time::sleep(every) => {}
        }
    }
}

pub fn post(summary: &str, body: &str) {
    if owned() {
        server::post(APP, summary, body);
    }
}

pub const APP: &str = "uxivil";

pub async fn set_paused(on: bool) {
    if owned() {
        server::pause(on);
        return;
    }
    let _ = cmd("dunstctl", &["set-paused", if on { "true" } else { "false" }]).await;
    kick();
}

pub async fn remove(id: u32) {
    if owned() {
        server::close(id, false).await;
        return;
    }
    let _ = cmd("dunstctl", &["history-rm", &id.to_string()]).await;
    kick();
}

pub async fn expire(id: u32) {
    if owned() {
        server::close(id, true).await;
    }
}

pub async fn activate(id: u32, key: String) {
    if owned() {
        server::invoke(id, key).await;
    }
}

pub async fn reply(id: u32, text: String) {
    if owned() {
        server::reply(id, text).await;
    }
}

pub async fn clear() {
    if owned() {
        server::close_all().await;
        return;
    }
    let _ = cmd("dunstctl", &["history-clear"]).await;
    kick();
}

pub fn muted() -> Vec<String> {
    crate::config::layout_state("muted-apps")
}

pub async fn save_muted(apps: Vec<String>) {
    crate::config::save_state("muted-apps", apps).await;
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn the_dunst_fallback_lets_go_once_the_shell_has_the_bus_even_when_dunst_says_nothing() {
        const SOON: std::time::Duration = std::time::Duration::from_millis(10);
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let (dunst, poll) = tokio::sync::watch::channel(super::Notifications::default());
        let (out, _kept) = tokio::sync::watch::channel(super::Notifications::default());
        let owned = Arc::new(AtomicBool::new(false));
        let reading = owned.clone();
        let task = tokio::spawn(super::relay_until_owned(poll, out, SOON, move || reading.load(Ordering::Relaxed)));
        tokio::time::sleep(SOON * 4).await;
        assert!(!task.is_finished(), "while the bus belongs to something else the fallback keeps watching");
        owned.store(true, Ordering::Relaxed);
        let stopped = tokio::time::timeout(SOON * 40, task).await;
        assert!(stopped.is_ok(), "and lets go once the shell has the bus, without waiting for dunst to say something it never will");
        drop(dunst);
    }

    use super::*;
    #[test]
    fn parses_dunst_history() {
        let j = r#"{"type":"aa{sv}","data":[[
            {"body":{"type":"s","data":"b"},"summary":{"type":"s","data":"A"},"appname":{"type":"s","data":"X"},
             "id":{"type":"i","data":3},"timestamp":{"type":"x","data":1000000},"urgency":{"type":"s","data":"NORMAL"}},
            {"body":{"type":"s","data":"B"},"summary":{"type":"s","data":"B"},"appname":{"type":"s","data":"Y"},
             "id":{"type":"i","data":4},"timestamp":{"type":"x","data":5000000},"urgency":{"type":"s","data":"CRITICAL"}}
        ]]}"#;
        let items = parse_history(j, 65.0);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, 4);
        assert!(items[0].urgent);
        assert_eq!(items[0].body, "");
        assert_eq!(items[1].age_secs, 64);
        assert_eq!(items[1].age(), "1m");
    }

    #[test]
    fn strips_markup() {
        assert_eq!(plain("<b>Hi</b> &amp; <i>bye</i>\n  now"), "Hi & bye now");
        assert_eq!(plain("<html><body>x</body></html>"), "x");
    }

    #[tokio::test]
    async fn the_muted_list_round_trips_through_its_own_state_file() {
        let dir = std::env::temp_dir().join(format!("uxivil-muted-{}", std::process::id()));
        std::env::set_var("XDG_STATE_HOME", &dir);
        assert!(muted().is_empty(), "nothing is muted until the user mutes something");
        let apps: Vec<String> = ["Mail", "Calendar"].iter().map(|s| s.to_string()).collect();
        save_muted(apps.clone()).await;
        assert_eq!(muted(), apps);
        save_muted(vec!["Mail".to_string()]).await;
        assert_eq!(muted(), vec!["Mail".to_string()], "the saved list is rewritten whole, not appended to");
        save_muted(Vec::new()).await;
        assert!(muted().is_empty(), "unmuting the last app leaves nothing muted");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_less_than_sign_that_opens_no_tag_keeps_the_rest_of_the_line() {
        assert_eq!(plain("Battery < 5% left"), "Battery < 5% left");
        assert_eq!(plain("2 < 3 and 4 > 3"), "2 < 3 and 4 > 3");
        assert_eq!(plain("a <b>bold</b> < thing"), "a bold < thing");
        assert_eq!(plain("unclosed <b tag"), "unclosed <b tag");
    }
}
