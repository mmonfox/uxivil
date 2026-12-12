pub mod diff;
pub mod render;
pub mod script;
pub mod stubs;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod row_tests;
#[cfg(test)]
mod drag_lift_tests;
#[cfg(test)]
mod launcher_tests;
#[cfg(test)]
mod popup_tests;
#[cfg(test)]
mod icon_tests;
#[cfg(test)]
mod account_tests;
#[cfg(test)]
mod dash_tests;
#[cfg(test)]
mod cal_tests;
#[cfg(test)]
mod emoji_tests;
#[cfg(test)]
mod script_tests;
#[cfg(test)]
mod timer_tests;
#[cfg(test)]
mod island_tests;
#[cfg(test)]
mod tray_tests;
#[cfg(test)]
mod position_tests;
#[cfg(test)]
mod off_bar_tests;
#[cfg(test)]
mod long_tests;
#[cfg(test)]
mod soak_tests;
#[cfg(test)]
mod tile_tests;
#[cfg(test)]
mod auth_tests;
#[cfg(test)]
mod theme_tests;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::keyboard::{self, key, Key, Location, Modifiers};
use iced::mouse;
use iced::{Event, Point, Size};
use iced_runtime::user_interface::Cache;
use uxivil_core::config::Config;
use uxivil_model::model::{Action, Effect, Features, Field, KeyMode, Model, Msg, SURFACE_H, SURFACE_W};

use render::{Canvas, Ui};

pub const FRAME_MS: u64 = 16;
const EFFECT_DEPTH: usize = 32;

pub struct Options {
    pub scale: f32,
    pub anim_scale: f32,
    pub position: String,
    pub theme: String,
    pub accent: String,
    pub width: u32,
    pub height: u32,
    pub pinned: bool,
    pub lock: bool,
    pub tiles: Vec<String>,
    pub blocks: Vec<String>,
    pub boards: Vec<(u8, Vec<String>)>,
    pub island: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            scale: 1.0,
            anim_scale: 1.0,
            position: "top".into(),
            theme: "dark".into(),
            accent: "violet".into(),
            width: SURFACE_W,
            height: SURFACE_H,
            pinned: true,
            lock: true,
            tiles: Vec::new(),
            blocks: Vec::new(),
            boards: Vec::new(),
            island: Vec::new(),
        }
    }
}

fn features(options: &Options) -> Features {
    Features {
        pinned: options.pinned,
        night: true,
        lock: options.lock,
        screenshot: true,
        record: true,
        load: true,
        pick: true,
        copy: true,
        type_text: true,
        colors: vec!["#D0BCFF".into(), "#7FD8B4".into(), "#FFD08A".into()],
        recent_apps: Vec::new(),
        tiles: options.tiles.clone(),
        boards: std::iter::once((0, options.blocks.clone())).chain(options.boards.iter().cloned()).collect(),
        pill: options.island.clone(),
        wallpapers: true,
        emoji: uxivil_core::emoji::available(),
        emoji_recents: Vec::new(),
        muted: Vec::new(),
        config: Config { anim_scale: options.anim_scale, position: options.position.clone(), theme: options.theme.clone(), accent: options.accent.clone(), ..Config::default() },
    }
}

pub struct Sim {
    pub model: Model,
    pub canvas: Canvas,
    pub log: Vec<String>,
    pub focus: Option<Field>,
    pub keyboard: KeyMode,
    pub region: u32,
    cache: Cache,
    now: Instant,
    timers: Vec<(Instant, Msg)>,
    cursor: Point,
    pending_focus: Option<Field>,
    scratch: PathBuf,
}

impl Sim {
    pub fn island_seats(&self) -> Vec<(uxivil_model::pill_items::PillItem, uxivil_model::geom::Rect)> {
        let (tabs, chips) = crate::views::pill::geometry(&self.model);
        tabs.into_iter().chain(chips.into_iter().map(|(_, c, r)| (c, r))).collect()
    }

    pub fn new(options: &Options) -> Self {
        let now = Instant::now();
        let scratch = stubs::scratch_dir().expect("scratch directory");
        let mut sim = Self {
            model: Model::new(features(options), now),
            canvas: Canvas::new(options.width, options.height, options.scale),
            log: Vec::new(),
            focus: None,
            keyboard: KeyMode::None,
            region: 0,
            cache: Cache::default(),
            now,
            timers: Vec::new(),
            cursor: Point::new(-1.0, -1.0),
            pending_focus: None,
            scratch,
        };
        sim.dispatch(Msg::Start);
        for msg in stubs::samples(&sim.scratch.clone()) {
            sim.dispatch(msg);
        }
        sim
    }

    pub fn scratch(&self) -> &Path {
        &self.scratch
    }

    pub fn hold_open(&mut self) {
        self.dispatch(Msg::SettingsStep(uxivil_model::model::Knob::IdleClose, -100));
    }

    pub fn dispatch(&mut self, msg: Msg) {
        let mut queue = std::collections::VecDeque::from([msg]);
        let mut depth = 0;
        while let Some(next) = queue.pop_front() {
            depth += 1;
            if depth > EFFECT_DEPTH {
                break;
            }
            let effects = self.model.update(next, self.now);
            for effect in effects {
                queue.extend(self.effect(effect));
            }
            self.sync();
        }
    }

    fn sync(&mut self) {
        self.model.set_list_view(crate::views::list_view(&self.model));
        self.model.set_popup_band(crate::views::popups::band_h(&self.model));
        self.model.pair_travels_to(crate::views::root::pair_target(&self.model));
        self.model.set_geom(crate::views::root::geometry(&self.model));
        crate::views::forget(&self.model);
    }

    fn effect(&mut self, effect: Effect) -> Vec<Msg> {
        match effect {
            Effect::Timer { after, msg } => {
                self.timers.push((self.now + after, msg));
                Vec::new()
            }
            Effect::Focus(field) => {
                self.focus = Some(field);
                self.pending_focus = Some(field);
                Vec::new()
            }
            Effect::Keyboard(mode) => {
                self.keyboard = mode;
                Vec::new()
            }
            Effect::Region(h) => {
                self.region = h;
                Vec::new()
            }
            Effect::Run(action) => {
                self.log.push(format!("run {action:?}"));
                self.respond(action)
            }
        }
    }

    fn respond(&self, action: Action) -> Vec<Msg> {
        match action {
            Action::LoadApps => vec![Msg::AppsLoaded(stubs::apps())],
            Action::LoadWalls => vec![Msg::WallsLoaded(uxivil_core::wallpaper::black_at(self.scratch.join("black.png")), Vec::new(), None)],
            Action::SampleWallpaperAccent(path) => uxivil_core::wallpaper::accent_for(&path).map(Msg::WallpaperAccent).into_iter().collect(),
            Action::LoadCalSources => vec![Msg::CalSourcesLoaded(Vec::new())],
            Action::CalProbe(_, provider, _, gen) => vec![Msg::CalProbed(gen, stubs::probed(provider))],
            Action::LoadEmojiRecents => vec![Msg::EmojiRecents(Vec::new())],
            Action::LoadEvents(y, m) => vec![Msg::EventsLoaded(y, m, stubs::calendar_events(stubs::today()).2)],
            Action::FilesCd(gen, path) => vec![Msg::Files(stubs::listing(gen, path.as_deref().unwrap_or(&self.scratch)))],
            Action::TrayMenu(id) => vec![Msg::TrayMenuLoaded(id, stubs::tray_menu())],
            _ => Vec::new(),
        }
    }

    pub fn tick(&mut self, ms: u64) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(FRAME_MS);
            left -= step;
            self.now += Duration::from_millis(step);
            self.fire_timers();
            if self.model.animating() {
                self.dispatch(Msg::Tick);
                self.feed(&[Event::Window(iced::window::Event::RedrawRequested(self.now))]);
            }
        }
    }

    pub fn settle(&mut self) {
        const CAP: usize = 4000;
        let mut frames = 0;
        while self.model.animating() {
            self.tick(FRAME_MS);
            frames += 1;
            assert!(frames < CAP, "the shell never stopped animating: {} frames of {FRAME_MS} ms", CAP);
        }
    }

    pub fn settle_through_timers(&mut self) {
        const CAP: usize = 4000;
        let mut frames = 0;
        while self.model.animating() || self.timers.iter().any(|(_, msg)| !matches!(msg, Msg::IpcIdle(_))) {
            self.tick(FRAME_MS);
            frames += 1;
            assert!(frames < CAP, "the shell never settled through its timers: {} frames of {FRAME_MS} ms", CAP);
        }
    }

    fn fire_timers(&mut self) {
        while let Some(i) = self.timers.iter().position(|(at, _)| *at <= self.now) {
            let (_, msg) = self.timers.remove(i);
            self.dispatch(msg);
        }
    }

    fn with_ui<T>(&mut self, run: impl FnOnce(&mut Ui<'_>, &mut Canvas, mouse::Cursor) -> T) -> T {
        let cursor = if self.cursor.x < 0.0 { mouse::Cursor::Unavailable } else { mouse::Cursor::Available(self.cursor) };
        let size = self.canvas.logical_size();
        let cache = std::mem::take(&mut self.cache);
        let mut ui = Ui::build(crate::views::shell(&self.model), Size::new(size.width, size.height), cache, self.canvas.renderer());
        if let Some(field) = self.pending_focus.take() {
            let mut operation = iced::advanced::widget::operation::focusable::focus::<()>(iced::advanced::widget::Id::new(crate::views::field_id(field)));
            ui.operate(self.canvas.renderer(), &mut operation);
        }
        let out = run(&mut ui, &mut self.canvas, cursor);
        self.cache = ui.into_cache();
        out
    }

    pub fn feed(&mut self, events: &[Event]) {
        let mut messages = Vec::new();
        self.with_ui(|ui, canvas, cursor| {
            let _ = ui.update(events, cursor, canvas.renderer(), &mut iced::advanced::clipboard::Null, &mut messages);
        });
        for msg in messages {
            self.dispatch(msg);
        }
        for event in events {
            if let Some(msg) = crate::subs::event_msg(event) {
                self.dispatch(msg);
            }
        }
    }

    pub fn shot(&mut self) -> tiny_skia::Pixmap {
        self.with_ui(|ui, canvas, cursor| canvas.present(ui, cursor))
    }

    pub fn write_shot(&mut self, path: &Path) -> std::io::Result<()> {
        let pixmap = self.shot();
        render::save_png(&pixmap, path)
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.cursor = Point::new(x, y);
        self.feed(&[Event::Mouse(mouse::Event::CursorMoved { position: self.cursor })]);
    }

    pub fn press(&mut self) {
        self.feed(&[Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
    }

    pub fn release(&mut self) {
        self.feed(&[Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
    }

    pub fn click(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
        self.press();
        self.release();
    }

    pub fn right_click(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
        self.feed(&[Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)), Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right))]);
    }

    pub fn hold(&mut self, x: f32, y: f32, ms: u64) {
        self.move_to(x, y);
        self.press();
        self.tick(ms);
        self.release();
    }

    pub fn drag(&mut self, from: (f32, f32), to: (f32, f32), steps: u32, ms: u64) {
        self.move_to(from.0, from.1);
        self.press();
        let steps = steps.max(1);
        let per = ms / steps as u64;
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            self.move_to(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
            self.tick(per);
        }
        self.release();
    }

    pub fn wheel(&mut self, x: f32, y: f32, dy: f32) {
        self.move_to(x, y);
        self.feed(&[Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x: 0.0, y: dy } })]);
    }

    pub fn key(&mut self, named: key::Named) {
        self.feed(&stroke(Key::Named(named), None, Modifiers::default()));
    }

    pub fn select_all(&mut self) {
        let ctrl = Modifiers::CTRL;
        let mut events = vec![Event::Keyboard(keyboard::Event::ModifiersChanged(ctrl))];
        events.extend(stroke(Key::Character("a".into()), Some("a"), ctrl));
        events.push(Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::default())));
        self.feed(&events);
    }

    pub fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            let one = ch.to_string();
            self.feed(&stroke(Key::Character(one.as_str().into()), Some(&one), Modifiers::default()));
            self.tick(FRAME_MS);
        }
    }
}

fn stroke(key: Key, text: Option<&str>, modifiers: Modifiers) -> [Event; 2] {
    [
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers,
            text: text.map(Into::into),
        }),
        Event::Keyboard(keyboard::Event::KeyReleased { key, location: Location::Standard, modifiers }),
    ]
}

impl Drop for Sim {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}
