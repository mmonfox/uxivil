use super::*;

#[derive(Default)]
pub struct Features {
    pub pinned: bool,
    pub night: bool,
    pub lock: bool,
    pub screenshot: bool,
    pub record: bool,
    pub load: bool,
    pub pick: bool,
    pub copy: bool,
    pub type_text: bool,
    pub colors: Vec<String>,
    pub recent_apps: Vec<String>,
    pub tiles: Vec<String>,
    pub boards: Vec<(u8, Vec<String>)>,
    pub pill: Vec<String>,
    pub wallpapers: bool,
    pub emoji: bool,
    pub emoji_recents: Vec<String>,
    pub muted: Vec<String>,
    pub config: uxivil_core::config::Config,
}

impl Features {
    pub fn timings(&self) -> Timings {
        let c = &self.config;
        Timings { peek_volume_ms: c.peek_volume_ms, peek_layout_ms: c.peek_layout_ms, peek_media_ms: c.peek_media_ms, idle_close_s: c.idle_close_s }
    }
}

pub(super) fn hover<T: PartialEq>(current: Option<T>, id: T, over: bool) -> Option<T> {
    match (over, current) {
        (true, _) => Some(id),
        (false, Some(c)) if c == id => None,
        (false, other) => other,
    }
}

pub fn id_hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

pub fn tile_key(t: Tile) -> Key {
    Key::Tile(t)
}

