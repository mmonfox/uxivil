use std::time::Duration;

pub const HINT: u32 = 8;
pub const BAR: u32 = 44;
pub const CARD_GAP: u32 = 10;
pub const SURFACE_W: u32 = 560;
pub const SURFACE_H: u32 = 600;
pub const REGION_RESTATE: std::time::Duration = std::time::Duration::from_secs(2);
pub const LIST_MAX: f32 = 330.0;
pub const WHEEL_PX: f32 = 100.0;
pub const NOTIF_DRAG_PX: f32 = 56.0;
pub const NOTIF_FLY_PX: f32 = 320.0;
pub const POPUP_FLY_PX: f32 = 108.0;
pub const SWIPE_PX: f32 = 120.0;
pub const VOL_STEP: i16 = 5;
pub const TOAST_MS: u64 = 1600;
pub const APPS_COLS: usize = 4;
pub const APPS_ROWS: usize = 5;
pub const EMOJI_COLS: usize = 6;
pub const APPS_PER_PAGE: usize = APPS_COLS * APPS_ROWS;
pub const APPS_MAX: usize = 60;
pub(crate) const IDLE_LIVE: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Prev,
    Down,
    Up,
    Tab,
}

impl Step {
    pub fn by(self, cols: usize) -> i32 {
        match self {
            Step::Next | Step::Tab => 1,
            Step::Prev => -1,
            Step::Down => cols as i32,
            Step::Up => -(cols as i32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timings {
    pub peek_volume_ms: u64,
    pub peek_layout_ms: u64,
    pub peek_media_ms: u64,
    pub idle_close_s: u64,
}

impl Default for Timings {
    fn default() -> Self {
        Self { peek_volume_ms: 2200, peek_layout_ms: 1800, peek_media_ms: 3400, idle_close_s: 8 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Lock,
    Sleep,
    Restart,
    PowerOff,
}

impl PowerAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lock => "Lock",
            Self::Sleep => "Sleep",
            Self::Restart => "Restart",
            Self::PowerOff => "Power off",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PwPrompt {
    pub ssid: String,
    pub text: String,
    pub show: bool,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Password,
    Auth,
    Search,
    Emoji,
    CalAdd,
    CalAccount,
    Files,
    Reply,
    Timer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    None,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Vol,
    Mic,
    Bright,
    Stream,
}
