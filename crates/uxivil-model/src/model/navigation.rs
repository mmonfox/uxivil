use super::*;
use super::commands::sync_anim;

impl Model {
    pub(super) fn toggle_page(&mut self, p: Page, now: Instant, fx: &mut Vec<Effect>) {
        self.grid_edit(false, now, fx);
        let n = self.nav.toggle_page(p, now);
        self.opened(now);
        self.apply(n, now, fx);
    }

    pub(super) fn open_root(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let n = self.nav.open_root(now);
        self.opened(now);
        self.apply(n, now, fx);
    }

    pub(super) fn show(&mut self, p: Page, now: Instant, fx: &mut Vec<Effect>) {
        self.grid_edit(false, now, fx);
        let n = self.nav.show(p, now);
        self.opened(now);
        self.apply(n, now, fx);
    }

    pub(super) fn opened(&mut self, now: Instant) {
        if !self.nav.is_open() {
            return;
        }
        let fresh = self.nav.panel.progress() == 0.0;
        if fresh && !self.island.visible() {
            self.island.show_at_once();
        } else {
            self.island.show(now);
        }
        self.island.clear_peek(now);
        if fresh {
            self.levels.vol_shown.snap(self.audio.volume as f32 / 100.0);
            self.run.last_tick = now;
        }
    }

    pub(super) fn apply(&mut self, n: Vec<NavFx>, now: Instant, fx: &mut Vec<Effect>) {
        for f in n {
            match f {
                NavFx::Entered(p) => {
                    self.paging.list.reset();
                    self.entered(p, now, fx);
                }
                NavFx::Left(Page::Bt) if self.bt.discovering => fx.push(Effect::Run(Action::SetDiscovering(false))),
                NavFx::Left(Page::Wifi) => self.prompt.pw = None,
                NavFx::Left(Page::Cal) => self.cal.add = None,
                NavFx::Left(Page::Clipboard) => self.clip_left(fx),
                NavFx::Left(Page::CalSources) => {
                    self.cal.account = None;
                    self.hover.cal_row = None;
                    self.cal_drop(now, fx);
                }
                NavFx::Left(Page::Tiles) => self.layout_release(now, fx),
                NavFx::Left(Page::Files) => self.files.selected = None,
                NavFx::Closed => {
                    self.hover.stop = None;
                    self.close_edit(now, fx);
                    if !self.island.hovered() {
                        self.gens.hide = self.gens.hide.wrapping_add(1);
                        fx.push(Effect::Timer { after: self.island.hide_delay(), msg: Msg::HideNow(self.gens.hide) });
                    }
                    self.prompt.pw = None;
                    if self.prompt.dialog.is_some() {
                        self.confirm_no(now, fx);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn entered(&mut self, p: Page, now: Instant, fx: &mut Vec<Effect>) {
        match p {
            Page::Wifi if self.net.aps.len() < 2 => fx.push(Effect::Run(Action::Rescan)),
            Page::Bt if self.bt.powered && !self.bt.discovering => fx.push(Effect::Run(Action::SetDiscovering(true))),
            Page::Emoji => {
                fx.push(Effect::Run(Action::LoadEmojiRecents));
                self.paging.list.reset();
                self.emoji.query.clear();
                self.emoji.search.snap(false);
                self.emoji.sel = 0;
                self.refresh_emoji_hits();
                self.island.touch(now);
                fx.push(Effect::Focus(Field::Emoji));
            }
            Page::Tiles => self.layout_snap(),
            Page::CalSources => self.cal_rows_snap(),
            Page::Files => self.files_entered(now, fx),
            Page::Defaults => self.defaults_entered(fx),
            Page::Settings => fx.push(Effect::Run(Action::LoadScreens)),
            Page::Clipboard => self.clip_entered(fx),
            Page::Timer => {
                self.island.touch(now);
                fx.push(Effect::Focus(Field::Timer));
            }
            Page::Apps => {
                self.launcher.query.clear();
                self.launcher.focus = false;
                self.refresh_hits();
                self.launcher.search.snap(false);
                self.launcher.page.snap(0);
                self.launcher.sel = 0;
                self.island.touch(now);
                fx.push(Effect::Focus(Field::Search));
                fx.push(Effect::Run(Action::LoadApps));
                fx.push(Effect::Run(Action::ScanWindows));
                self.files_want_root(fx);
            }
            _ => {}
        }
    }

    pub(super) fn dismiss(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let n = self.nav.close(now);
        self.run.hide_after_close = true;
        self.apply(n, now, fx);
    }

    pub(super) fn cal_flip(&mut self, d: i32, now: Instant) {
        self.cal.page.nudge(|p| p + d, now);
    }

    pub(super) fn run_hidden(&mut self, a: Action, fx: &mut Vec<Effect>) {
        if !self.island.visible() || self.island.pinned {
            fx.push(Effect::Run(a));
        } else {
            fx.push(Effect::Timer { after: self.island.hide_duration(), msg: Msg::RunHidden(a) });
        }
    }

    pub(super) fn peek(&mut self, p: Peek, now: Instant, fx: &mut Vec<Effect>) {
        if self.nav.is_open() {
            return;
        }
        for f in self.island.start_peek(p, now) {
            if let Fx::PeekEnd(g, d) = f {
                fx.push(Effect::Timer { after: d, msg: Msg::PeekEnd(g) });
            }
        }
    }

    pub(super) fn sync_switches(&mut self, now: Instant) {
        sync_anim(&mut self.radios.sw_wifi, self.net.wifi_enabled, self.seen.net, now);
        sync_anim(&mut self.radios.sw_bt, self.bt.powered, self.seen.bt, now);
        sync_anim(&mut self.radios.sw_dnd, self.notif.paused, self.seen.notif, now);
    }

    pub(super) fn idle_close(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.island.show(now);
        self.gens.ipc = self.gens.ipc.wrapping_add(1);
        fx.push(Effect::Timer { after: Duration::from_secs(self.run.timings.idle_close_s), msg: Msg::IpcIdle(self.gens.ipc) });
    }

    pub(super) fn drop_notif(&mut self, id: u32) {
        if let Some(pos) = self.notif.items.iter().position(|n| n.id == id) {
            let it = self.notif.items.remove(pos);
            for (at, _) in self.notices.leaving.values_mut() {
                if *at > pos {
                    *at -= 1;
                }
            }
            self.notices.leaving.enter(id, (pos, it));
        }
        self.notices.removed.push(id);
        if self.notices.reply.as_ref().is_some_and(|(i, _)| *i == id) {
            self.notices.reply = None;
        }
    }

}

impl Model {
    pub(super) fn start(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.run.region_sent = u32::MAX;
        self.sync_presences(now);
        self.presences.prime();
        fx.push(Effect::Run(Action::LoadApps));
        if self.caps.wall {
            fx.push(Effect::Run(Action::LoadWalls));
        }
        fx.push(Effect::Run(Action::LoadCalSources));
    }

    pub(super) fn leave(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.island.leave();
        let _ = now;
        self.arm_hide(fx);
    }

    pub(super) fn arm_hide(&mut self, fx: &mut Vec<Effect>) {
        self.gens.hide = self.gens.hide.wrapping_add(1);
        fx.push(Effect::Timer { after: self.island.hide_delay(), msg: Msg::HideNow(self.gens.hide) });
    }

    pub(super) fn hide_now(&mut self, g: u32, now: Instant, fx: &mut Vec<Effect>) {
        if g != self.gens.hide || self.island.hovered() || self.nav.is_open() {
            return;
        }
        if self.prompt.pw.is_some() || self.prompt.dialog.is_some() {
            fx.push(Effect::Timer { after: self.island.hide_delay(), msg: Msg::HideNow(g) });
            return;
        }
        self.dismiss(now, fx);
    }

    pub(super) fn backdrop(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.prompt.dialog.is_none() {
            let n = self.nav.close(now);
            self.apply(n, now, fx);
        }
    }

    pub(super) fn escape(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.prompt.dialog.is_some() {
            self.confirm_no(now, fx);
        } else if self.prompt.pw.is_some() {
            self.prompt.pw = None;
        } else if self.notices.reply.is_some() {
            self.notices.reply = None;
        } else if self.cal.add.is_some() {
            self.cal.add = None;
        } else if self.cal.account.is_some() {
            self.cal.account = None;
        } else if self.files.selected.is_some() {
            self.files.selected = None;
        } else if self.nav.showing(Page::Files) && !self.files.query.is_empty() {
            self.files.query.clear();
            self.paging.list.reset();
        } else if !self.files_back(now, fx) && !self.defaults_back() {
            let n = self.nav.escape(now);
            self.apply(n, now, fx);
        }
    }

    pub(super) fn back(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.files_back(now, fx) || self.defaults_back() {
            return;
        }
        let n = self.nav.back(now);
        self.apply(n, now, fx);
    }

    pub(super) fn unfocused(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.drag.live {
            return;
        }
        self.prompt.pw = None;
        if self.nav.is_open() {
            let n = self.nav.close(now);
            self.run.hide_after_close = true;
            self.apply(n, now, fx);
        }
    }

    pub(super) fn toggle_dash(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let n = self.nav.toggle(now);
        self.opened(now);
        self.apply(n, now, fx);
    }

    pub(super) fn press_dash(&mut self, board: u8, now: Instant, fx: &mut Vec<Effect>) {
        let n = self.nav.press_dash(board, now);
        self.opened(now);
        self.apply(n, now, fx);
    }

    pub fn strip_h(&self) -> f32 {
        let shift = (1.0 - self.island.reveal.k()) * BAR as f32;
        shift + BAR as f32
    }

    pub fn in_strip(&self, y: f32) -> bool {
        let h = self.strip_h();
        if self.settings.cfg.at_bottom() {
            y >= SURFACE_H as f32 - h
        } else {
            y <= h
        }
    }

    pub(super) fn pointer(&mut self, y: f32, now: Instant, fx: &mut Vec<Effect>) {
        self.hover.stop = None;
        if self.in_strip(y) {
            self.enter(now, fx);
            return;
        }
        self.island.linger(now);
    }

    pub(super) fn enter(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        for f in self.island.motion(true, now) {
            if let Fx::Dwell(t0) = f {
                fx.push(Effect::Timer { after: self.island.dwell_delay(), msg: Msg::DwellDone(t0) });
            }
        }
    }
}
