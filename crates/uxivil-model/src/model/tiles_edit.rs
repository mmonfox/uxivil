use super::*;

use super::drag::SLOT_TAU;
const ON_MS: u64 = 170;

#[derive(Debug, Clone)]
pub struct TileEdit {
    pub(super) on: Bank<Tile, Anim>,
    pub(super) span: Bank<Tile, Chase>,
}

impl TileEdit {
    pub(super) fn new(a: f32) -> Self {
        Self {
            on: Bank::from_keys(Tile::NATIVE, |_| Anim::new(dur(a, ON_MS), dur(a, ON_MS))),
            span: Bank::from_keys(Tile::NATIVE, |_| Chase::new(0.0, tau(a, SLOT_TAU))),
        }
    }

    pub(super) fn admit(&mut self, tiles: &[Tile], a: f32) {
        for t in tiles {
            self.on.entry(*t, || Anim::new(dur(a, ON_MS), dur(a, ON_MS)));
            self.span.entry(*t, || Chase::new(0.0, tau(a, SLOT_TAU)));
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.on.rescale(|x| x.rescale(dur(a, ON_MS), dur(a, ON_MS)));
        self.span.rescale(|c| c.set_tau(tau(a, SLOT_TAU)));
    }
}

impl Model {
    pub fn tile_available(&self, t: Tile) -> bool {
        match t {
            Tile::Power | Tile::Settings => true,
            Tile::Wifi => self.net.available,
            Tile::Wall => self.caps.wall,
            Tile::Bt => self.bt.usable(),
            Tile::Air => self.air.available,
            Tile::Dnd => self.notif.available,
            Tile::Kb => self.kb.layouts.get(self.kb.index).is_some(),
            Tile::Night => self.caps.night,
            Tile::Shot => self.caps.shot,
            Tile::Record => self.caps.record,
            Tile::Pick => self.caps.pick,
            Tile::Vpn => self.net.available && !self.net.vpns.is_empty(),
            Tile::Emoji => self.caps.emoji,
            Tile::Files => true,
            Tile::Caffeine => self.caffeine.available,
            Tile::Clipboard => self.board.available,
            Tile::Timer => true,
            Tile::Profile => self.profiles.available,
            Tile::Script(name) => self.script_of(name).is_some(),
        }
    }

    pub fn tile_state(&self, t: Tile) -> bool {
        match t {
            Tile::Wifi => self.net.wifi_enabled,
            Tile::Bt => self.bt.powered,
            Tile::Air => self.air.on,
            Tile::Dnd => self.notif.paused,
            Tile::Night => self.radios.night,
            Tile::Vpn => self.net.vpns.iter().any(|v| v.active),
            Tile::Caffeine => self.caffeine.on,
            Tile::Record => self.rec.on,
            Tile::Timer => self.timer.armed(),
            Tile::Profile => self.profiles.active == profiles::FAST,
            Tile::Script(name) => self.script_of(name).is_some_and(|s| s.state),
            _ => false,
        }
    }

    pub fn tile_on_k(&self, t: Tile) -> f32 {
        self.edit.on.get(t).map(|x| x.k()).unwrap_or(0.0)
    }

    pub fn shown_tiles(&self) -> Vec<Tile> {
        self.tiles.all().map(|(t, _)| t).filter(|t| self.presences.k(tile_key(*t)) > 0.0).collect()
    }

    pub fn tile_columns(&self) -> usize {
        self.drag.columns().unwrap_or_else(|| tiles::columns(self.shown_tiles().len(), self.settings.cfg.tile_columns))
    }

    pub(super) fn tile_columns_a_drop_lands_on(&self) -> usize {
        let resting = self.tiles_resting_on_the_grid().into_iter().filter(|(_, rests)| *rests).count();
        tiles::columns(resting, self.settings.cfg.tile_columns)
    }

    pub(super) fn tile_span_target(&self, t: Tile) -> f32 {
        let shown = self.shown_tiles();
        let cols = self.tile_columns();
        let span = tiles::tile_spans(&shown, cols).into_iter().find(|(x, _)| *x == t).map(|(_, s)| s).unwrap_or(1);
        (span - 1).min(1) as f32
    }

    pub fn tile_span_k(&self, t: Tile) -> f32 {
        self.edit.span.get(t).map(|c| c.get()).unwrap_or(0.0)
    }
}
