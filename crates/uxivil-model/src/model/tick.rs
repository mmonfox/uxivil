use super::*;

const PAIR_TAU: f32 = 0.05;

#[derive(Debug, Clone)]
pub struct Runtime {
    pub(super) popup_band: f32,
    pub(super) pair: Chase,
    pub(super) pair_want: f32,
    pub(super) pal_admit_at: Option<Instant>,
    pub(super) pal_pending: bool,
    pub(super) anim_scale: f32,
    pub(super) hide_after_close: bool,
    pub(super) focus_want: Option<Field>,
    pub(super) was_animating: bool,
    pub(super) last_tick: Instant,
    pub(super) region_sent: u32,
    pub(super) region_at: Instant,
    pub(super) keyboard_sent: KeyMode,
    pub(super) mods: Mods,
    pub(super) typing: bool,
    pub(super) month_asked: Option<(i32, u32)>,
    pub(super) wheel_accum: f32,
    pub(super) timings: Timings,
    pub(super) profile_watching: bool,
    pub(super) load_watching: bool,
}

impl Runtime {
    pub(super) fn new(anim_scale: f32, timings: Timings, now: Instant) -> Self {
        Self {
            popup_band: 0.0,
            pair: Chase::new(0.0, tau(anim_scale, PAIR_TAU)),
            pair_want: 0.0,
            pal_admit_at: None,
            pal_pending: false,
            anim_scale,
            hide_after_close: false,
            focus_want: None,
            was_animating: false,
            last_tick: now,
            region_sent: u32::MAX,
            region_at: now,
            keyboard_sent: KeyMode::None,
            mods: Mods::default(),
            typing: false,
            month_asked: None,
            wheel_accum: 0.0,
            timings,
            profile_watching: false,
            load_watching: false,
        }
    }
}

impl Model {
    pub(super) fn tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let dt = now.saturating_duration_since(self.run.last_tick).as_secs_f32().min(0.1);
        self.run.last_tick = now;
        let hid = self.island.step(now);
        self.nav.step(now);
        for a in [&mut self.radios.sw_wifi, &mut self.radios.sw_bt, &mut self.radios.sw_dnd, &mut self.prompt.modal, &mut self.prompt.toast, &mut self.launcher.search, &mut self.emoji.search] {
            a.step(now);
        }
        self.popups_step(now, dt);
        self.apps_page_step(now);
        self.files.view.step(now);
        self.cal.page.step(now);
        self.layout_step(now, dt);
        self.cal_rows_step(now, dt);
        self.edit.on.step(|_, x| {
            x.step(now);
        });
        let span_targets: Vec<(Tile, f32)> = self.edit.span.iter().map(|(t, _)| (*t, self.tile_span_target(*t))).collect();
        for (t, target) in span_targets {
            if let Some(c) = self.edit.span.get_mut(t) {
                c.step(target, dt);
            }
        }
        self.settings.blend.step(now);
        self.run.pair.step(self.run.pair_want, dt);
        self.paging.list.step(dt);
        self.notices.swipe.step(dt);
        self.board.swipe.step(dt);
        self.presences.step(now);
        self.timer_step(now, fx);
        self.media_step(now);
        self.spaces.leaving.sweep(|id| self.presences.k(Key::Ws(*id as u32)) > 0.0);
        self.launcher.dot.step(self.apps_shown() as f32, dt);
        self.launcher.cells.step(dt);
        for (_, a) in &mut self.spaces.on {
            a.step(now);
        }
        self.drag.palette.step(now);
        self.drag.lift.step(now);
        self.drag_step(dt, now);
        self.levels.peek_vol.step(self.peek_vol_target(), dt);
        self.levels.peek_bright.step(self.backlight.percent as f32 / 100.0, dt);
        self.levels.vol_shown.step(self.audio.volume as f32 / 100.0, dt);
        self.meters_step(dt);
        if hid {
            self.dismiss(now, fx);
        }
        if let Some(f) = self.run.focus_want {
            if self.field_ready(f) {
                self.run.focus_want = None;
                fx.push(Effect::Focus(f));
            }
        }
    }

    pub(super) fn settle_hide(&mut self, now: Instant) {
        self.settle_palette();
        if self.run.hide_after_close && !self.nav.is_open() && !self.nav.active() {
            self.run.hide_after_close = false;
            self.island.hide_until_leave(now);
        }
    }

    pub(super) fn field_ready(&self, f: Field) -> bool {
        match f {
            Field::Search => self.presences.k(Key::Search) > 0.0,
            Field::Emoji => self.presences.k(Key::EmojiSearch) > 0.0,
            Field::Password => self.prompt.pw.is_some(),
            Field::Auth => self.prompt.auth().is_some_and(|p| p.can_answer()) && self.prompt.modal.k() > 0.0,
            Field::CalAdd => self.presences.k(Key::CalAdd) > 0.0,
            Field::CalAccount => self.presences.k(Key::CalAccount) > 0.0,
            Field::Files => self.presences.k(Key::FilesSearch) > 0.0,
            Field::Reply => self.notices.reply.as_ref().is_some_and(|(id, _)| self.presences.k(Key::NotifReply(*id)) > 0.0),
            Field::Timer => self.nav.showing(Page::Timer),
        }
    }
}
