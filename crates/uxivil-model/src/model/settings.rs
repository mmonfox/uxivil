use super::*;

use super::popups::{POPUP_IN_MS, POPUP_OUT_MS};
use crate::blocks::Boards;
use crate::motion::in_out;
use crate::pill_items::PillItems;
use uxivil_core::config::{Config, ACCENTS, ACCENT_WALLPAPER, DATE_FORMATS, POSITIONS, THEMES, TIME_FORMATS};

pub const SAVE_DEBOUNCE_MS: u64 = 300;
pub const PEEK_STEP_MS: u64 = 500;
pub const PEEK_MAX_MS: u64 = 10_000;
pub const IDLE_STEP_S: u64 = 5;
pub const IDLE_MAX_S: u64 = 120;
pub const AWAY_STEP_MIN: u64 = 5;
pub const AWAY_MAX_MIN: u64 = 120;
pub const ANIM_SCALES: [f32; 5] = [0.0, 0.7, 1.0, 1.5, 20.0];
pub const ANIM_LABELS: [&str; 5] = ["Off", "Fast", "Normal", "Slow", "Inspect"];
pub const POSITION_LABELS: [&str; 2] = ["Top", "Bottom"];
pub const VIEW_LABELS: [&str; 2] = ["Grid", "List"];
pub const SCREEN_AUTO: &str = "Auto";
pub const RESTART_MS: u64 = 1000;
pub const THEME_LABELS: [&str; 2] = ["Dark", "Light"];
pub const ACCENT_LABELS: [&str; 6] = ["Violet", "Blue", "Green", "Amber", "Pink", "Lime"];
pub const ACCENT_SWATCHES: usize = ACCENTS.len() + 1;
pub const THEME_BLEND_MS: u64 = 300;
pub const HOUR_NEVER: u64 = 24;
const EVENING: u64 = 18;

fn evening_step(hour: u64) -> u64 {
    if hour >= HOUR_NEVER {
        return 0;
    }
    (hour + 24 - EVENING) % 24 + 1
}

fn evening_hour(step: u64) -> u64 {
    if step == 0 {
        return HOUR_NEVER;
    }
    (EVENING + step - 1) % 24
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeKey {
    pub light: bool,
    pub accent: u8,
}

fn theme_key(cfg: &Config, wallpaper_accent: u8) -> ThemeKey {
    let accent = if cfg.accent == ACCENT_WALLPAPER { wallpaper_accent } else { ACCENTS.iter().position(|a| *a == cfg.accent).unwrap_or(0) as u8 };
    ThemeKey { light: cfg.theme == "light", accent }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    Columns,
    PeekVolume,
    PeekLayout,
    PeekMedia,
    IdleClose,
    LockAfter,
    SuspendAfter,
    NightFrom,
    NightUntil,
    QuietFrom,
    QuietUntil,
}

impl Knob {
    pub const PEEKS: [Knob; 3] = [Knob::PeekVolume, Knob::PeekLayout, Knob::PeekMedia];
    pub const NIGHT: [Knob; 2] = [Knob::NightFrom, Knob::NightUntil];
    pub const QUIET: [Knob; 2] = [Knob::QuietFrom, Knob::QuietUntil];
    pub const ALL: [Knob; 11] = [Knob::Columns, Knob::PeekVolume, Knob::PeekLayout, Knob::PeekMedia, Knob::IdleClose, Knob::LockAfter, Knob::SuspendAfter, Knob::NightFrom, Knob::NightUntil, Knob::QuietFrom, Knob::QuietUntil];

    pub fn label(self) -> &'static str {
        match self {
            Knob::Columns => "Tile columns",
            Knob::PeekVolume => "Volume",
            Knob::PeekLayout => "Layout",
            Knob::PeekMedia => "Media",
            Knob::IdleClose => "Idle close",
            Knob::LockAfter => "Lock after",
            Knob::SuspendAfter => "Suspend after",
            Knob::NightFrom | Knob::QuietFrom => "Starts",
            Knob::NightUntil | Knob::QuietUntil => "Ends",
        }
    }

    pub fn step(self) -> u64 {
        match self {
            Knob::Columns => 1,
            Knob::IdleClose => IDLE_STEP_S,
            Knob::LockAfter | Knob::SuspendAfter => AWAY_STEP_MIN,
            Knob::NightFrom | Knob::NightUntil | Knob::QuietFrom | Knob::QuietUntil => 1,
            _ => PEEK_STEP_MS,
        }
    }

    pub fn bounds(self) -> (u64, u64) {
        match self {
            Knob::Columns => (tiles::MIN_COLS as u64, tiles::MAX_COLS as u64),
            Knob::IdleClose => (0, IDLE_MAX_S),
            Knob::LockAfter | Knob::SuspendAfter => (0, AWAY_MAX_MIN),
            Knob::NightFrom | Knob::QuietFrom => (0, 24),
            Knob::NightUntil | Knob::QuietUntil => (0, 23),
            _ => (0, PEEK_MAX_MS),
        }
    }

    pub fn get(self, c: &Config) -> u64 {
        match self {
            Knob::Columns => c.tile_columns as u64,
            Knob::PeekVolume => c.peek_volume_ms,
            Knob::PeekLayout => c.peek_layout_ms,
            Knob::PeekMedia => c.peek_media_ms,
            Knob::IdleClose => c.idle_close_s,
            Knob::LockAfter => c.lock_after_min,
            Knob::SuspendAfter => c.suspend_after_min,
            Knob::NightFrom => evening_step(c.night_from),
            Knob::NightUntil => c.night_until,
            Knob::QuietFrom => evening_step(c.quiet_from),
            Knob::QuietUntil => c.quiet_until,
        }
    }

    fn put(self, c: &mut Config, v: u64) {
        match self {
            Knob::Columns => c.tile_columns = v as usize,
            Knob::PeekVolume => c.peek_volume_ms = v,
            Knob::PeekLayout => c.peek_layout_ms = v,
            Knob::PeekMedia => c.peek_media_ms = v,
            Knob::IdleClose => c.idle_close_s = v,
            Knob::LockAfter => c.lock_after_min = v,
            Knob::SuspendAfter => c.suspend_after_min = v,
            Knob::NightFrom => c.night_from = evening_hour(v),
            Knob::NightUntil => c.night_until = v,
            Knob::QuietFrom => c.quiet_from = evening_hour(v),
            Knob::QuietUntil => c.quiet_until = v,
        }
    }

    fn moved(self, v: u64, d: i32) -> u64 {
        let (lo, hi) = self.bounds();
        let step = self.step() as i64;
        (v as i64 + d as i64 * step).clamp(lo as i64, hi as i64) as u64
    }

    pub fn shown(self, v: u64) -> String {
        match self {
            Knob::Columns => v.to_string(),
            Knob::IdleClose | Knob::LockAfter | Knob::SuspendAfter | Knob::NightFrom | Knob::QuietFrom if v == 0 => "Never".to_string(),
            Knob::NightFrom | Knob::QuietFrom => format!("{:02}:00", evening_hour(v)),
            Knob::NightUntil | Knob::QuietUntil => format!("{v:02}:00"),
            Knob::LockAfter | Knob::SuspendAfter => format!("{v}m"),
            Knob::IdleClose => format!("{v}s"),
            _ => uxivil_core::clock::secs_short(v),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub cfg: Config,
    pub confirm: Confirm,
    pub blend: Switch<ThemeKey>,
    pub screens: Vec<String>,
    pub wallpaper_accent: u8,
    gen: u32,
}

impl Settings {
    pub(super) fn new(cfg: Config, a: f32) -> Self {
        let wallpaper_accent = 0;
        let blend = Switch::new(theme_key(&cfg, wallpaper_accent), dur(a, THEME_BLEND_MS));
        Self { cfg, confirm: Confirm::default(), blend, screens: Vec::new(), wallpaper_accent, gen: 0 }
    }

    pub fn time_index(&self) -> Option<usize> {
        TIME_FORMATS.iter().position(|f| *f == self.cfg.time_format)
    }

    pub fn date_index(&self) -> Option<usize> {
        DATE_FORMATS.iter().position(|f| *f == self.cfg.date_format)
    }

    pub fn position_index(&self) -> Option<usize> {
        POSITIONS.iter().position(|p| *p == self.cfg.position)
    }

    pub fn anim_index(&self) -> Option<usize> {
        ANIM_SCALES.iter().position(|s| (s - self.cfg.anim_scale).abs() < 1e-6)
    }

    pub fn theme_index(&self) -> Option<usize> {
        THEMES.iter().position(|t| *t == self.cfg.theme)
    }

    pub fn accent_index(&self) -> Option<usize> {
        if self.cfg.accent == ACCENT_WALLPAPER {
            return Some(ACCENTS.len());
        }
        ACCENTS.iter().position(|a| *a == self.cfg.accent)
    }

    pub fn theme_blend(&self) -> (ThemeKey, Option<ThemeKey>, f32) {
        (self.blend.get(), self.blend.prev(), in_out(self.blend.progress()))
    }

    pub fn screen_choices(&self) -> Vec<String> {
        let mut out = vec![SCREEN_AUTO.to_string()];
        out.extend(self.screens.iter().cloned());
        if !self.cfg.output.is_empty() && !self.screens.contains(&self.cfg.output) {
            out.push(self.cfg.output.clone());
        }
        out
    }

    pub fn screen_index(&self) -> Option<usize> {
        match self.cfg.output.as_str() {
            "" => Some(0),
            name => self.screen_choices().iter().position(|s| s == name),
        }
    }

    pub fn picks_screens(&self) -> bool {
        self.screens.len() > 1 || !self.cfg.output.is_empty()
    }
}

impl Model {
    pub(super) fn settings_step(&mut self, k: Knob, d: i32, now: Instant, fx: &mut Vec<Effect>) {
        let was = k.get(&self.settings.cfg);
        let v = k.moved(was, d);
        if v == was {
            return;
        }
        k.put(&mut self.settings.cfg, v);
        self.sync_timings();
        self.schedules(now, fx);
        self.settings_touched(now, fx);
    }

    pub(super) fn set_time_format(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(f) = TIME_FORMATS.get(i) else { return };
        if self.settings.cfg.time_format == *f {
            return;
        }
        self.settings.cfg.time_format = f.to_string();
        self.settings_touched(now, fx);
    }

    pub(super) fn set_date_format(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(f) = DATE_FORMATS.get(i) else { return };
        if self.settings.cfg.date_format == *f {
            return;
        }
        self.settings.cfg.date_format = f.to_string();
        self.settings_touched(now, fx);
    }

    pub fn listed(&self, p: Page) -> bool {
        self.view_of(p).is_some_and(|v| v == uxivil_core::config::LIST)
    }

    fn view_of(&self, p: Page) -> Option<&str> {
        match p {
            Page::Apps => Some(&self.settings.cfg.apps_view),
            Page::Files => Some(&self.settings.cfg.files_view),
            _ => None,
        }
    }

    pub fn cols(&self, p: Page) -> usize {
        match (p, self.listed(p)) {
            (p, listed) if listed || self.rows_only(p) => 1,
            (Page::Emoji, _) => EMOJI_COLS,
            _ => APPS_COLS,
        }
    }

    pub fn view_index(&self, p: Page) -> Option<usize> {
        let shown = self.view_of(p)?;
        uxivil_core::config::VIEWS.iter().position(|v| *v == shown)
    }

    pub(super) fn set_view(&mut self, p: Page, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(want) = uxivil_core::config::VIEWS.get(i) else { return };
        if self.view_of(p) == Some(*want) {
            return;
        }
        match p {
            Page::Apps => self.settings.cfg.apps_view = want.to_string(),
            Page::Files => self.settings.cfg.files_view = want.to_string(),
            _ => return,
        }
        self.paging.list.reset();
        self.settings_touched(now, fx);
    }

    pub(super) fn screens_loaded(&mut self, screens: Vec<String>) {
        self.settings.screens = screens;
    }

    pub(super) fn set_screen(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(name) = self.settings.screen_choices().get(i).cloned() else { return };
        let output = if i == 0 { String::new() } else { name.clone() };
        if self.settings.cfg.output == output {
            return;
        }
        self.settings.cfg.output = output;
        fx.push(Effect::Run(Action::SaveConfig(self.settings.cfg.clone())));
        self.toast(&format!("Moving to {name}"), now, fx);
        fx.push(Effect::Timer { after: Duration::from_millis(RESTART_MS), msg: Msg::Restart });
    }

    pub(super) fn set_position(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(p) = POSITIONS.get(i) else { return };
        if self.settings.cfg.position == *p {
            return;
        }
        self.settings.cfg.position = p.to_string();
        self.settings_touched(now, fx);
    }

    pub(super) fn set_theme(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(v) = THEMES.get(i) else { return };
        if self.settings.cfg.theme == *v {
            return;
        }
        self.settings.cfg.theme = v.to_string();
        self.retheme(now, fx);
    }

    pub(super) fn set_accent(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let v = match ACCENTS.get(i) {
            Some(v) => *v,
            None if i == ACCENTS.len() => ACCENT_WALLPAPER,
            None => return,
        };
        if self.settings.cfg.accent == v {
            return;
        }
        self.settings.cfg.accent = v.to_string();
        self.retheme(now, fx);
    }

    pub(super) fn retheme(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let key = theme_key(&self.settings.cfg, self.settings.wallpaper_accent);
        self.settings.blend.go(key, now);
        self.settings_touched(now, fx);
    }

    pub(super) fn set_anim_scale(&mut self, a: f32, now: Instant, fx: &mut Vec<Effect>) {
        if (self.settings.cfg.anim_scale - a).abs() < 1e-6 {
            return;
        }
        self.settings.cfg.anim_scale = a;
        self.rescale(a);
        self.settings_touched(now, fx);
    }

    pub(super) fn edit_layout(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.settings.confirm.disarm();
        self.open_root(now, fx);
        self.grid_edit(true, now, fx);
    }

    pub(super) fn reset_layout(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if !self.settings.confirm.tap(self.run.anim_scale, Msg::ResetLayoutIdle, fx) {
            self.island.touch(now);
            return;
        }
        let made = self.drag.boards.ids();
        self.tiles = Tiles::default();
        self.drag.boards = Boards::default();
        self.drag.pills = PillItems::default();
        for n in &made {
            self.nav.forget_board(*n, self.drag.boards.first());
        }
        self.layout_sync_switches(now);
        self.island.touch(now);
        let files = LayoutSection::ALL.into_iter().map(|s| s.state_name()).chain(made.into_iter().map(LayoutSection::board_file));
        fx.push(Effect::Run(Action::ResetLayout(files.map(str::to_string).collect())));
    }

    pub(super) fn reset_layout_idle(&mut self, g: u32) {
        self.settings.confirm.expire(g);
    }

    pub(super) fn settings_save(&mut self, g: u32, fx: &mut Vec<Effect>) {
        if g == self.settings.gen {
            fx.push(Effect::Run(Action::SaveConfig(self.settings.cfg.clone())));
        }
    }

    fn settings_touched(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        self.settings.gen = self.settings.gen.wrapping_add(1);
        fx.push(Effect::Timer { after: Duration::from_millis(SAVE_DEBOUNCE_MS), msg: Msg::SettingsSave(self.settings.gen) });
    }

    fn sync_timings(&mut self) {
        let c = &self.settings.cfg;
        let t = Timings { peek_volume_ms: c.peek_volume_ms, peek_layout_ms: c.peek_layout_ms, peek_media_ms: c.peek_media_ms, idle_close_s: c.idle_close_s };
        self.run.timings = t;
        self.island.timings = t;
    }

    pub fn clock_time(&self) -> &str {
        pick(self.settings.time_index(), &self.clock.times, &self.clock.time)
    }

    pub fn clock_date(&self) -> &str {
        pick(self.settings.date_index(), &self.clock.dates, &self.clock.date)
    }

    pub fn time_samples(&self) -> Vec<String> {
        samples(&self.clock.times, &TIME_FORMATS)
    }

    pub fn date_samples(&self) -> Vec<String> {
        samples(&self.clock.dates, &DATE_FORMATS)
    }

    pub fn rescale(&mut self, a: f32) {
        self.run.anim_scale = a;
        self.settings.blend.rescale(dur(a, THEME_BLEND_MS));
        self.nav.rescale(a);
        self.island.rescale(a);
        self.radios.rescale(a);
        self.edit.rescale(a);
        self.layout.rescale(a);
        self.prompt.rescale(a);
        self.launcher.rescale(a);
        self.files.rescale(a);
        self.timer.rescale(a);
        self.playback.rescale(a);
        self.emoji.rescale(a);
        self.drag.rescale(a);
        self.cal.rescale(a);
        self.paging.rescale(a);
        self.levels.rescale(a);
        self.presences.rescale(a);
        for (_, x) in &mut self.spaces.on {
            x.rescale(dur(a, PRESENCE_MS), dur(a, PRESENCE_MS));
        }
        for p in &mut self.popups.live {
            p.anim.rescale(dur(a, POPUP_IN_MS), dur(a, POPUP_OUT_MS));
            if let Some(c) = &mut p.slide {
                c.set_tau(tau(a, 0.05));
            }
        }
        self.notices.swipe.rescale(a);
        self.board.swipe.rescale(a);
    }
}

fn pick<'a>(i: Option<usize>, list: &'a [String], fallback: &'a str) -> &'a str {
    match i.and_then(|i| list.get(i)) {
        Some(s) if !s.is_empty() => s,
        _ => fallback,
    }
}

fn samples(list: &[String], formats: &[&'static str]) -> Vec<String> {
    formats.iter().enumerate().map(|(i, f)| list.get(i).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| f.to_string())).collect()
}
