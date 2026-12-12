use super::*;

use crate::blocks::Block;
use crate::pill_items::PillItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutSection {
    Dashboard,
    Tiles,
    Island,
}

impl LayoutSection {
    pub const ALL: [LayoutSection; 3] = [LayoutSection::Dashboard, LayoutSection::Tiles, LayoutSection::Island];

    pub fn label(self) -> &'static str {
        match self {
            LayoutSection::Dashboard => "Dashboard",
            LayoutSection::Tiles => "Tiles",
            LayoutSection::Island => "Island",
        }
    }

    pub fn board_file(n: u8) -> &'static str {
        PillItem::Dash(n).name()
    }

    pub fn state_name(self) -> &'static str {
        match self {
            LayoutSection::Dashboard => "dashboard",
            LayoutSection::Tiles => "tiles",
            LayoutSection::Island => "island",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutRow {
    Block(Block),
    Tile(Tile),
    Pill(PillItem),
}

impl LayoutRow {
    pub fn all() -> Vec<LayoutRow> {
        Block::NATIVE
            .into_iter()
            .map(LayoutRow::Block)
            .chain(Tile::NATIVE.into_iter().map(LayoutRow::Tile))
            .chain(PillItem::ALL.into_iter().map(LayoutRow::Pill))
            .collect()
    }

    pub fn section(self) -> LayoutSection {
        match self {
            LayoutRow::Block(_) => LayoutSection::Dashboard,
            LayoutRow::Tile(_) => LayoutSection::Tiles,
            LayoutRow::Pill(_) => LayoutSection::Island,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LayoutRow::Block(b) => b.label(),
            LayoutRow::Tile(t) => t.label(),
            LayoutRow::Pill(i) => i.label(),
        }
    }

    pub fn draggable(self) -> bool {
        !matches!(self, LayoutRow::Pill(i) if i.chip())
    }
}

const ROW_SWITCH_MS: u64 = 170;

#[derive(Debug, Clone)]
pub struct LayoutPage {
    sw: Bank<LayoutRow, Anim>,
    rows: Vec<(LayoutSection, Reorder<LayoutRow>)>,
}

impl LayoutPage {
    pub(super) fn new(a: f32) -> Self {
        Self {
            sw: Bank::from_keys(LayoutRow::all(), |_| Anim::new(dur(a, ROW_SWITCH_MS), dur(a, ROW_SWITCH_MS))),
            rows: LayoutSection::ALL.into_iter().map(|s| (s, Reorder::new(a))).collect(),
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.sw.rescale(|x| x.rescale(dur(a, ROW_SWITCH_MS), dur(a, ROW_SWITCH_MS)));
        for (_, r) in &mut self.rows {
            r.rescale(a);
        }
    }

    fn of(&self, s: LayoutSection) -> &Reorder<LayoutRow> {
        self.rows.iter().find(|(x, _)| *x == s).map(|(_, r)| r).expect("every section has its rows")
    }

    fn of_mut(&mut self, s: LayoutSection) -> &mut Reorder<LayoutRow> {
        self.rows.iter_mut().find(|(x, _)| *x == s).map(|(_, r)| r).expect("every section has its rows")
    }

    pub(super) fn switch(&mut self, r: LayoutRow) -> Option<&mut Anim> {
        self.sw.get_mut(r)
    }

    pub(super) fn admit(&mut self, rows: &[LayoutRow], a: f32) {
        for r in rows {
            self.sw.entry(*r, || Anim::new(dur(a, ROW_SWITCH_MS), dur(a, ROW_SWITCH_MS)));
        }
    }
}

impl Model {
    pub fn layout_rows(&self, s: LayoutSection) -> Vec<LayoutRow> {
        match s {
            LayoutSection::Dashboard => self.blocks().all().map(|(b, _)| LayoutRow::Block(b)).collect(),
            LayoutSection::Tiles => self.tiles.all().map(|(t, _)| LayoutRow::Tile(t)).collect(),
            LayoutSection::Island => {
                let (chips, tabs): (Vec<PillItem>, Vec<PillItem>) = self.drag.pills.all().map(|(i, _)| i).partition(|i| i.chip());
                tabs.into_iter().chain(chips).map(LayoutRow::Pill).collect()
            }
        }
    }

    pub fn layout_available(&self, r: LayoutRow) -> bool {
        match r {
            LayoutRow::Block(b) => self.block_available(b),
            LayoutRow::Tile(t) => self.tile_available(t),
            LayoutRow::Pill(i) => self.pill_available(i),
        }
    }

    pub fn layout_is_on(&self, r: LayoutRow) -> bool {
        match r {
            LayoutRow::Block(b) => self.blocks().is_on(b),
            LayoutRow::Tile(t) => self.tiles.is_on(t),
            LayoutRow::Pill(i) => self.drag.pills.is_on(i),
        }
    }

    pub fn layout_index(&self, r: LayoutRow) -> Option<usize> {
        match r {
            LayoutRow::Block(b) => self.blocks().index(b),
            LayoutRow::Tile(t) => self.tiles.index(t),
            LayoutRow::Pill(_) => self.layout_rows(LayoutSection::Island).iter().position(|x| *x == r),
        }
    }

    pub fn layout_switch_k(&self, r: LayoutRow) -> f32 {
        self.layout.sw.get(r).map(|x| x.k()).unwrap_or(0.0)
    }

    pub fn layout_y(&self, r: LayoutRow) -> f32 {
        self.layout.of(r.section()).y(&self.layout_rows(r.section()), &r)
    }

    pub fn layout_dragging(&self, s: LayoutSection) -> Option<LayoutRow> {
        self.layout.of(s).dragging()
    }

    pub fn layout_lift(&self, s: LayoutSection) -> f32 {
        self.layout.of(s).lift_k()
    }

    pub fn save(&self, which: LayoutSection) -> Effect {
        match which {
            LayoutSection::Dashboard => self.save_board(self.board()),
            LayoutSection::Tiles => Effect::Run(Action::SaveLayout(which, which.state_name(), self.tiles.names())),
            LayoutSection::Island => {
                let unmade = self.unmade_board().map(|n| PillItem::Dash(n).name());
                let names = self.drag.pills.names().into_iter().filter(|l| Some(l.trim_start_matches('-')) != unmade).collect();
                Effect::Run(Action::SaveLayout(which, which.state_name(), names))
            }
        }
    }

    pub(super) fn save_board(&self, n: u8) -> Effect {
        Effect::Run(Action::SaveLayout(LayoutSection::Dashboard, LayoutSection::board_file(n), self.drag.boards.get(n).names()))
    }

    pub(super) fn layout_toggle(&mut self, r: LayoutRow, now: Instant, fx: &mut Vec<Effect>) {
        let changed = match r {
            LayoutRow::Block(b) => {
                let on = !self.blocks().is_on(b);
                self.blocks_mut().set_on(b, on)
            }
            LayoutRow::Tile(t) => self.tiles.toggle(t),
            LayoutRow::Pill(i) => {
                let on = !self.drag.pills.is_on(i);
                self.drag.pills.set_on(i, on)
            }
        };
        if !changed {
            return;
        }
        if let LayoutRow::Pill(PillItem::Dash(n)) = r {
            self.board_follows_tab(n, now, fx);
        }
        self.layout_set_switch(r, now);
        fx.push(self.save(r.section()));
    }

    pub fn layout_locked(&self, r: LayoutRow) -> bool {
        matches!(r, LayoutRow::Pill(i) if self.drag.pills.locked(i))
    }

    pub(super) fn layout_set_switch(&mut self, r: LayoutRow, now: Instant) {
        let on = self.layout_is_on(r);
        if let Some(x) = self.layout.switch(r) {
            x.set(on, now);
        }
    }

    pub(super) fn layout_sync_switches(&mut self, now: Instant) {
        for r in self.layout_all_rows() {
            self.layout_set_switch(r, now);
        }
    }

    pub fn layout_all_rows(&self) -> Vec<LayoutRow> {
        LayoutSection::ALL.into_iter().flat_map(|s| self.layout_rows(s)).collect()
    }

    pub(super) fn layout_grab(&mut self, s: LayoutSection, y: f32, now: Instant) {
        let rows = self.layout_rows(s);
        self.layout.of_mut(s).grab(&rows, y, now, LayoutRow::draggable);
    }

    pub(super) fn layout_move(&mut self, s: LayoutSection, y: f32) {
        let rows = self.layout_rows(s);
        let Some((r, to)) = self.layout.of_mut(s).moved(&rows, y) else { return };
        if r.section() != s {
            return;
        }
        match r {
            LayoutRow::Block(b) => {
                self.blocks_mut().move_to(b, to);
            }
            LayoutRow::Tile(t) => {
                self.tiles.move_to(t, to);
            }
            LayoutRow::Pill(i) => {
                let others: Vec<PillItem> = rows.iter().filter_map(|x| match x {
                    LayoutRow::Pill(p) if !p.chip() && *p != i => Some(*p),
                    _ => None,
                }).collect();
                place(&mut self.drag.pills, i, &others, to);
            }
        }
    }

    pub(super) fn layout_drop(&mut self, s: LayoutSection, now: Instant, fx: &mut Vec<Effect>) {
        let Some(r) = self.layout.of_mut(s).drop(now) else { return };
        fx.push(self.save(r.section()));
    }

    pub(super) fn layout_release(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        for s in LayoutSection::ALL {
            self.layout_drop(s, now, fx);
        }
    }

    pub(super) fn layout_step(&mut self, now: Instant, dt: f32) {
        for s in LayoutSection::ALL {
            let rows = self.layout_rows(s);
            self.layout.of_mut(s).step(&rows, now, dt);
        }
        self.layout.sw.step(|_, x| {
            x.step(now);
        });
    }

    pub(super) fn layout_moving(&self) -> bool {
        LayoutSection::ALL.into_iter().any(|s| self.layout.of(s).moving(&self.layout_rows(s))) || self.layout.sw.active(|x| x.active())
    }

    pub(super) fn layout_snap(&mut self) {
        for s in LayoutSection::ALL {
            let rows = self.layout_rows(s);
            self.layout.of_mut(s).snap(&rows);
        }
        for r in self.layout_all_rows() {
            let on = self.layout_is_on(r);
            if let Some(x) = self.layout.sw.get_mut(r) {
                x.snap(on);
            }
        }
    }
}

impl Model {
    pub fn row_group(&self, r: LayoutRow) -> Option<&'static str> {
        self.item_group(match r {
            LayoutRow::Block(b) => Item::Block(b),
            LayoutRow::Tile(t) => Item::Tile(t),
            LayoutRow::Pill(i) => Item::Pill(i),
        })
    }

    pub fn row_label(&self, r: LayoutRow) -> String {
        self.item_label(match r {
            LayoutRow::Block(b) => Item::Block(b),
            LayoutRow::Tile(t) => Item::Tile(t),
            LayoutRow::Pill(i) => Item::Pill(i),
        })
    }

    pub(super) fn layout_admit(&mut self, now: Instant) {
        let rows = self.layout_all_rows();
        let a = self.run.anim_scale;
        self.layout.admit(&rows, a);
        for r in rows {
            self.layout_set_switch(r, now);
        }
    }
}
