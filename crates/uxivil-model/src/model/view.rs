use super::*;

#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub wall: bool,
    pub emoji: bool,
    pub night: bool,
    pub lock: bool,
    pub shot: bool,
    pub record: bool,
    pub load: bool,
    pub pick: bool,
    pub copy: bool,
    pub type_text: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Gens {
    pub(super) toast: u32,
    pub(super) ipc: u32,
    pub(super) hide: u32,
    pub(super) popup: u32,
}

impl Model {
    pub(super) fn sync_state_anims(&mut self, now: Instant) {
        let doors: Vec<View> = self.drag.pills.all().filter_map(|(i, _)| i.opens()).collect();
        for v in doors {
            let on = self.pill_state(v);
            self.island.set_tab(v, on, now);
        }
        let states: Vec<(Tile, bool)> = self.edit.on.iter().map(|(t, _)| (*t, self.tile_state(*t))).collect();
        for (t, on) in states {
            if let Some(x) = self.edit.on.get_mut(t) {
                x.set(on, now);
            }
        }
        self.sync_ws_dots(now);
    }

    pub fn pill_state(&self, v: View) -> bool {
        self.nav.is_open() && self.nav.view.target() == v
    }

    pub fn page_direction(&self) -> f32 {
        let Some(from) = self.nav.view.prev() else { return self.nav.direction() };
        let tabs = self.drag.pills.shown();
        let seat = |v: View| tabs.iter().position(|i| i.opens() == Some(v));
        match (seat(from), seat(self.nav.view.get())) {
            (Some(was), Some(now)) if was != now => (now as f32 - was as f32).signum(),
            _ => self.nav.direction(),
        }
    }

    pub fn pill_k(&self, v: View) -> f32 {
        self.island.tab_k(v)
    }

    pub fn popups_showing(&self) -> bool {
        !self.popups.live.is_empty()
    }

    pub fn region_h(&self) -> u32 {
        if self.nav.is_open() || self.nav.active() {
            return SURFACE_H;
        }
        let bar = if self.island.visible() { BAR } else { BAR + HINT };
        if !self.popups_showing() {
            return bar;
        }
        (BAR + CARD_GAP + self.run.popup_band.ceil() as u32).min(SURFACE_H).max(bar)
    }

    pub fn keyboard(&self) -> KeyMode {
        if self.run.typing {
            return KeyMode::None;
        }
        if self.nav.is_open() || self.prompt.pw.is_some() || self.notices.reply.is_some() {
            KeyMode::Exclusive
        } else {
            KeyMode::None
        }
    }

    pub fn edge_margin(&self) -> i32 {
        -(((1.0 - self.island.reveal.k()) * BAR as f32).round() as i32)
    }

    pub fn set_list_view(&mut self, view: f32) {
        self.paging.list.set_view(view);
    }

    pub fn set_popup_band(&mut self, h: f32) {
        self.run.popup_band = h.max(0.0);
    }

    pub fn pair_travels_to(&mut self, h: f32) {
        let want = h.max(0.0);
        if self.run.pair.get() <= 0.0 || !self.drag.live {
            self.run.pair.snap(want);
        }
        self.run.pair_want = want;
    }

    pub fn pair_reached(&self) -> f32 {
        self.run.pair.get()
    }

}
