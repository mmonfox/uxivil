
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Notify};
use zbus::zvariant::{ObjectPath, OwnedValue};
use zbus::{Connection, Proxy};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PREFIX: &str = "org.mpris.MediaPlayer2.";
const IFACE: &str = "org.mpris.MediaPlayer2.Player";
const ROOT: &str = "org.mpris.MediaPlayer2";
pub const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Media {
    pub players: Vec<Player>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Player {
    pub bus: String,
    pub identity: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    pub track: String,
    pub art_url: String,
    pub length: Duration,
    pub position: Duration,
}

impl Media {
    pub fn count(&self) -> usize {
        self.players.len()
    }

    pub fn find(&self, bus: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.bus == bus)
    }
}

impl Player {
    pub fn seekable(&self) -> bool {
        self.can_seek && !self.length.is_zero()
    }
}

pub fn preferred<'a>(players: &'a [Player], want: Option<&str>) -> Option<&'a Player> {
    players
        .iter()
        .find(|p| Some(p.bus.as_str()) == want)
        .or_else(|| players.iter().find(|p| p.playing))
        .or_else(|| players.first())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Art {
    File(PathBuf),
    Data(Vec<u8>),
}

pub fn art_source(url: &str) -> Option<Art> {
    if let Some(rest) = url.strip_prefix("file://") {
        let path = unescape(rest);
        return (!path.is_empty()).then(|| Art::File(PathBuf::from(path)));
    }
    let rest = url.strip_prefix("data:")?;
    let (head, payload) = rest.split_once(',')?;
    if !head.ends_with(";base64") {
        return None;
    }
    base64(payload).map(Art::Data)
}

fn unescape(s: &str) -> String {
    crate::url::unpercent(s)
}

fn sextet(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

pub fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for b in s.bytes() {
        if b == b'=' || b.is_ascii_whitespace() {
            continue;
        }
        acc = (acc << 6) | sextet(b)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

pub fn art(url: &str, px: u32, radius: f32) -> Option<crate::apps::Icon> {
    let img = match art_source(url)? {
        Art::File(p) => image::open(p).ok()?,
        Art::Data(bytes) => image::load_from_memory(&bytes).ok()?,
    };
    let mut rgba = img.resize_to_fill(px, px, image::imageops::FilterType::Triangle).to_rgba8().into_raw();
    crate::thumbs::round_corners(&mut rgba, px, px, radius);
    Some(crate::apps::Icon { w: px, h: px, rgba })
}

static KICK: OnceLock<Arc<Notify>> = OnceLock::new();

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

async fn names(conn: &Connection) -> Vec<String> {
    let Ok(dbus) = zbus::fdo::DBusProxy::new(conn).await else { return Vec::new() };
    let list = match dbus.list_names().await {
        Ok(list) => list,
        Err(zbus::fdo::Error::ZBus(e)) => {
            crate::bus::forget_broken_session(&e).await;
            return Vec::new();
        }
        Err(_) => return Vec::new(),
    };
    list.into_iter().map(|n| n.to_string()).filter(|n| n.starts_with(PREFIX)).collect()
}

fn clone_value(v: &OwnedValue) -> OwnedValue {
    v.try_clone().unwrap_or_else(|_| OwnedValue::from(0u8))
}

fn meta_str(m: &HashMap<String, OwnedValue>, k: &str) -> String {
    let Some(v) = m.get(k) else { return String::new() };
    let said = match (<String>::try_from(clone_value(v)), <Vec<String>>::try_from(clone_value(v))) {
        (Ok(s), _) => s,
        (_, Ok(list)) => list.into_iter().filter(|s| !crate::glyphs::blank(s)).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    };
    if crate::glyphs::blank(&said) {
        return String::new();
    }
    said
}

fn meta_path(m: &HashMap<String, OwnedValue>, k: &str) -> String {
    let Some(v) = m.get(k) else { return String::new() };
    if let Ok(p) = <ObjectPath>::try_from(clone_value(v)) {
        return p.to_string();
    }
    meta_str(m, k)
}

fn meta_micros(m: &HashMap<String, OwnedValue>, k: &str) -> u64 {
    let Some(v) = m.get(k) else { return 0 };
    if let Ok(n) = <i64>::try_from(clone_value(v)) {
        return n.max(0) as u64;
    }
    <u64>::try_from(clone_value(v)).unwrap_or(0)
}

async fn player(conn: &Connection, bus: String) -> Option<Player> {
    let p = Proxy::new(conn, bus.clone(), PATH, IFACE).await.ok()?;
    let status: String = p.get_property("PlaybackStatus").await.ok()?;
    let meta: HashMap<String, OwnedValue> = p.get_property("Metadata").await.unwrap_or_default();
    let root = Proxy::new(conn, bus.clone(), PATH, ROOT).await.ok()?;
    let identity: String = root.get_property("Identity").await.unwrap_or_default();
    let mut title = meta_str(&meta, "xesam:title");
    if title.is_empty() {
        title = meta_str(&meta, "xesam:url").rsplit('/').next().unwrap_or("").to_string();
    }
    let position: i64 = p.get_property("Position").await.unwrap_or(0);
    Some(Player {
        bus,
        identity,
        playing: status == "Playing",
        title,
        artist: meta_str(&meta, "xesam:artist"),
        can_next: p.get_property("CanGoNext").await.unwrap_or(true),
        can_prev: p.get_property("CanGoPrevious").await.unwrap_or(true),
        can_seek: p.get_property("CanSeek").await.unwrap_or(false),
        track: meta_path(&meta, "mpris:trackid"),
        art_url: meta_str(&meta, "mpris:artUrl"),
        length: Duration::from_micros(meta_micros(&meta, "mpris:length")),
        position: Duration::from_micros(position.max(0) as u64),
    })
}

async fn probe() -> Media {
    let Some(conn) = crate::bus::session().await else { return Media::default() };
    let mut players = Vec::new();
    for n in names(&conn).await {
        if let Some(p) = player(&conn, n).await {
            players.push(p);
        }
    }
    in_order(&mut players);
    Media { players }
}

pub fn in_order(players: &mut [Player]) {
    players.sort_by(|a, b| b.playing.cmp(&a.playing).then(a.title.is_empty().cmp(&b.title.is_empty())).then_with(|| a.bus.cmp(&b.bus)));
}

const PLAYING: Duration = Duration::from_millis(1500);
const IDLE: Duration = Duration::from_secs(30);
const SETTLE: Duration = Duration::from_millis(200);

pub fn pace(m: &Media) -> Duration {
    match m.players.iter().any(|p| p.playing) {
        true => PLAYING,
        false => IDLE,
    }
}

async fn listen(conn: Connection) {
    let (Ok(mine), Ok(bus)) = (crate::bus::signals().path(PATH), crate::bus::signals().interface("org.freedesktop.DBus")) else { return };
    let worth = |msg: &zbus::Message| match crate::bus::said_by(msg).1.as_str() {
        "NameOwnerChanged" => crate::bus::name_gone(msg).is_some_and(|(name, _)| name.starts_with(PREFIX)),
        _ => true,
    };
    crate::bus::watch(&conn, vec![mine.build(), bus.build()], SETTLE, worth, kick).await;
}

pub fn spawn() -> watch::Receiver<Media> {
    let (rx, kick) = crate::poll::spawn_paced(pace, probe);
    let _ = KICK.set(kick);
    tokio::spawn(async {
        match crate::bus::session().await {
            Some(conn) => listen(conn).await,
            None => tracing::warn!("no session bus for media signals; the poll is on its own"),
        }
    });
    rx
}

async fn call(bus: String, method: &str) {
    match crate::bus::session().await.ok_or("no session bus") {
        Ok(conn) => match Proxy::new(&conn, bus.clone(), PATH, IFACE).await {
            Ok(p) => {
                if let Err(e) = p.call::<_, _, ()>(method, &()).await {
                    tracing::warn!(%bus, method, error = %e, "media command refused");
                }
            }
            Err(e) => tracing::warn!(%bus, method, error = %e, "media player is gone"),
        },
        Err(e) => tracing::warn!(method, error = %e, "no session bus for media"),
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    kick();
}

pub async fn play_pause(bus: String) { call(bus, "PlayPause").await }
pub async fn next(bus: String) { call(bus, "Next").await }
pub async fn previous(bus: String) { call(bus, "Previous").await }

async fn owner_pid(conn: &Connection, bus: &str) -> Option<u32> {
    let dbus = zbus::fdo::DBusProxy::new(conn).await.ok()?;
    dbus.get_connection_unix_process_id(bus.try_into().ok()?).await.ok()
}

pub async fn raise(bus: String) {
    let Some(conn) = crate::bus::session().await else { return };
    if let Ok(p) = Proxy::new(&conn, bus.clone(), PATH, ROOT).await {
        let _: Result<(), _> = p.call("Raise", &()).await;
    }
    if let Some(pid) = owner_pid(&conn, &bus).await {
        crate::hyprland::focus_pid(pid).await;
    }
}

pub async fn seek(bus: String, track: String, to: Duration) {
    if let Some(conn) = crate::bus::session().await {
        if let Ok(p) = Proxy::new(&conn, bus, PATH, IFACE).await {
            let micros = to.as_micros().min(i64::MAX as u128) as i64;
            let done = match ObjectPath::try_from(track.clone()) {
                Ok(path) if track != NO_TRACK && !track.is_empty() => p.call::<_, _, ()>("SetPosition", &(&path, micros)).await.is_ok(),
                _ => false,
            };
            if !done {
                let at: i64 = p.get_property("Position").await.unwrap_or(0);
                let _: Result<(), _> = p.call("Seek", &(micros - at)).await;
            }
            tracing::debug!(micros, %track, set_position = done, "media seek");
        }
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    kick();
}

#[cfg(test)]
mod tests {
    fn named(bus: &str, playing: bool, title: &str) -> super::Player {
        super::Player { bus: bus.into(), playing, title: title.into(), ..Default::default() }
    }

    #[test]
    fn players_that_are_alike_still_come_out_in_the_same_order_every_time() {
        assert_eq!(pace(&Media::default()), IDLE, "nothing playing, nothing to follow");
        assert_eq!(pace(&Media { players: vec![named("org.mpris.MediaPlayer2.x", false, "Paused")] }), IDLE);
        assert_eq!(pace(&Media { players: vec![named("org.mpris.MediaPlayer2.x", true, "Playing")] }), PLAYING, "a bar that moves is followed");
        let one = named("org.mpris.MediaPlayer2.firefox.instance_1_2", true, "A talk");
        let two = named("org.mpris.MediaPlayer2.firefox.instance_1_9", true, "A song");
        let quiet = named("org.mpris.MediaPlayer2.vlc", false, "Paused film");
        let untitled = named("org.mpris.MediaPlayer2.spotify", true, "");
        let order = |mut ps: Vec<super::Player>| {
            super::in_order(&mut ps);
            ps.into_iter().map(|p| p.bus).collect::<Vec<_>>()
        };
        let settled = order(vec![one.clone(), two.clone(), quiet.clone(), untitled.clone()]);
        assert_eq!(settled[0], one.bus, "the playing ones with something to show come first, and among them the bus name decides");
        assert_eq!(settled[1], two.bus);
        assert_eq!(settled[2], untitled.bus, "a playing player with no title yet sits behind the titled ones");
        assert_eq!(settled[3], quiet.bus, "and a paused one last");
        assert_eq!(order(vec![quiet, untitled, two, one]), settled, "the same players named in another order settle the same way, so nothing swaps under the pointer");
    }
    use super::*;

    fn p(bus: &str, playing: bool) -> Player {
        Player { bus: bus.into(), playing, ..Default::default() }
    }

    #[test]
    fn the_preferred_player_is_the_named_one_then_the_playing_one_then_the_first() {
        let all = [p("a", false), p("b", true), p("c", false)];
        assert_eq!(preferred(&all, Some("c")).map(|x| x.bus.as_str()), Some("c"));
        assert_eq!(preferred(&all, Some("gone")).map(|x| x.bus.as_str()), Some("b"), "a name that left falls back to the playing one");
        assert_eq!(preferred(&all, None).map(|x| x.bus.as_str()), Some("b"));
        let idle = [p("a", false), p("b", false)];
        assert_eq!(preferred(&idle, None).map(|x| x.bus.as_str()), Some("a"), "with nothing playing the first one wins");
        assert_eq!(preferred(&[], Some("a")), None);
    }

    #[test]
    fn an_art_url_is_a_file_a_data_blob_or_nothing() {
        assert_eq!(art_source("file:///home/user/cover%20art.png"), Some(Art::File(PathBuf::from("/home/user/cover art.png"))));
        assert_eq!(art_source("data:image/png;base64,aGk="), Some(Art::Data(b"hi".to_vec())));
        assert_eq!(art_source("https://example.com/cover.png"), None);
        assert_eq!(art_source("data:image/png,raw"), None, "only base64 payloads decode");
        assert_eq!(art_source(""), None);
        assert_eq!(art_source("file://"), None);
    }

    #[test]
    fn an_art_path_keeps_its_unicode_and_survives_a_stray_percent() {
        assert_eq!(art_source("file:///home/user/M%C3%BAsica/caf%C3%A9.png"), Some(Art::File(PathBuf::from("/home/user/Música/café.png"))));
        assert_eq!(art_source("file:///home/user/Música/café.png"), Some(Art::File(PathBuf::from("/home/user/Música/café.png"))), "a path that was never escaped comes back whole");
        assert_eq!(art_source("file:///home/user/50%ok/ä.png"), Some(Art::File(PathBuf::from("/home/user/50%ok/ä.png"))));
    }

    #[test]
    fn base64_decodes_padded_and_unpadded_payloads() {
        assert_eq!(base64("aGk="), Some(b"hi".to_vec()));
        assert_eq!(base64("aGk"), Some(b"hi".to_vec()));
        assert_eq!(base64("YW55IGNhcm5hbCBwbGVhc3VyZQ=="), Some(b"any carnal pleasure".to_vec()));
        assert_eq!(base64(""), Some(Vec::new()));
        assert_eq!(base64("aG k="), Some(b"hi".to_vec()));
        assert_eq!(base64("a*k="), None);
    }

    #[test]
    fn art_rounds_corners_and_leaves_the_centre_full_alpha() {
        let px = 32u32;
        let radius = px as f32 / 3.0;
        let solid = image::RgbaImage::from_pixel(px, px, image::Rgba([200, 40, 40, 255]));
        let dir = std::env::temp_dir().join("uxivil-media-art-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cover.png");
        solid.save(&path).unwrap();
        let url = format!("file://{}", path.to_str().unwrap());
        let icon = art(&url, px, radius).expect("a valid image decodes into art");
        assert_eq!((icon.w, icon.h), (px, px));
        let alpha_at = |x: u32, y: u32| icon.rgba[((y * px + x) * 4 + 3) as usize];
        assert_eq!(alpha_at(0, 0), 0, "the corner pixel is fully masked");
        assert_eq!(alpha_at(px / 2, px / 2), 255, "the centre keeps full alpha");
        assert_eq!(alpha_at(px / 2, 0), 255, "the top edge midpoint sits outside the corner radius");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_player_is_seekable_only_with_a_length() {
        let mut x = p("a", true);
        x.can_seek = true;
        assert!(!x.seekable());
        x.length = Duration::from_secs(3);
        assert!(x.seekable());
        x.can_seek = false;
        assert!(!x.seekable());
    }
}

#[cfg(test)]
mod said {
    use super::*;

    fn meta(pairs: &[(&str, OwnedValue)]) -> HashMap<String, OwnedValue> {
        pairs.iter().map(|(k, v)| (k.to_string(), clone_value(v))).collect()
    }

    #[test]
    fn a_title_that_inks_nothing_is_no_title() {
        let blank = "\u{2800}".repeat(29);
        let m = meta(&[
            ("xesam:title", OwnedValue::try_from(zbus::zvariant::Value::from(blank.as_str())).unwrap()),
            ("xesam:artist", OwnedValue::try_from(zbus::zvariant::Value::from(vec!["User272".to_string(), " \u{200b}".to_string()])).unwrap()),
        ]);
        assert_eq!(meta_str(&m, "xesam:title"), "", "a YouTube title of 29 braille blanks says nothing, so the player falls back to its own name");
        assert_eq!(meta_str(&m, "xesam:artist"), "User272", "and a blank entry in a list of artists leaves no stray comma");
        assert_eq!(meta_str(&m, "xesam:album"), "");
        assert!(!crate::glyphs::blank(" a "), "a title with one visible letter is a title");
    }
}
