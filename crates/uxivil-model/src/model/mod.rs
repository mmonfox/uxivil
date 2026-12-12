mod auth;
mod board;
mod calendar;
mod chrome;
mod clip;
mod commands;
mod confirm;
mod dash_keys;
mod defaults;
mod drag;
mod picker;
mod features;
mod files;
mod handle;
mod keys;
mod launcher;
pub mod listing;
mod layout_page;
mod levels;
mod messages;
mod navigation;
mod notifications;
mod tray;
mod paging;
mod player;
mod popups;
mod power;
mod radios;
mod record;
mod reorder;
mod scripts;
mod settings;
mod swipe;
mod sound;
mod tick;
mod timer;
mod tiles_edit;
mod view;
mod wallpaper_pick;
mod wifi;
mod workspaces;

#[cfg(test)]
mod tests;

pub use board::{one_line, Board};
pub use calendar::{events_said, AccountField, AccountForm, CalRow, Calendar, Probe, Provider};
pub use chrome::Hovers;
pub use clip::{Clip, Copied};
pub use confirm::{Confirm, CONFIRM_MS};
pub use drag::{block_key, pal_key, pill_key, HOVER_CUE, MORPH_INSET, MORPH_SIZE_FROM, place, Drag, Geom, Held, Item, Rect, Zone, HOLD_MS, HOLD_SLOP, PALETTE_IN_MS, PALETTE_OUT_MS};
pub use notifications::PILL_ICONS;
pub use dash_keys::Stop;
pub use defaults::{DefaultRow, Defaults, Role};
pub use reorder::Reorder;
pub use scripts::{day_weeks, DayCell};
pub use swipe::Swipe;
pub use popups::{Popup, Popups, POPUP_MAX};
pub use picker::{ColorPick, EmojiPick};
pub use player::{fraction, gap, played, seek_to, time_text, Playback, Seek};
pub use features::{id_hash, tile_key, Features};
pub use files::{crumb_label, Files};
pub use launcher::{cell_key, file_key, quick_of, window_key, AppCell, Cells, Launcher, Quick, FILE_HITS, FILE_QUERY_MIN, WINDOW_HITS, WINDOW_QUERY_MIN};
pub use layout_page::{LayoutPage, LayoutRow, LayoutSection};
pub use levels::{Levels, Meter, Pushes, Seen};
pub use messages::*;
pub use notifications::{should_pop, Notices};
pub use tray::TrayState;
pub use paging::Paging;
pub use auth::AuthPrompt;
pub use power::{Dialog, Prompt, MODAL_IN_MS, MODAL_OUT_MS, TOAST_IN_MS, TOAST_OUT_MS};
pub use radios::Radios;
pub use record::Recording;
pub use settings::{Knob, Settings, ThemeKey, ACCENT_LABELS, ACCENT_SWATCHES, ANIM_LABELS, ANIM_SCALES, POSITION_LABELS, HOUR_NEVER, SAVE_DEBOUNCE_MS, THEME_LABELS, VIEW_LABELS};
pub use tick::Runtime;
pub use timer::{clock_text, parse as timer_spec, Running, Timers, MAX_SECS, PRESETS};
pub use tiles_edit::TileEdit;
pub use view::{Caps, Gens};
pub use wallpaper_pick::WallPick;
pub use workspaces::Spaces;

use features::hover;

use std::time::{Duration, Instant};

use uxivil_core::calendar::{shift_month, Ymd};
use uxivil_core::{apps, audio, battery, bluetooth, caffeine, caldav, calendars, clock, emoji, events, hyprland, keyboard, media, network, notify, profiles, quickadd, session, wallpaper};

use crate::island::{Fx, Island, Peek};
use crate::ipc::Command;
use crate::motion::{dur, lerp, ramp, tau, Anim, Bank, Chase, Scroller, Switch, SCROLL_TAU};
use crate::nav::{Effect as NavFx, Nav, Page, View, PRESENCE_MS, VIEW_MS};
use crate::leaving::Leaving;
use crate::presence::{Key, Presences};
use crate::throttle::{Push, Throttle, THROTTLE};
use crate::blocks::Block;
use crate::tiles::{self, Tile, Tiles};

#[derive(Debug, Clone)]
pub struct Model {
    pub settings: Settings,
    pub emoji: EmojiPick,
    pub clip: Clip,
    pub board: Board,
    pub defaults: Defaults,
    pub timer: Timers,
    pub playback: Playback,
    pub popups: Popups,
    pub drag: Drag,
    pub notices: Notices,
    pub tray: TrayState,
    pub nav: Nav,
    pub island: Island,
    pub radios: Radios,
    pub wall: WallPick,
    pub cal: Calendar,
    pub edit: TileEdit,
    pub layout: LayoutPage,
    pub prompt: Prompt,
    pub launcher: Launcher,
    pub files: Files,
    pub levels: Levels,
    pub presences: Presences,
    pub(super) spaces: Spaces,
    pub hover: Hovers,
    pub paging: Paging,
    pub tiles: Tiles,
    pub clock: clock::Clock,
    pub audio: audio::Audio,
    pub net: network::Network,
    pub bt: bluetooth::Bluetooth,
    pub bat: battery::Battery,
    pub kb: keyboard::Keyboard,
    pub notif: notify::Notifications,
    pub air: session::Airplane,
    pub backlight: session::Backlight,
    pub idle: uxivil_core::idle::Idle,
    pub load: uxivil_core::sysmon::Load,
    pub media: media::Media,
    pub ws: hyprland::State,
    pub caffeine: caffeine::Caffeine,
    pub profiles: profiles::Profiles,
    pub scripts: uxivil_core::scripts::Scripts,
    pub caps: Caps,
    pub rec: Recording,
    pub color: ColorPick,
    run: Runtime,
    push: Pushes,
    gens: Gens,
    seen: Seen,
}

impl Model {
    pub fn new(f: Features, now: Instant) -> Self {
        let a = f.config.anim_scale;
        let timings = f.timings();
        let mut m = Self {
            settings: Settings::new(f.config.clone(), a),
            nav: Nav::new(a),
            island: Island::new(f.pinned, a, timings, now),
            radios: Radios::new(a),
            edit: TileEdit::new(a),
            layout: LayoutPage::new(a),
            prompt: Prompt::new(a),
            launcher: Launcher::new(a, f.recent_apps),
            files: Files::new(a),
            levels: Levels::new(a),
            presences: Presences::new(a),
            spaces: Spaces::default(),
            paging: Paging::new(a),
            notices: Notices { muted: f.muted.clone(), ..Notices::default() },
            tray: TrayState::default(),
            emoji: EmojiPick::new(a, f.emoji_recents),
            clip: Clip::default(),
            board: Board::default(),
            defaults: Defaults::default(),
            timer: Timers::new(a),
            playback: Playback::new(a, now),
            popups: Popups::default(),
            drag: Drag::new(a, &f.boards, &f.pill),
            hover: Hovers::default(),
            tiles: Tiles::from_names(&f.tiles),
            wall: WallPick::default(),
            cal: Calendar::new(a),
            clock: Default::default(),
            audio: Default::default(),
            net: Default::default(),
            bt: Default::default(),
            bat: Default::default(),
            kb: Default::default(),
            notif: Default::default(),
            air: Default::default(),
            backlight: Default::default(),
            idle: Default::default(),
            load: Default::default(),
            media: Default::default(),
            ws: Default::default(),
            caffeine: Default::default(),
            profiles: Default::default(),
            scripts: Default::default(),
            rec: Recording::default(),
            caps: Caps { wall: f.wallpapers, emoji: f.emoji, night: f.night, lock: f.lock, shot: f.screenshot, record: f.record, load: f.load, pick: f.pick, copy: f.copy, type_text: f.type_text },
            color: ColorPick { recents: f.colors },
            run: Runtime::new(a, timings, now),
            push: Pushes::default(),
            gens: Gens::default(),
            seen: Seen::default(),
        };
        m.nav.start_on(m.drag.boards.first());
        m.launcher.page.snap(0);
        m.cal.page.snap(0);
        m.layout_snap();
        let states: Vec<(Tile, bool)> = m.edit.on.iter().map(|(t, _)| (*t, m.tile_state(*t))).collect();
        for (t, on) in states {
            if let Some(x) = m.edit.on.get_mut(t) {
                x.snap(on);
            }
        }
        m
    }

    pub fn in_motion(&self) -> Option<&'static str> {
        None
            .or_else(|| self.island.in_motion())
            .or_else(|| (self.timer.armed()).then_some("timer"))
            .or_else(|| (self.timer.slot.active()).then_some("timer slot"))
            .or_else(|| (self.playback.active()).then_some("playback"))
            .or_else(|| (self.media_live()).then_some("media"))
            .or_else(|| (self.nav.active()).then_some("nav"))
            .or_else(|| (self.radios.sw_wifi.active()).then_some("wifi switch"))
            .or_else(|| (self.radios.sw_bt.active()).then_some("bluetooth switch"))
            .or_else(|| (self.radios.sw_dnd.active()).then_some("dnd switch"))
            .or_else(|| (self.layout_moving()).then_some("layout rows"))
            .or_else(|| (self.cal_rows_moving()).then_some("calendar rows"))
            .or_else(|| (self.edit.on.active(|x| x.active())).then_some("editor"))
            .or_else(|| (self.edit.span.iter().any(|(t, c)| c.moving(self.tile_span_target(*t)))).then_some("tile span"))
            .or_else(|| (self.prompt.modal.active()).then_some("modal"))
            .or_else(|| (self.prompt.toast.active()).then_some("toast"))
            .or_else(|| (self.popups_active()).then_some("popups"))
            .or_else(|| (self.launcher.search.active()).then_some("launcher search"))
            .or_else(|| (self.files.view.active()).then_some("files view"))
            .or_else(|| (self.emoji.search.active()).then_some("emoji search"))
            .or_else(|| (self.launcher.page.active()).then_some("launcher page"))
            .or_else(|| (self.cal.page.active()).then_some("calendar page"))
            .or_else(|| (self.notices.swipe.sliding()).then_some("notification swipe"))
            .or_else(|| (self.board.swipe.sliding()).then_some("clipboard swipe"))
            .or_else(|| (self.paging.list.moving()).then_some("list paging"))
            .or_else(|| (self.presences.active()).then_some("presences"))
            .or_else(|| self.run.pal_pending.then_some("palette admission"))
            .or_else(|| (self.launcher.dot.moving(self.apps_shown() as f32)).then_some("launcher dot"))
            .or_else(|| (self.launcher.cells.moving()).then_some("launcher cells"))
            .or_else(|| (self.spaces.on.iter().any(|(_, a)| a.active())).then_some("workspaces"))
            .or_else(|| (self.drag.palette.active()).then_some("palette"))
            .or_else(|| (self.run.pair.moving(self.run.pair_want)).then_some("editor pair height"))
            .or_else(|| (self.drag.lift.active()).then_some("lift"))
            .or_else(|| (!self.hover_settled()).then_some("hover"))
            .or_else(|| (self.drag_moving()).then_some("drag"))
            .or_else(|| (self.levels.peek_vol.moving(self.peek_vol_target())).then_some("volume peek"))
            .or_else(|| (self.levels.peek_bright.moving(self.backlight.percent as f32 / 100.0)).then_some("brightness peek"))
            .or_else(|| (self.nav.is_open() && self.levels.vol_shown.moving(self.audio.volume as f32 / 100.0)).then_some("volume bar"))
            .or_else(|| (self.nav.is_open() && self.meters_moving()).then_some("system meters"))
            .or_else(|| (self.settings.blend.active()).then_some("theme blend"))
    }

    pub fn animating(&self) -> bool {
        self.in_motion().is_some()
    }

    fn notches(&mut self, dy: f32) -> i32 {
        if self.run.wheel_accum != 0.0 && self.run.wheel_accum.signum() != dy.signum() {
            self.run.wheel_accum = 0.0;
        }
        self.run.wheel_accum += dy;
        let n = (self.run.wheel_accum / WHEEL_PX).trunc();
        self.run.wheel_accum -= n * WHEEL_PX;
        n as i32
    }

    fn refresh_hits(&mut self) {
        let held = self.launcher_row();
        self.apps_extras();
        if self.launcher_quiet() {
            self.launcher.hits = Vec::new();
            self.launcher_keep(held);
            return;
        }
        let found = {
            let index: std::collections::HashMap<&str, usize> = self.launcher.apps.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
            apps::search(&self.launcher.apps, &self.launcher.recent, &self.launcher.query, APPS_MAX).iter().filter_map(|a| index.get(a.id.as_str()).copied()).collect::<Vec<usize>>()
        };
        self.launcher.hits = found;
        if !self.launcher.hits.is_empty() {
            self.launcher.hits_seen = self.launcher.hits.clone();
        }
        self.launcher_keep(held);
    }

    pub fn invariants(&self) -> Result<(), String> {
        if self.nav.page().is_some() && !self.nav.is_open() {
            return Err("page without panel".into());
        }
        if self.run.region_sent != u32::MAX && self.run.region_sent != self.region_h() {
            return Err("region out of sync".into());
        }
        if self.run.keyboard_sent != self.keyboard() {
            return Err("keyboard mode out of sync".into());
        }
        if self.keyboard() == KeyMode::Exclusive && !(self.nav.showing(Page::Apps) || self.nav.showing(Page::Emoji) || self.prompt.pw.is_some()) {
            return Err("keyboard grabbed without launcher, picker or password".into());
        }
        if self.launcher.sel >= self.launcher_rows().max(1) {
            return Err("selection outside hits".into());
        }
        Ok(())
    }

    pub fn update(&mut self, msg: Msg, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        self.handle(msg, now, &mut fx);
        self.settle_hide(now);
        self.sync_presences(now);
        self.sync_state_anims(now);
        let running = self.animating();
        if running && !self.run.was_animating {
            self.run.last_tick = now;
        }
        self.run.was_animating = running;
        self.sync(now, &mut fx);
        fx
    }
}
