use std::time::{Duration, Instant};

use super::server;
use super::{Notif, HISTORY_MAX};

#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    id: u32,
    app: String,
    summary: String,
    body: String,
    urgent: bool,
    entry: Option<String>,
    unix: u64,
}

fn history_path() -> std::path::PathBuf {
    crate::config::state_path("notifications")
}

pub type Anchor = (Instant, u64);

fn anchor() -> Anchor {
    static AT: std::sync::OnceLock<Anchor> = std::sync::OnceLock::new();
    *AT.get_or_init(|| (Instant::now(), crate::clock::now_unix()))
}

fn unix_of(at: Instant, a: Anchor) -> u64 {
    match at.checked_duration_since(a.0) {
        Some(ahead) => a.1.saturating_add(ahead.as_secs()),
        None => a.1.saturating_sub(a.0.saturating_duration_since(at).as_secs()),
    }
}

fn instant_of(unix: u64, a: Anchor) -> Instant {
    if unix >= a.1 {
        a.0.checked_add(Duration::from_secs(unix - a.1)).unwrap_or(a.0)
    } else {
        a.0.checked_sub(Duration::from_secs(a.1 - unix)).unwrap_or(a.0)
    }
}

pub fn encode(items: &[(Instant, Notif)], a: Anchor) -> String {
    let out: Vec<Record> = items
        .iter()
        .map(|(at, n)| Record {
            id: n.id,
            app: n.app.clone(),
            summary: n.summary.clone(),
            body: n.body.clone(),
            urgent: n.urgent,
            entry: n.entry.clone(),
            unix: unix_of(*at, a),
        })
        .collect();
    serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
}

pub fn decode(text: &str, a: Anchor) -> Vec<(Instant, Notif)> {
    let Ok(kept) = serde_json::from_str::<Vec<Record>>(text) else { return Vec::new() };
    kept.into_iter()
        .take(HISTORY_MAX)
        .map(|r| {
            let at = instant_of(r.unix, a);
            let n = Notif {
                id: r.id,
                app: r.app,
                summary: r.summary,
                body: r.body,
                age_secs: a.1.saturating_sub(r.unix),
                urgent: r.urgent,
                entry: r.entry,
                fresh: false,
                ..Notif::default()
            };
            (at, n)
        })
        .collect()
}

pub fn remember() {
    let text = encode(&server::current_items(), anchor());
    crate::store::write_soon(history_path(), text);
}

pub fn recall() {
    let Ok(text) = std::fs::read_to_string(history_path()) else { return };
    let items = decode(&text, anchor());
    if items.is_empty() {
        return;
    }
    server::restore(items);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u32, age: u64, a: Anchor) -> (Instant, Notif) {
        let at = instant_of(a.1 - age, a);
        (at, Notif { id, app: "app".into(), summary: format!("n{id}"), body: "body".into(), urgent: id == 2, entry: Some("app.desktop".into()), fresh: true, ..Notif::default() })
    }

    #[test]
    fn history_survives_a_restart_without_popping_again() {
        let saved = (Instant::now(), 1_000_000u64);
        let text = encode(&[item(1, 30, saved), item(2, 600, saved)], saved);
        let back = decode(&text, (saved.0, 1_000_060));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].1.id, 1);
        assert_eq!(back[0].1.summary, "n1");
        assert_eq!(back[0].1.body, "body");
        assert!(!back[0].1.fresh, "nothing read from disk pops up again");
        assert_eq!(back[0].1.age_secs, 90);
        assert!(back[1].1.urgent);
        assert_eq!(back[1].1.entry.as_deref(), Some("app.desktop"));
        assert_eq!(back[1].1.age_secs, 660);
    }

    #[test]
    fn writing_a_recalled_history_again_never_moves_a_timestamp() {
        let a = (Instant::now(), 1_000_000u64);
        let first = encode(&[item(1, 30, a), item(2, 600, a)], a);
        let mut text = first.clone();
        for _ in 0..8 {
            let back = decode(&text, a);
            text = encode(&back, a);
            assert_eq!(text, first, "a save that changes nothing rewrites the same seconds");
        }
    }

    #[test]
    fn an_age_is_read_from_the_stamp_and_not_from_how_often_it_was_saved() {
        let a = (Instant::now(), 1_000_000u64);
        let text = encode(&[item(1, 300, a)], a);
        let once = decode(&text, a)[0].1.age_secs;
        let twice = decode(&encode(&decode(&text, a), a), a)[0].1.age_secs;
        assert_eq!(once, twice);
        assert_eq!(once, 300);
    }

    #[test]
    fn a_missing_or_broken_history_file_is_ignored() {
        let a = (Instant::now(), 0u64);
        assert!(decode("", a).is_empty());
        assert!(decode("not json", a).is_empty());
        assert!(decode("[]", a).is_empty());
        assert!(decode(r#"[{"id":1}]"#, a).is_empty(), "a partial record is not half-read");
    }

    #[test]
    fn only_the_newest_forty_are_kept() {
        let many: Vec<Record> = (0..60).map(|i| Record { id: i, app: "a".into(), summary: "s".into(), body: String::new(), urgent: false, entry: None, unix: 0 }).collect();
        let text = serde_json::to_string(&many).expect("json");
        assert_eq!(decode(&text, (Instant::now(), 0)).len(), HISTORY_MAX);
    }
}
