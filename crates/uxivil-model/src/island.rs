use std::time::{Duration, Instant};

use crate::model::Timings;
use crate::motion::{dur, Anim, Bank, Switch};
use crate::nav::{Page, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peek {
    Volume,
    Brightness,
    Layout,
    Media,
    Copy,
}

impl Peek {
    pub fn hold(self, t: &Timings, scale: f32) -> Duration {
        Duration::from_millis(dur(
            scale,
            match self {
                Peek::Volume | Peek::Brightness => t.peek_volume_ms,
                Peek::Layout => t.peek_layout_ms,
                Peek::Media => t.peek_media_ms,
                Peek::Copy => t.peek_layout_ms,
            },
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Status,
    Peek(Peek),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fx {
    Dwell(Instant),
    HideLater,
    PeekEnd(u32, Duration),
}

pub const DWELL_MS: u64 = 140;
pub const HIDE_DELAY_MS: u64 = 450;
const LIVE: Duration = Duration::from_secs(3);
pub const SLOT_MS: u64 = 180;
pub const REVEAL_MS: u64 = 200;
pub const HIDE_MS: u64 = 150;
pub const TAB_MS: u64 = 120;
pub const TABS: [View; 3] = [View::Page(Page::Apps), View::Page(Page::Cal), View::Page(Page::Notif)];

#[derive(Debug, Clone)]
pub struct Island {
    pub reveal: Anim,
    pub slot: Switch<Slot>,
    tabs: Bank<View, Anim>,
    tab_hover: Bank<View, Anim>,
    hover: bool,
    sealed: bool,
    last_input: Instant,
    dwell: Option<Instant>,
    pub pinned: bool,
    pub timings: Timings,
    peek_gen: u32,
    hide_ms: u64,
    scale: f32,
}

impl Island {
    pub fn new(pinned: bool, scale: f32, timings: Timings, now: Instant) -> Self {
        let hide_ms = dur(scale, HIDE_MS);
        let mut reveal = Anim::new(dur(scale, REVEAL_MS), hide_ms);
        if pinned {
            reveal.snap(true);
        }
        Self {
            reveal,
            slot: Switch::new(Slot::Status, dur(scale, SLOT_MS)),
            tabs: Bank::from_keys(TABS, |_| Anim::new(dur(scale, TAB_MS), dur(scale, TAB_MS))),
            tab_hover: Bank::from_keys(TABS, |_| Anim::new(dur(scale, TAB_MS), dur(scale, TAB_MS))),
            hover: false,
            sealed: false,
            last_input: now - Duration::from_secs(60),
            dwell: None,
            pinned,
            timings,
            peek_gen: 0,
            hide_ms,
            scale,
        }
    }

    pub fn rescale(&mut self, scale: f32) {
        self.scale = scale;
        self.hide_ms = dur(scale, HIDE_MS);
        self.reveal.rescale(dur(scale, REVEAL_MS), self.hide_ms);
        self.slot.rescale(dur(scale, SLOT_MS));
        self.tabs.rescale(|a| a.rescale(dur(scale, TAB_MS), dur(scale, TAB_MS)));
        self.tab_hover.rescale(|a| a.rescale(dur(scale, TAB_MS), dur(scale, TAB_MS)));
    }

    pub fn set_tab(&mut self, v: View, on: bool, now: Instant) {
        let ms = dur(self.scale, TAB_MS);
        self.tabs.entry(v, || Anim::new(ms, ms)).set(on, now);
    }

    pub fn hover_tab(&mut self, v: View, over: bool, now: Instant) {
        let ms = dur(self.scale, TAB_MS);
        self.tab_hover.entry(v, || Anim::new(ms, ms)).set(over, now);
    }

    pub fn tab_k(&self, v: View) -> f32 {
        self.tabs.get(v).map(|a| a.k()).unwrap_or(0.0)
    }

    pub fn tab_hover_k(&self, v: View) -> f32 {
        self.tab_hover.get(v).map(|a| a.k()).unwrap_or(0.0)
    }

    pub fn hide_duration(&self) -> Duration {
        Duration::from_millis(self.hide_ms)
    }

    pub fn dwell_delay(&self) -> Duration {
        Duration::from_millis(dur(self.scale, DWELL_MS))
    }

    pub fn hide_delay(&self) -> Duration {
        Duration::from_millis(dur(self.scale, HIDE_DELAY_MS))
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn visible(&self) -> bool {
        !self.reveal.settled_off()
    }

    pub fn shown(&self) -> bool {
        self.reveal.target()
    }

    pub fn hovered(&self) -> bool {
        self.hover
    }

    pub fn peek(&self) -> Option<Peek> {
        match self.slot.get() {
            Slot::Peek(p) => Some(p),
            Slot::Status => None,
        }
    }

    pub fn live(&self, now: Instant, within: Duration) -> bool {
        self.hover || now.saturating_duration_since(self.last_input) < within
    }

    pub fn touch(&mut self, now: Instant) {
        self.last_input = now;
    }

    pub fn show(&mut self, now: Instant) {
        self.reveal.set(true, now);
    }

    pub fn show_at_once(&mut self) {
        self.reveal.snap(true);
    }

    pub fn hide(&mut self, now: Instant) {
        if !self.pinned {
            self.reveal.set(false, now);
        }
    }

    pub fn unseal(&mut self) {
        self.sealed = false;
        self.dwell = None;
    }

    pub fn linger(&mut self, now: Instant) {
        self.hover = true;
        self.last_input = now;
        self.unseal();
    }

    pub fn hide_until_leave(&mut self, now: Instant) {
        self.hide(now);
        self.sealed = !self.pinned;
    }

    pub fn motion(&mut self, inside: bool, now: Instant) -> Vec<Fx> {
        if !inside {
            self.out();
            return vec![];
        }
        self.hover = true;
        self.last_input = now;
        if self.sealed {
            return vec![];
        }
        if self.reveal.settled_off() {
            if self.dwell.is_none() {
                self.dwell = Some(now);
                return vec![Fx::Dwell(now)];
            }
            return vec![];
        }
        if !self.reveal.target() {
            self.reveal.set(true, now);
        }
        if self.peek().is_some() {
            self.slot.go(Slot::Status, now);
        }
        vec![]
    }

    pub fn dwell_done(&mut self, t0: Instant, now: Instant) -> bool {
        if self.dwell != Some(t0) {
            return false;
        }
        self.dwell = None;
        if self.hover && self.reveal.settled_off() {
            self.reveal.set(true, now);
            return true;
        }
        false
    }

    pub fn leave(&mut self) -> Vec<Fx> {
        self.out();
        vec![Fx::HideLater]
    }

    fn out(&mut self) {
        self.hover = false;
        self.sealed = false;
        self.dwell = None;
    }

    pub fn start_peek(&mut self, p: Peek, now: Instant) -> Vec<Fx> {
        self.peek_gen = self.peek_gen.wrapping_add(1);
        if !self.reveal.target() {
            self.hover = false;
            self.slot.snap(Slot::Peek(p));
        } else {
            self.slot.go(Slot::Peek(p), now);
        }
        self.reveal.set(true, now);
        vec![Fx::PeekEnd(self.peek_gen, p.hold(&self.timings, self.scale))]
    }

    pub fn peek_end(&mut self, gen: u32, keep: bool, now: Instant) {
        if gen != self.peek_gen || self.peek().is_none() {
            return;
        }
        if keep || self.pinned || self.live(now, LIVE) {
            self.slot.go(Slot::Status, now);
        } else {
            self.reveal.set(false, now);
        }
    }

    pub fn clear_peek(&mut self, _now: Instant) {
        self.slot.snap(Slot::Status);
    }

    pub fn step(&mut self, now: Instant) -> bool {
        let hid = self.reveal.step(now);
        self.slot.step(now);
        for (_, a) in self.tabs.iter_mut() {
            a.step(now);
        }
        for (_, a) in self.tab_hover.iter_mut() {
            a.step(now);
        }
        if hid {
            self.hover = false;
            self.slot.snap(Slot::Status);
        }
        hid
    }

    pub fn in_motion(&self) -> Option<&'static str> {
        None.or_else(|| self.reveal.active().then_some("island reveal"))
            .or_else(|| self.slot.active().then_some("island slot"))
            .or_else(|| self.tabs.active(Anim::active).then_some("island tabs"))
            .or_else(|| self.tab_hover.active(Anim::active).then_some("island tab hover"))
    }

    pub fn active(&self) -> bool {
        self.in_motion().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dismissed_island_stays_hidden_until_the_pointer_leaves() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.motion(true, at(0));
        i.dwell_done(at(0), at(200));
        assert!(i.shown());
        i.hide_until_leave(at(300));
        i.motion(true, at(310));
        assert!(!i.shown());
        i.motion(false, at(320));
        i.motion(true, at(330));
        i.dwell_done(at(330), at(500));
        assert!(i.shown());
    }

    #[test]
    fn a_cursor_left_event_also_breaks_the_dismiss_seal() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.hide_until_leave(at(0));
        i.leave();
        assert_eq!(i.motion(true, at(100)), vec![Fx::Dwell(at(100))]);
        assert!(i.dwell_done(at(100), at(300)));
        assert!(i.shown());
    }

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    #[test]
    fn dwell_reveals_only_if_still_hovered() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        assert_eq!(i.motion(true, at(0)), vec![Fx::Dwell(at(0))]);
        assert_eq!(i.motion(true, at(10)), vec![]);
        i.leave();
        assert!(!i.dwell_done(at(0), at(140)));
        assert!(!i.shown());
        assert_eq!(i.motion(true, at(200)), vec![Fx::Dwell(at(200))]);
        assert!(i.dwell_done(at(200), at(340)));
        assert!(i.shown());
    }

    #[test]
    fn hover_reverses_a_hide_in_progress_and_drops_the_peek() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Volume, at(0));
        i.step(at(300));
        i.peek_end(1, false, at(2300));
        assert!(!i.shown());
        i.step(at(2350));
        assert!(i.visible());
        i.motion(true, at(2350));
        assert!(i.shown());
        assert_eq!(i.slot.get(), Slot::Status);
    }

    #[test]
    fn peek_from_hidden_snaps_content_and_shows() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        let fx = i.start_peek(Peek::Media, at(0));
        assert_eq!(fx, vec![Fx::PeekEnd(1, Peek::Media.hold(&Timings::default(), 1.0))]);
        assert!(!i.slot.active());
        assert_eq!(i.peek(), Some(Peek::Media));
        assert!(i.shown());
    }

    #[test]
    fn peek_while_shown_cross_fades_the_slot() {
        let mut i = Island::new(true, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Layout, at(0));
        assert!(i.slot.active());
        assert_eq!(i.slot.prev(), Some(Slot::Status));
    }

    #[test]
    fn stale_peek_end_is_ignored() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Volume, at(0));
        i.start_peek(Peek::Volume, at(100));
        i.peek_end(1, false, at(2200));
        assert!(i.shown());
        i.peek_end(2, false, at(2300));
        assert!(!i.shown());
        assert_eq!(i.peek(), Some(Peek::Volume));
    }

    #[test]
    fn opening_a_popover_shows_status_at_once_instead_of_fading_the_peek() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Volume, at(0));
        i.step(at(300));
        assert_eq!(i.slot.get(), Slot::Peek(Peek::Volume));
        i.clear_peek(at(300));
        assert_eq!(i.slot.get(), Slot::Status);
        assert!(!i.slot.active());
    }

    #[test]
    fn peek_end_keeps_the_island_when_something_holds_it() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Volume, at(0));
        i.peek_end(1, true, at(2200));
        assert!(i.shown());
        assert_eq!(i.slot.get(), Slot::Status);
    }

    #[test]
    fn hiding_resets_hover_and_content() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Volume, at(0));
        i.step(at(300));
        i.hide(at(300));
        assert!(i.step(at(600)));
        assert!(!i.hovered());
        assert_eq!(i.slot.get(), Slot::Status);
        assert!(!i.visible());
    }

    #[test]
    fn pinned_never_hides() {
        let mut i = Island::new(true, 1.0, Timings::default(), at(0));
        i.hide(at(0));
        assert!(i.shown());
    }

    #[test]
    fn hovering_a_live_peek_hands_the_pill_back_to_status() {
        let mut i = Island::new(true, 1.0, Timings::default(), at(0));
        i.start_peek(Peek::Volume, at(0));
        i.step(at(300));
        assert_eq!(i.peek(), Some(Peek::Volume));
        assert!(i.shown());
        i.motion(true, at(300));
        assert_eq!(i.slot.target(), Slot::Status);
    }

    #[test]
    fn live_needs_recent_input() {
        let mut i = Island::new(false, 1.0, Timings::default(), at(0));
        i.motion(true, at(1000));
        assert!(i.live(at(9000), Duration::from_secs(3)));
        i.leave();
        assert!(i.live(at(2000), Duration::from_secs(3)));
        assert!(!i.live(at(5000), Duration::from_secs(3)));
        i.touch(at(5000));
        assert!(i.live(at(5000), Duration::from_secs(3)));
    }
}
