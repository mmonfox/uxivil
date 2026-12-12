use std::time::Instant;

use crate::motion::{dur, Anim, Switch};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Apps,
    Cal,
    Wifi,
    Bt,
    Audio,
    Kb,
    Notif,
    Color,
    Power,
    Tiles,
    Input,
    Wall,
    CalSources,
    Emoji,
    Settings,
    Files,
    Clipboard,
    Timer,
    Defaults,
    Tray,
    NotifApps,
}

impl Page {
    pub const ALL: [Page; 21] = [
        Page::Apps,
        Page::Cal,
        Page::Wifi,
        Page::Bt,
        Page::Audio,
        Page::Kb,
        Page::Notif,
        Page::Color,
        Page::Power,
        Page::Tiles,
        Page::Input,
        Page::Wall,
        Page::CalSources,
        Page::Emoji,
        Page::Settings,
        Page::Files,
        Page::Clipboard,
        Page::Timer,
        Page::Defaults,
        Page::Tray,
        Page::NotifApps,
    ];

    pub fn parse(s: &str) -> Option<Page> {
        Some(match s {
            "apps" | "launcher" | "launch" => Page::Apps,
            "calendar" | "cal" => Page::Cal,
            "wifi" | "network" => Page::Wifi,
            "bluetooth" | "bt" => Page::Bt,
            "audio" | "sound" => Page::Audio,
            "keyboard" | "kb" | "layout" => Page::Kb,
            "notifications" | "notif" => Page::Notif,
            "color" | "colour" | "colors" => Page::Color,
            "power" | "session" => Page::Power,
            "tiles" | "rows" => Page::Tiles,
            "input" | "mic" | "microphone" => Page::Input,
            "wallpaper" | "wall" => Page::Wall,
            "calendars" | "sources" => Page::CalSources,
            "emoji" | "emojis" => Page::Emoji,
            "settings" | "config" | "preferences" => Page::Settings,
            "files" | "file" | "browse" => Page::Files,
            "clipboard" | "clip" | "clips" => Page::Clipboard,
            "timer" | "timers" => Page::Timer,
            "defaults" | "default-apps" | "handlers" => Page::Defaults,
            "tray" => Page::Tray,
            "notif-apps" | "muted-apps" | "app-notifications" => Page::NotifApps,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Page::Apps => "Apps",
            Page::Cal => "Calendar",
            Page::Wifi => "Wi-Fi",
            Page::Bt => "Bluetooth",
            Page::Audio => "Audio",
            Page::Kb => "Keyboard",
            Page::Notif => "Notifications",
            Page::Color => "Colour",
            Page::Power => "Power",
            Page::Tiles => "Layout",
            Page::Input => "Microphone",
            Page::Wall => "Wallpaper",
            Page::CalSources => "Calendars",
            Page::Emoji => "Emoji",
            Page::Settings => "Settings",
            Page::Files => "Files",
            Page::Clipboard => "Clipboard",
            Page::Timer => "Timer",
            Page::Defaults => "Default apps",
            Page::Tray => "Tray",
            Page::NotifApps => "App notifications",
        }
    }

    pub fn parent(self) -> Option<View> {
        match self {
            Page::CalSources => Some(View::Page(Page::Cal)),
            Page::Defaults => Some(View::Page(Page::Settings)),
            Page::NotifApps => Some(View::Page(Page::Notif)),
            p if p.master() => None,
            _ => Some(View::Dash(0)),
        }
    }

    pub fn master(self) -> bool {
        matches!(self, Page::Apps | Page::Cal | Page::Notif | Page::Tray)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum View {
    Dash(u8),
    Page(Page),
}

impl View {
    pub fn position(self) -> f32 {
        match self {
            View::Page(Page::Apps) => 0.0,
            View::Page(Page::Cal) => 1.0,
            View::Page(Page::CalSources) => 1.5,
            View::Dash(n) => 2.0 + n as f32 / 256.0,
            View::Page(Page::Notif) => 3.0,
            View::Page(_) => 2.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Entered(Page),
    Left(Page),
    Closed,
}

pub const VIEW_MS: u64 = 200;
pub const PRESENCE_MS: u64 = 140;
const POP_MS: (u64, u64) = (200, 150);

#[derive(Debug, Clone)]
pub struct Nav {
    open: bool,
    board: u8,
    pub view: Switch<View>,
    pub panel: Anim,
}

impl Default for Nav {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl Nav {
    pub fn new(scale: f32) -> Self {
        Self {
            open: false,
            board: 0,
            view: Switch::new(View::Dash(0), dur(scale, VIEW_MS)),
            panel: Anim::new(dur(scale, POP_MS.0), dur(scale, POP_MS.1)),
        }
    }

    pub fn rescale(&mut self, scale: f32) {
        self.view.rescale(dur(scale, VIEW_MS));
        self.panel.rescale(dur(scale, POP_MS.0), dur(scale, POP_MS.1));
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn view(&self) -> View {
        self.view.target()
    }

    pub fn page(&self) -> Option<Page> {
        match (self.open, self.view.target()) {
            (true, View::Page(p)) => Some(p),
            _ => None,
        }
    }

    pub fn showing(&self, p: Page) -> bool {
        self.page() == Some(p)
    }

    pub fn at_root(&self) -> bool {
        self.open && matches!(self.view.target(), View::Dash(_))
    }

    pub fn board(&self) -> u8 {
        self.board
    }

    pub fn showing_board(&self, n: u8) -> bool {
        self.open && self.view.target() == View::Dash(n)
    }

    pub fn start_on(&mut self, n: u8) {
        self.board = n;
        self.view.snap(View::Dash(n));
    }

    pub fn forget_board(&mut self, n: u8, to: u8) {
        if self.board == n {
            self.board = to;
        }
    }

    pub fn direction(&self) -> f32 {
        match self.view.prev() {
            Some(from) if from.position() > self.view.get().position() => -1.0,
            _ => 1.0,
        }
    }

    pub fn step(&mut self, now: Instant) {
        self.panel.step(now);
        self.view.step(now);
        if !self.open && self.panel.settled_off() {
            self.view.snap(View::Dash(self.board));
        }
    }

    pub fn active(&self) -> bool {
        self.panel.active() || self.view.active()
    }

    fn go(&mut self, to: View, now: Instant) -> Vec<Effect> {
        if let View::Dash(n) = to {
            self.board = n;
        }
        let mut fx = Vec::new();
        if !self.open {
            self.view.snap(to);
            self.open = true;
            self.panel.set(true, now);
        } else {
            if self.view.target() == to {
                return fx;
            }
            if let View::Page(from) = self.view.target() {
                fx.push(Effect::Left(from));
            }
            self.view.go(to, now);
        }
        if let View::Page(p) = to {
            fx.push(Effect::Entered(p));
        }
        fx
    }

    pub fn open_root(&mut self, now: Instant) -> Vec<Effect> {
        self.go(View::Dash(self.board), now)
    }

    pub fn show(&mut self, p: Page, now: Instant) -> Vec<Effect> {
        self.go(View::Page(p), now)
    }

    pub fn back(&mut self, now: Instant) -> Vec<Effect> {
        match self.page().map(Page::parent) {
            Some(Some(View::Dash(_))) => self.go(View::Dash(self.board), now),
            Some(Some(to)) => self.go(to, now),
            Some(None) => self.close(now),
            None => Vec::new(),
        }
    }

    pub fn close(&mut self, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        if !self.open {
            return fx;
        }
        if let Some(from) = self.page() {
            fx.push(Effect::Left(from));
        }
        self.open = false;
        self.panel.set(false, now);
        fx.push(Effect::Closed);
        fx
    }

    pub fn toggle_page(&mut self, p: Page, now: Instant) -> Vec<Effect> {
        if self.showing(p) {
            self.close(now)
        } else {
            self.show(p, now)
        }
    }

    pub fn toggle(&mut self, now: Instant) -> Vec<Effect> {
        if self.at_root() {
            self.close(now)
        } else {
            self.go(View::Dash(self.board), now)
        }
    }

    pub fn press_dash(&mut self, n: u8, now: Instant) -> Vec<Effect> {
        if self.showing_board(n) {
            self.close(now)
        } else {
            self.go(View::Dash(n), now)
        }
    }

    pub fn escape(&mut self, now: Instant) -> Vec<Effect> {
        match self.page() {
            Some(p) if !p.master() => self.back(now),
            _ => self.close(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn t0() -> Instant {
        Instant::now()
    }

    fn settle(n: &mut Nav, now: Instant) -> Instant {
        let later = now + Duration::from_secs(2);
        n.step(later);
        later
    }

    #[test]
    fn status_press_opens_the_dashboard_and_closes_it_again() {
        let mut n = Nav::default();
        assert_eq!(n.toggle(t0()), vec![]);
        assert!(n.at_root());
        assert_eq!(n.toggle(t0()), vec![Effect::Closed]);
        assert!(!n.is_open());
    }

    #[test]
    fn calendar_then_status_slides_to_the_dashboard_not_a_stale_page() {
        let mut n = Nav::default();
        let now = t0();
        n.show(Page::Notif, now);
        n.toggle_page(Page::Cal, now);
        assert!(n.showing(Page::Cal));
        assert_eq!(n.direction(), -1.0);
        let now = settle(&mut n, now);
        n.toggle(now);
        assert!(n.at_root());
        assert_eq!(n.direction(), 1.0);
    }

    #[test]
    fn direction_follows_the_pill_order() {
        let mut n = Nav::default();
        let mut now = t0();
        n.show(Page::Apps, now);
        for (page, dir) in [(Page::Cal, 1.0), (Page::Notif, 1.0), (Page::Wifi, -1.0), (Page::Apps, -1.0), (Page::Wifi, 1.0)] {
            n.show(page, now);
            assert_eq!(n.direction(), dir, "{page:?}");
            now = settle(&mut n, now);
        }
        n.back(now);
        assert_eq!(n.direction(), -1.0);
    }

    #[test]
    fn closing_and_reopening_starts_at_root() {
        let mut n = Nav::default();
        let now = t0();
        n.show(Page::Wifi, now);
        n.close(now);
        let now = settle(&mut n, now);
        assert_eq!(n.view(), View::Dash(0));
        n.open_root(now);
        assert!(n.at_root());
    }

    #[test]
    fn opening_a_page_from_closed_does_not_animate() {
        let mut n = Nav::default();
        n.show(Page::Apps, t0());
        assert!(!n.view.active());
        assert!(n.showing(Page::Apps));
    }

    #[test]
    fn page_to_page_reports_left_and_entered() {
        let mut n = Nav::default();
        let now = t0();
        assert_eq!(n.show(Page::Bt, now), vec![Effect::Entered(Page::Bt)]);
        assert_eq!(n.show(Page::Bt, now), vec![]);
        assert_eq!(n.show(Page::Wifi, now), vec![Effect::Left(Page::Bt), Effect::Entered(Page::Wifi)]);
        assert_eq!(n.back(now), vec![Effect::Left(Page::Wifi)]);
        assert_eq!(n.back(now), vec![]);
    }

    #[test]
    fn status_press_on_a_master_goes_to_the_dashboard() {
        let mut n = Nav::default();
        let now = t0();
        n.show(Page::Notif, now);
        n.toggle(now);
        assert!(n.at_root());
        assert!(n.view.active());
    }

    #[test]
    fn bell_toggles_its_page() {
        let mut n = Nav::default();
        let now = t0();
        n.toggle_page(Page::Notif, now);
        assert!(n.showing(Page::Notif));
        n.toggle_page(Page::Notif, now);
        assert!(!n.is_open());
    }

    #[test]
    fn escape_backs_out_of_a_child_and_closes_a_master() {
        let mut n = Nav::default();
        let now = t0();
        n.show(Page::Color, now);
        assert_eq!(n.escape(now), vec![Effect::Left(Page::Color)]);
        assert!(n.at_root());
        assert_eq!(n.escape(now), vec![Effect::Closed]);
        n.show(Page::Apps, now);
        assert_eq!(n.escape(now), vec![Effect::Left(Page::Apps), Effect::Closed]);
        assert_eq!(n.escape(now), vec![]);
    }

    #[test]
    fn a_page_the_bar_opens_has_nowhere_to_go_back_to_and_backing_out_of_it_closes_the_panel() {
        let now = t0();
        for p in Page::ALL {
            let mut n = Nav::default();
            n.open_root(now);
            n.show(p, now);
            n.back(now);
            match p.parent() {
                None => assert!(!n.is_open(), "{p:?} is a top-level surface: there is no dashboard behind it to land on (user, 2026-10-03: \"back button does not make sense, since it is primary UI … there's nowhere to go back … it goes to a dashboard\")"),
                Some(to) => assert_eq!((n.is_open(), n.view()), (true, to), "{p:?} backs out to the page it was reached from"),
            }
        }
        assert_eq!(Page::Tray.parent(), None, "the tray menu is opened from the bar, like the launcher, the calendar and the notifications");
    }

    #[test]
    fn parse_page_names() {
        assert_eq!(Page::parse("bt"), Some(Page::Bt));
        assert_eq!(Page::parse("cal"), Some(Page::Cal));
        assert_eq!(Page::parse("launcher"), Some(Page::Apps));
        assert_eq!(Page::parse("layout"), Some(Page::Kb), "the socket habit stays with the keyboard page");
        assert_eq!(Page::parse("rows"), Some(Page::Tiles));
        assert_eq!(Page::parse("tiles"), Some(Page::Tiles));
        assert_eq!(Page::parse("nope"), None);
    }
}
