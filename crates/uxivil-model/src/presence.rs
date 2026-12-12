use std::time::Instant;

use crate::blocks::Block;
use crate::pill_items::PillItem;
use crate::motion::{dur, Anim, Bank};
use crate::nav::PRESENCE_MS;
use crate::tiles::Tile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Dots,
    PillApps,
    PillClock,
    PillCal,
    PillBoard(u8),
    Chip(u8, PillItem),
    PillVolume,
    LayoutBadge,
    Music,
    Bluetooth,
    Vpn,
    WifiStatus,
    Battery,
    Bell,
    PillTray,
    TrayItem(u64),
    Block(u8, Block),
    MediaTrack,
    MediaTimes,
    Tile(Tile),
    WallEmpty,
    CalAdd,
    CalAgenda,
    CalAccount,
    CalProvider,
    CalRemove(u64),
    CalEdit(u64),
    CalShown(u64),
    CalRowDelete(usize),
    TilesEdit,
    Search,
    EmojiSearch,
    AppsDots,
    Scanning,
    ClearAll,
    Password,
    PasswordError,
    AuthField,
    AuthInfo,
    AuthError,
    Notif(u32),
    Ws(u32),
    NotifEmpty,
    WifiUnavailable,
    WifiOff,
    WifiEmpty,
    BtEmpty,
    ColorEmpty,
    AppsEmpty,
    PalEmpty,
    DashEmpty(u8),
    AppsGrid,
    AppsRow(usize),
    AppCell(u64),
    AppsAnswer,
    AppsCommand,
    AppsWindows,
    AppsWindow(u64),
    AppsFiles,
    AppsFile(u64),
    BtRefresh,
    BtPaired,
    BtNearby,
    AudioInput,
    AudioInputEmpty,
    AudioApps,
    ColorBody,
    ColorRecent,
    ApLock(usize),
    ApDisconnect(usize),
    NotifDismiss(u32),
    NotifReply(u32),
    CopyHint(usize),
    Stream(u32),
    FilesSearch,
    FilesEmpty,
    FilesChoices(u64),
    ClipEmpty,
    ClipEntry(u64),
    ClipRow(u64),
    ClipClear,
    LayoutReset,
    TimerBody,
    TimerRow(u32),
    TimerClear,
    TimerEmpty,
    PalTile(Tile),
    PalBlock(Block),
    PalPill(PillItem),
    NotifAppsEmpty,
    AppMuted(u64),
}

impl Key {
    pub fn transient(self) -> bool {
        matches!(
            self,
            Key::Notif(_)
                | Key::NotifDismiss(_)
                | Key::ApLock(_)
                | Key::ApDisconnect(_)
                | Key::Stream(_)
                | Key::Ws(_)
                | Key::CalRowDelete(_)
                | Key::CalRemove(_)
                | Key::CalEdit(_)
                | Key::CalShown(_)
                | Key::AppMuted(_)
                | Key::ClipRow(_)
                | Key::ClipEntry(_)
                | Key::FilesChoices(_)
                | Key::AppCell(_)
                | Key::AppsWindow(_)
                | Key::AppsFile(_)
                | Key::NotifReply(_)
                | Key::TrayItem(_)
                | Key::TimerRow(_)
        )
    }
}

pub fn id_of(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

pub fn presence_ms(scale: f32) -> u64 {
    if scale <= 0.0 {
        0
    } else {
        dur(scale, PRESENCE_MS)
    }
}

#[derive(Debug, Clone)]
pub struct Presences {
    bank: Bank<Key, Anim>,
    ms: u64,
    primed: bool,
}

impl Presences {
    pub fn new(scale: f32) -> Self {
        Self { bank: Bank::new(), ms: presence_ms(scale), primed: false }
    }

    pub fn set(&mut self, key: Key, present: bool, now: Instant) {
        match self.bank.get_mut(key) {
            Some(a) => {
                a.set(present, now);
                if self.ms == 0 {
                    a.snap(present);
                }
            }
            None => {
                if !present {
                    return;
                }
                let mut a = Anim::new(self.ms, self.ms);
                a.snap(!self.primed || self.ms == 0);
                if self.primed && self.ms > 0 {
                    a.set(true, now);
                }
                self.bank.set(key, a);
            }
        }
    }

    pub fn arrive(&mut self, key: Key) {
        let ms = self.ms;
        self.bank.entry(key, || Anim::new(ms, ms)).snap(true);
    }

    pub fn forget(&mut self, key: Key) {
        self.bank.remove(key);
    }

    pub fn count(&self, pick: impl Fn(Key) -> bool) -> usize {
        self.bank.keys().filter(|k| pick(*k)).count()
    }

    pub fn rescale(&mut self, scale: f32) {
        self.ms = presence_ms(scale);
        let ms = self.ms;
        self.bank.rescale(|a| {
            a.rescale(ms, ms);
            if ms == 0 {
                let settled = a.target();
                a.snap(settled);
            }
        });
    }

    pub fn prime(&mut self) {
        self.primed = true;
    }

    pub fn retire(&mut self, now: Instant, keep: impl Fn(Key) -> bool) {
        let gone: Vec<Key> = self.bank.keys().filter(|k| k.transient() && !keep(*k)).collect();
        for k in gone {
            self.set(k, false, now);
        }
    }

    pub fn k(&self, key: Key) -> f32 {
        self.bank.get(key).map(|a| a.k()).unwrap_or(0.0)
    }

    pub fn entering(&self, key: Key) -> bool {
        self.bank.get(key).is_some_and(|a| a.target())
    }

    pub fn rest(&self, key: Key, after: bool) -> f32 {
        let Some(a) = self.bank.get(key) else { return 0.0 };
        match (after, a.active()) {
            (true, _) => f32::from(u8::from(a.target())),
            (false, true) => f32::from(u8::from(!a.target())),
            (false, false) => a.k(),
        }
    }

    pub fn shown(&self, key: Key) -> bool {
        self.bank.get(key).is_some_and(|a| a.target() || a.active())
    }

    pub fn step(&mut self, now: Instant) {
        self.bank.step(|_, a| {
            a.step(now);
        });
        self.bank.retire(|k, a| k.transient() && !a.target() && !a.active());
    }

    pub fn active(&self) -> bool {
        self.bank.active(|a| a.active())
    }

    pub fn snapshot(&self) -> Vec<(Key, f32)> {
        let mut v: Vec<(Key, f32)> = self.bank.iter().map(|(k, a)| (*k, a.k())).collect();
        v.sort_by(|a, b| format!("{:?}", a.0).cmp(&format!("{:?}", b.0)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    #[test]
    fn first_sight_snaps_later_changes_animate() {
        let mut p = Presences::new(1.0);
        p.set(Key::Music, true, at(0));
        assert_eq!(p.k(Key::Music), 1.0);
        assert!(!p.active());
        p.set(Key::Music, false, at(0));
        assert!(p.active());
        p.step(at(85));
        assert!(p.k(Key::Music) > 0.0 && p.k(Key::Music) < 1.0);
        assert!(p.shown(Key::Music));
        p.step(at(400));
        assert_eq!(p.k(Key::Music), 0.0);
        assert!(!p.shown(Key::Music));
    }

    #[test]
    fn unknown_keys_are_absent() {
        let p = Presences::new(1.0);
        assert_eq!(p.k(Key::Vpn), 0.0);
        assert!(!p.shown(Key::Vpn));
    }

    #[test]
    fn retiring_a_key_fades_it_out_and_forgets_it() {
        let mut p = Presences::new(1.0);
        p.set(Key::Stream(4), true, at(0));
        p.set(Key::ApLock(1), true, at(0));
        p.retire(at(0), |k| k == Key::ApLock(1));
        p.step(at(500));
        assert!(!p.shown(Key::Stream(4)));
        assert!(p.shown(Key::ApLock(1)));
        assert_eq!(p.bank.len(), 1);
    }

    #[test]
    fn a_zero_scale_snaps_a_presence_instead_of_holding_the_default() {
        let mut p = Presences::new(0.0);
        p.prime();
        p.set(Key::Music, true, at(0));
        assert_eq!(p.k(Key::Music), 1.0);
        assert!(!p.active());
        p.set(Key::Music, false, at(0));
        assert_eq!(p.k(Key::Music), 0.0);
        assert!(!p.active());
        assert!(!p.shown(Key::Music));
    }

    #[test]
    fn rescaling_to_zero_settles_everything_that_was_in_flight() {
        let mut p = Presences::new(1.0);
        p.set(Key::Music, true, at(0));
        p.set(Key::Music, false, at(0));
        p.step(at(70));
        assert!(p.active());
        p.rescale(0.0);
        assert_eq!(p.k(Key::Music), 0.0);
        assert!(!p.active());
    }

    #[test]
    fn rescaling_mid_flight_keeps_progress_instead_of_restarting() {
        let mut p = Presences::new(1.0);
        p.set(Key::Music, true, at(0));
        p.set(Key::Music, false, at(0));
        p.step(at(85));
        let mid = p.k(Key::Music);
        assert!(mid > 0.0 && mid < 1.0);
        p.rescale(2.0);
        assert_eq!(p.k(Key::Music), mid, "a speed change must not restart an in-flight presence");
        assert!(p.active());
    }

    #[test]
    fn arriving_again_mid_fade_snaps_straight_back_to_shown() {
        let mut p = Presences::new(1.0);
        p.set(Key::Music, true, at(0));
        p.set(Key::Music, false, at(0));
        p.step(at(85));
        assert!(p.k(Key::Music) < 1.0);
        p.arrive(Key::Music);
        assert_eq!(p.k(Key::Music), 1.0);
        assert!(!p.active());
    }

    #[test]
    fn notification_rows_are_forgotten_once_gone() {
        let mut p = Presences::new(1.0);
        p.set(Key::Notif(7), true, at(0));
        p.set(Key::Notif(7), false, at(0));
        p.step(at(500));
        assert!(!p.shown(Key::Notif(7)));
        assert_eq!(p.bank.len(), 0);
    }
}

pub fn dot_widths(pages: usize, position: f32, dot: f32, active: f32) -> Vec<f32> {
    (0..pages).map(|i| dot + (active - dot) * (1.0 - (i as f32 - position).abs()).clamp(0.0, 1.0)).collect()
}

#[cfg(test)]
mod dot_tests {
    use super::*;

    #[test]
    fn dots_hand_over_width_smoothly() {
        assert_eq!(dot_widths(3, 0.0, 6.0, 14.0), vec![14.0, 6.0, 6.0]);
        assert_eq!(dot_widths(3, 1.0, 6.0, 14.0), vec![6.0, 14.0, 6.0]);
        let mid = dot_widths(3, 0.5, 6.0, 14.0);
        assert_eq!(mid, vec![10.0, 10.0, 6.0]);
    }
}

#[cfg(test)]
mod arrival_tests {
    use super::*;
    use std::time::Duration;

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    #[test]
    fn keys_seen_after_priming_animate_in_instead_of_snapping() {
        let mut p = Presences::new(1.0);
        p.set(Key::Notif(1), true, at(0));
        assert_eq!(p.k(Key::Notif(1)), 1.0);
        p.prime();
        p.set(Key::Notif(2), true, at(0));
        assert_eq!(p.k(Key::Notif(2)), 0.0);
        assert!(p.active());
        p.step(at(400));
        assert_eq!(p.k(Key::Notif(2)), 1.0);
    }
}
