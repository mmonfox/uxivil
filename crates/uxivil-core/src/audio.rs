
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Mutex, Notify};

use crate::poll::cmd;

#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    pub available: bool,
    pub volume: u8,
    pub muted: bool,
    pub mic: Option<Level>,
    pub sinks: Vec<Node>,
    pub sources: Vec<Node>,
    pub streams: Vec<Stream>,
}

impl Default for Audio {
    fn default() -> Self {
        Self { available: true, volume: 0, muted: false, mic: None, sinks: Vec::new(), sources: Vec::new(), streams: Vec::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Level {
    pub volume: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub id: u32,
    pub name: String,
    pub default: bool,
    pub level: Option<Level>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stream {
    pub id: u32,
    pub name: String,
    pub volume: u8,
    pub muted: bool,
}

fn level_of(volume: f32, muted: bool) -> Level {
    Level { volume: (volume * 100.0).round().clamp(0.0, 150.0) as u8, muted }
}

fn parse_level(s: &str) -> Option<Level> {
    Some(level_of(s.split_whitespace().nth(1)?.parse::<f32>().ok()?, s.contains("MUTED")))
}

fn level_in(line: &str) -> Option<Level> {
    let tail = line.split_once("[vol:")?.1;
    let volume = tail.split_whitespace().next()?.trim_end_matches(']').parse::<f32>().ok()?;
    Some(level_of(volume, tail.contains("MUTED")))
}

fn parse_status(s: &str) -> (Vec<Node>, Vec<Node>, Vec<(u32, String)>) {
    let (mut sinks, mut sources, mut streams) = (Vec::new(), Vec::new(), Vec::new());
    let mut section = 0;
    let mut in_audio = false;
    for raw in s.lines() {
        if raw.starts_with("Audio") { in_audio = true; continue; }
        if raw.starts_with("Video") || raw.starts_with("Settings") { in_audio = false; }
        if !in_audio { continue; }
        let line = raw.trim_start_matches([' ', '│', '├', '└', '─']);
        if line.starts_with("Sinks:") { section = 1; continue; }
        if line.starts_with("Sources:") { section = 2; continue; }
        if line.starts_with("Streams:") { section = 3; continue; }
        if line.starts_with("Filters:") || line.starts_with("Devices:") { section = 0; continue; }
        if section == 0 || line.is_empty() { continue; }
        if section == 3 {
            if line.contains(" > ") || line.contains(" < ") { continue; }
            let Some((id, rest)) = line.trim().split_once(". ") else { continue };
            if let Ok(id) = id.trim().parse::<u32>() {
                streams.push((id, rest.trim().to_string()));
            }
            continue;
        }
        let default = line.starts_with('*');
        let body = line.trim_start_matches('*').trim();
        let Some((id, rest)) = body.split_once('.') else { continue };
        let Ok(id) = id.trim().parse::<u32>() else { continue };
        let name = rest.split(" [vol:").next().unwrap_or(rest).trim().to_string();
        let node = Node { id, name: pretty(&name), default, level: level_in(rest) };
        if section == 1 { sinks.push(node) } else { sources.push(node) }
    }
    (sinks, sources, streams)
}

fn pretty(name: &str) -> String {
    for marker in [" HD Audio Controller ", " Audio Controller ", " Audio Device "] {
        if let Some((head, tail)) = name.split_once(marker) {
            let head = head.split(" (").next().unwrap_or(head).trim();
            return format!("{} · {}", tail.trim(), head);
        }
    }
    name.to_string()
}

async fn probe() -> Audio {
    let mut a = Audio::default();
    let st = match crate::poll::answered("wpctl", &["status"]).await {
        Some(Ok(st)) => st,
        Some(Err(_)) => return Audio { available: false, ..Audio::default() },
        None => return a,
    };
    let (sinks, sources, streams) = parse_status(&st);
    if let Some(l) = sinks.iter().find(|n| n.default).and_then(|n| n.level.clone()) {
        a.volume = l.volume;
        a.muted = l.muted;
    }
    a.mic = sources.iter().find(|n| n.default).and_then(|n| n.level.clone());
    a.sinks = sinks;
    a.sources = sources;
    for (id, name) in streams {
        let Some(l) = cmd("wpctl", &["get-volume", &id.to_string()]).await.and_then(|s| parse_level(&s)) else { continue };
        a.streams.push(Stream { id, name, volume: l.volume.min(100), muted: l.muted });
    }
    a
}

static KICK: OnceLock<Arc<Notify>> = OnceLock::new();
static WRITES: AtomicU64 = AtomicU64::new(0);
static IN_FLIGHT: AtomicU64 = AtomicU64::new(0);
static WRITE_LOCK: Mutex<()> = Mutex::const_new(());

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

async fn write(args: &[&str]) {
    let _guard = WRITE_LOCK.lock().await;
    IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
    let _ = cmd("wpctl", args).await;
    WRITES.fetch_add(1, Ordering::SeqCst);
    IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    kick();
}

pub fn spawn() -> watch::Receiver<Audio> {
    let (tx, rx) = watch::channel(Audio::default());
    let kick = Arc::new(Notify::new());
    let _ = KICK.set(kick.clone());
    tokio::spawn(async move {
        loop {
            let gen = WRITES.load(Ordering::SeqCst);
            let clean = IN_FLIGHT.load(Ordering::SeqCst) == 0;
            let v = probe().await;
            let fresh = clean && IN_FLIGHT.load(Ordering::SeqCst) == 0 && WRITES.load(Ordering::SeqCst) == gen;
            if fresh {
                crate::poll::publish(&tx, v);
                if tx.is_closed() {
                    break;
                }
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(1500)) => {}
                    _ = kick.notified() => {}
                }
            } else {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        }
    });
    rx
}

fn pct(percent: u8) -> String {
    format!("{:.2}", percent.min(100) as f32 / 100.0)
}

pub async fn set_volume(percent: u8) {
    write(&["set-volume", "@DEFAULT_AUDIO_SINK@", &pct(percent)]).await;
}

pub async fn set_mic_volume(percent: u8) {
    write(&["set-volume", "@DEFAULT_AUDIO_SOURCE@", &pct(percent)]).await;
}

pub async fn set_stream_volume(id: u32, percent: u8) {
    write(&["set-volume", &id.to_string(), &pct(percent)]).await;
}

pub async fn toggle_mute() {
    write(&["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]).await;
}

pub async fn toggle_mic_mute() {
    write(&["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]).await;
}

pub async fn toggle_stream_mute(id: u32) {
    write(&["set-mute", &id.to_string(), "toggle"]).await;
}

pub async fn set_default(id: u32) {
    write(&["set-default", &id.to_string()]).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_that_has_not_answered_yet_is_assumed_to_work_until_told_otherwise() {
        assert!(Audio::default().available, "nothing has asked wpctl yet, so this is not the same as wpctl having answered absent");
    }

    const STATUS: &str = "PipeWire 'pipewire-0' [1.6.5]
 └─ Clients:
        35. WirePlumber

Audio
 ├─ Devices:
 │      46. Family 17h (Models 00h-0fh) HD Audio Controller [alsa]
 │
 ├─ Sinks:
 │  *   54. Family 17h (Models 00h-0fh) HD Audio Controller Analog Stereo [vol: 0.22]
 │      56. GPU High Definition Audio Controller Digital Stereo (HDMI) [vol: 0.40 MUTED]
 │
 ├─ Sources:
 │      55. Family 17h (Models 00h-0fh) HD Audio Controller Analog Stereo [vol: 1.00]
 │
 ├─ Filters:
 │
 └─ Streams:
        70. Chromium
             71. output_FL > ALC1220 Analog:playback_FL\t[active]
             72. output_FR > ALC1220 Analog:playback_FR\t[active]

Video
 ├─ Sinks:
 │      99. Not an audio sink
";

    #[test]
    fn parses_sinks_sources_streams() {
        let (sinks, sources, streams) = parse_status(STATUS);
        assert_eq!(sinks.len(), 2);
        assert_eq!(sinks[0].id, 54);
        assert!(sinks[0].default);
        assert_eq!(sinks[0].name, "Analog Stereo · Family 17h");
        assert_eq!(sinks[1].id, 56);
        assert!(!sinks[1].default);
        assert_eq!(sinks[1].name, "Digital Stereo (HDMI) · GPU High Definition");
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].id, 55);
        assert_eq!(streams, vec![(70, "Chromium".to_string())]);
    }

    #[test]
    fn a_default_node_carries_its_own_level_so_nothing_has_to_be_asked_twice() {
        let (sinks, sources, _) = parse_status(STATUS);
        assert_eq!(sinks[0].level, Some(Level { volume: 22, muted: false }), "the starred sink is the one @DEFAULT_AUDIO_SINK@ names");
        assert_eq!(sinks[1].level, Some(Level { volume: 40, muted: true }));
        assert_eq!(sources[0].level, Some(Level { volume: 100, muted: false }));
        assert!(!sources[0].default, "this machine has no default source, and wpctl stars none");
        assert_eq!(level_in("70. Chromium"), None, "a stream's line carries no level");
    }

    #[test]
    fn parses_levels() {
        assert_eq!(parse_level("Volume: 0.40"), Some(Level { volume: 40, muted: false }));
        assert_eq!(parse_level("Volume: 0.40 [MUTED]"), Some(Level { volume: 40, muted: true }));
        assert_eq!(parse_level("garbage"), None);
    }
}
