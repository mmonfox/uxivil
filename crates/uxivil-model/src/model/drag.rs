use super::*;

use crate::blocks::{Block, Blocks, Boards};
use crate::pill_items::{PillItem, PillItems};

pub const PALETTE_IN_MS: u64 = 200;
pub const PALETTE_OUT_MS: u64 = 150;
pub const LIFT_MS: u64 = 140;
pub const OUTLINE_MS: u64 = 200;
pub const HOLD_MS: u64 = 500;
pub const HOLD_SLOP: f32 = 6.0;

fn still(from: (f32, f32), to: (f32, f32)) -> bool {
    (to.0 - from.0).abs().max((to.1 - from.1).abs()) <= HOLD_SLOP
}
pub const HOVER_CUE: f32 = 0.55;
pub(super) const SLOT_TAU: f32 = 0.05;
const MORPH_TAU: f32 = 0.06;
pub const MORPH_INSET: f32 = 20.0;
pub const MORPH_SIZE_FROM: f32 = 0.25;

pub use crate::geom::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    Tile(Tile),
    Block(Block),
    Pill(PillItem),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    Grid,
    Stack,
    Island,
    Palette,
}

impl Item {
    pub fn all() -> Vec<Item> {
        Tile::NATIVE
            .into_iter()
            .map(Item::Tile)
            .chain(Block::NATIVE.into_iter().map(Item::Block))
            .chain(PillItem::ALL.into_iter().map(Item::Pill))
            .collect()
    }

    pub fn home(self) -> Zone {
        match self {
            Item::Tile(_) => Zone::Grid,
            Item::Block(_) => Zone::Stack,
            Item::Pill(_) => Zone::Island,
        }
    }

    pub fn section(self) -> LayoutSection {
        match self {
            Item::Tile(_) => LayoutSection::Tiles,
            Item::Block(_) => LayoutSection::Dashboard,
            Item::Pill(_) => LayoutSection::Island,
        }
    }

    pub fn tile(self) -> Option<Tile> {
        match self {
            Item::Tile(t) => Some(t),
            _ => None,
        }
    }

    pub fn block(self) -> Option<Block> {
        match self {
            Item::Block(b) => Some(b),
            _ => None,
        }
    }

    pub fn pill(self) -> Option<PillItem> {
        match self {
            Item::Pill(i) => Some(i),
            _ => None,
        }
    }
}

pub fn place<T: crate::ordered::Named>(order: &mut crate::ordered::Ordered<T>, id: T, others: &[T], slot: usize) -> bool {
    match others.get(slot) {
        Some(anchor) => order.move_before(id, *anchor),
        None => order.move_to_end(id),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub item: Item,
    pub from: Zone,
    pub over: Zone,
    pub grab_k: (f32, f32),
    pub grab_at: (f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub at: (f32, f32),
    pub token: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opener {
    Still,
    Dragged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Spot {
    Item(Item),
    Chip(u8, PillItem),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Geom {
    pub card: Rect,
    pub palette: Rect,
    pub grid: (f32, f32),
    pub cells: Vec<tiles::Cell>,
    pub tiles: Vec<(Tile, Rect)>,
    pub blocks: Vec<(Block, Rect)>,
    pub pill: Vec<(PillItem, Rect)>,
    pub chips: Vec<(u8, PillItem, Rect)>,
    pub board: u8,
    pub pal: Vec<(Item, Rect)>,
    pub pal_cell: (f32, f32),
    pub forms: Vec<(Item, (f32, f32))>,
}

impl Geom {
    pub fn rect(&self, item: Item) -> Rect {
        let found = match item {
            Item::Tile(t) => self.tiles.iter().find(|(x, _)| *x == t).map(|(_, r)| *r),
            Item::Block(b) => self.blocks.iter().find(|(x, _)| *x == b).map(|(_, r)| *r),
            Item::Pill(i) => self.pill_rect(i),
        };
        found.unwrap_or_default()
    }

    fn pill_rect(&self, i: PillItem) -> Option<Rect> {
        let worn = |n: u8| self.chips.iter().find(|(x, c, _)| *x == n && *c == i).map(|(_, _, r)| *r);
        self.pill.iter().find(|(x, _)| *x == i).map(|(_, r)| *r).or_else(|| worn(self.board)).or_else(|| self.chips.iter().find(|(_, c, _)| *c == i).map(|(_, _, r)| *r))
    }

    pub fn peers(&self, item: Item) -> Vec<(Item, Rect)> {
        match item {
            Item::Pill(i) if i.chip() => Vec::new(),
            _ => self.zone(item.home()),
        }
    }

    fn spot(&self, s: Spot) -> Option<Rect> {
        match s {
            Spot::Item(item) => self.slot(item),
            Spot::Chip(n, i) => self.chips.iter().find(|(x, c, _)| *x == n && *c == i).map(|(_, _, r)| *r),
        }
    }

    fn spot_peers(&self, s: Spot) -> Vec<Spot> {
        match s {
            Spot::Item(item) => self.peers(item).into_iter().map(|(x, _)| Spot::Item(x)).collect(),
            Spot::Chip(n, _) => self.chips.iter().filter(|(x, _, _)| *x == n).map(|(x, c, _)| Spot::Chip(*x, *c)).collect(),
        }
    }

    pub fn slot(&self, item: Item) -> Option<Rect> {
        match item {
            Item::Tile(t) => self.tiles.iter().find(|(x, _)| *x == t).map(|(_, r)| Rect { x: r.x - self.grid.0, y: r.y - self.grid.1, ..*r }),
            Item::Block(b) => self.blocks.iter().find(|(x, _)| *x == b).map(|(_, r)| *r),
            Item::Pill(i) => self.pill_rect(i),
        }
    }

    fn place_among(&self, s: Spot, kept: impl Fn(Spot) -> bool) -> Option<usize> {
        self.spot_peers(s).into_iter().filter(|x| kept(*x)).position(|x| x == s)
    }

    fn rest_h(&self, b: Block) -> f32 {
        self.form(Item::Block(b)).1
    }

    pub fn pal_rect(&self, item: Item) -> Rect {
        self.pal.iter().find(|(x, _)| *x == item).map(|(_, r)| *r).unwrap_or_default()
    }

    pub fn form(&self, item: Item) -> (f32, f32) {
        self.forms.iter().find(|(x, _)| *x == item).map(|(_, s)| *s).unwrap_or(self.pal_cell)
    }

    pub fn zone(&self, z: Zone) -> Vec<(Item, Rect)> {
        match z {
            Zone::Grid => self.tiles.iter().map(|(t, r)| (Item::Tile(*t), *r)).collect(),
            Zone::Stack => self.blocks.iter().map(|(b, r)| (Item::Block(*b), *r)).collect(),
            Zone::Island => self.pill.iter().map(|(i, r)| (Item::Pill(*i), *r)).collect(),
            Zone::Palette => self.pal.clone(),
        }
    }

    pub fn pill_band(&self) -> Rect {
        let Some((_, first)) = self.pill.first() else { return Rect::default() };
        let last = self.pill.last().map(|(_, r)| *r).unwrap_or(*first);
        Rect { x: first.x, y: first.y, w: last.x + last.w - first.x, h: first.h }
    }

    fn grab_at(&self, x: f32, y: f32) -> Option<(Item, Rect, Zone)> {
        for (item, r) in self.zone(Zone::Palette) {
            if r.has(x, y) {
                return Some((item, r, Zone::Palette));
            }
        }
        if self.pill_band().has(x, y) {
            if let Some((item, r)) = self.zone(Zone::Island).into_iter().find(|(_, r)| r.has(x, y)) {
                return Some((item, r, Zone::Island));
            }
        }
        if !self.card.has(x, y) {
            return None;
        }
        if let Some(slot) = tiles::hit(&self.cells, x - self.grid.0, y - self.grid.1) {
            if let Some((item, r)) = self.zone(Zone::Grid).get(slot).copied() {
                return Some((item, r, Zone::Grid));
            }
        }
        self.zone(Zone::Stack).into_iter().find(|(_, r)| r.has(x, y)).map(|(item, r)| (item, r, Zone::Stack))
    }
}

#[derive(Debug, Clone)]
struct Glide {
    from: Rect,
    to: Rect,
    k: Chase,
}

impl Glide {
    fn new(tau: f32) -> Self {
        Self { from: Rect::default(), to: Rect::default(), k: Chase::new(1.0, tau) }
    }

    fn set_tau(&mut self, tau: f32) {
        self.k.set_tau(tau);
    }

    fn at(&self) -> Rect {
        self.from.mix(self.to, self.k.get())
    }

    fn snap(&mut self, to: Rect) {
        self.from = to;
        self.to = to;
        self.k.snap(1.0);
    }

    fn head(&mut self, to: Rect) {
        if to == self.to {
            return;
        }
        self.from = self.at();
        self.to = to;
        self.k.snap(0.0);
    }

    fn carry(&mut self, to: Rect) {
        self.from = self.from.shifted(self.to, to);
        self.to = to;
    }

    fn step(&mut self, dt: f32) {
        self.k.step(1.0, dt);
    }

    fn moving(&self) -> bool {
        self.k.moving(1.0)
    }
}

#[derive(Debug, Clone)]
pub struct Drag {
    pub live: bool,
    pub boards: Boards,
    pub pills: PillItems,
    pub palette: Anim,
    pub lift: Anim,
    outline: Anim,
    outlined: Option<Item>,
    pub held: Option<Held>,
    pub settling: Option<Item>,
    pub at: (f32, f32),
    cols: Option<usize>,
    hover: Bank<Item, Anim>,
    morph: Chase,
    ghost: (Chase, Chase),
    form: (Chase, Chase),
    pos: Bank<Spot, Glide>,
    heights: Bank<Block, Chase>,
    slots: Vec<(Item, Rect)>,
    slot_gap: f32,
    geom: Geom,
    hold: Option<Hold>,
    holds: u64,
    opener: Option<Opener>,
    closing: bool,
    measured: bool,
}

impl Drag {
    pub(super) fn new(a: f32, boards: &[(u8, Vec<String>)], pills: &[String]) -> Self {
        let pills = PillItems::from_names(pills);
        let lines = |n: u8| boards.iter().find(|(x, _)| *x == n).map(|(_, l)| l.as_slice()).unwrap_or(&[]);
        let fresh = boards.iter().all(|(_, l)| l.is_empty());
        let mut held: Option<Boards> = None;
        for n in pills.all().filter(|(_, on)| *on).filter_map(|(i, _)| i.dash()) {
            let saved = lines(n);
            let blocks = match (saved.is_empty(), fresh && held.is_none()) {
                (false, _) => Blocks::from_names(saved),
                (true, true) => Blocks::default(),
                (true, false) => Blocks::none_on(),
            };
            match &mut held {
                Some(b) => b.add(n, blocks),
                None => held = Some(Boards::new(n, blocks)),
            }
        }
        let held = held.unwrap_or_default();
        let mut drag = Self {
            live: false,
            boards: held,
            pills,
            palette: Anim::new(dur(a, PALETTE_IN_MS), dur(a, PALETTE_OUT_MS)),
            lift: Anim::new(dur(a, LIFT_MS), dur(a, LIFT_MS)),
            outline: Anim::new(1, dur(a, OUTLINE_MS)),
            outlined: None,
            held: None,
            settling: None,
            at: (0.0, 0.0),
            cols: None,
            hover: Bank::from_keys(Item::all(), |_| Anim::new(dur(a, LIFT_MS), dur(a, LIFT_MS))),
            morph: Chase::new(0.0, tau(a, MORPH_TAU)),
            ghost: (Chase::new(0.0, tau(a, SLOT_TAU)), Chase::new(0.0, tau(a, SLOT_TAU))),
            form: (Chase::new(0.0, tau(a, SLOT_TAU)), Chase::new(0.0, tau(a, SLOT_TAU))),
            pos: Bank::from_keys(Item::all().into_iter().map(Spot::Item), |_| Glide::new(tau(a, SLOT_TAU))),
            heights: Bank::from_keys(Item::all().into_iter().filter_map(Item::block), |_| Chase::new(0.0, tau(a, SLOT_TAU))),
            slots: Vec::new(),
            slot_gap: 0.0,
            geom: Geom::default(),
            hold: None,
            holds: 0,
            opener: None,
            closing: false,
            measured: false,
        };
        let tabs: Vec<Item> = drag.pills.all().map(|(i, _)| Item::Pill(i)).collect();
        drag.admit(&tabs, a);
        drag
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.palette.rescale(dur(a, PALETTE_IN_MS), dur(a, PALETTE_OUT_MS));
        self.lift.rescale(dur(a, LIFT_MS), dur(a, LIFT_MS));
        self.outline.rescale(1, dur(a, OUTLINE_MS));
        self.hover.rescale(|x| x.rescale(dur(a, LIFT_MS), dur(a, LIFT_MS)));
        self.morph.set_tau(tau(a, MORPH_TAU));
        self.ghost.0.set_tau(tau(a, SLOT_TAU));
        self.ghost.1.set_tau(tau(a, SLOT_TAU));
        self.form.0.set_tau(tau(a, SLOT_TAU));
        self.form.1.set_tau(tau(a, SLOT_TAU));
        self.pos.rescale(|g| g.set_tau(tau(a, SLOT_TAU)));
        self.heights.rescale(|c| c.set_tau(tau(a, SLOT_TAU)));
    }

    pub(super) fn admit(&mut self, items: &[Item], a: f32) {
        for item in items.iter().copied() {
            self.hover.entry(item, || Anim::new(dur(a, LIFT_MS), dur(a, LIFT_MS)));
            self.pos.entry(Spot::Item(item), || Glide::new(tau(a, SLOT_TAU)));
            if let Some(b) = item.block() {
                self.heights.entry(b, || Chase::new(0.0, tau(a, SLOT_TAU)));
            }
        }
    }

    pub(super) fn columns(&self) -> Option<usize> {
        self.cols
    }

    fn at_of(&self, item: Item) -> Rect {
        self.at_spot(Spot::Item(item))
    }

    fn at_spot(&self, s: Spot) -> Rect {
        self.pos.get(s).map(Glide::at).unwrap_or_default()
    }

    fn item(&self) -> Option<Item> {
        self.held.map(|h| h.item)
    }

}

pub fn block_key(n: u8, b: Block) -> Key {
    Key::Block(n, b)
}

pub fn pal_key(item: Item) -> Key {
    match item {
        Item::Tile(t) => Key::PalTile(t),
        Item::Block(b) => Key::PalBlock(b),
        Item::Pill(i) => Key::PalPill(i),
    }
}

pub fn pill_key(i: PillItem) -> Key {
    match i {
        PillItem::Apps => Key::PillApps,
        PillItem::Workspaces => Key::Dots,
        PillItem::Clock => Key::PillClock,
        PillItem::Cal => Key::PillCal,
        PillItem::Dash(n) => Key::PillBoard(n),
        PillItem::Layout => Key::LayoutBadge,
        PillItem::Music => Key::Music,
        PillItem::Volume => Key::PillVolume,
        PillItem::Bluetooth => Key::Bluetooth,
        PillItem::Vpn => Key::Vpn,
        PillItem::Wifi => Key::WifiStatus,
        PillItem::Battery => Key::Battery,
        PillItem::Bell => Key::Bell,
        PillItem::Tray => Key::PillTray,
    }
}

impl Model {
    pub fn block_supported(&self, b: Block) -> bool {
        match b {
            Block::Volume => self.audio.available,
            Block::Tiles | Block::Media => true,
            Block::System => self.caps.load,
            Block::Mic => self.audio.available && self.audio.mic.is_some(),
            Block::Brightness => self.backlight.available,
            Block::Script(name) => self.script_of(name).is_some(),
        }
    }

    pub fn block_available(&self, b: Block) -> bool {
        self.block_supported(b) && match b {
            Block::Media => self.player().is_some(),
            _ => true,
        }
    }

    pub fn mirrored_on(&self, n: u8, i: PillItem) -> bool {
        let board = self.drag.boards.get(n);
        match (i.widget(), i.quick_action()) {
            (Some(b), _) => board.is_on(b),
            (_, Some(t)) => board.is_on(Block::Tiles) && self.tiles.is_on(t),
            _ => false,
        }
    }

    pub fn pill_supported(&self, i: PillItem) -> bool {
        match i {
            PillItem::Apps | PillItem::Clock | PillItem::Cal | PillItem::Volume | PillItem::Music | PillItem::Workspaces | PillItem::Dash(_) => true,
            PillItem::Layout => self.kb.layouts.get(self.kb.index).is_some() || !self.kb.active.is_empty(),
            PillItem::Bluetooth => self.bt.usable(),
            PillItem::Vpn => self.net.available && !self.net.vpns.is_empty(),
            PillItem::Wifi => self.net.available,
            PillItem::Battery => self.bat.percent.is_some(),
            PillItem::Bell => self.notif.available,
            PillItem::Tray => self.tray.feed.available,
        }
    }

    pub fn pill_available(&self, i: PillItem) -> bool {
        self.pill_supported(i) && match i {
            PillItem::Workspaces => self.ws.workspaces.len() > 1,
            PillItem::Music => self.player().is_some_and(|x| x.playing),
            PillItem::Vpn => self.net.vpns.iter().any(|v| v.active),
            PillItem::Tray => !self.tray_items().is_empty(),
            _ => true,
        }
    }

    pub fn item_supported(&self, item: Item) -> bool {
        match item {
            Item::Tile(t) => self.tile_available(t),
            Item::Block(b) => self.block_supported(b),
            Item::Pill(i) => self.pill_supported(i),
        }
    }

    pub fn item_available(&self, item: Item) -> bool {
        match item {
            Item::Tile(t) => self.tile_available(t),
            Item::Block(b) => self.block_available(b),
            Item::Pill(i) => self.pill_available(i),
        }
    }

    pub fn board(&self) -> u8 {
        let n = self.nav.board();
        if self.drag.boards.has(n) {
            n
        } else {
            self.drag.boards.first()
        }
    }

    pub fn blocks(&self) -> &Blocks {
        self.drag.boards.get(self.board())
    }

    pub(super) fn blocks_mut(&mut self) -> &mut Blocks {
        let n = self.board();
        self.drag.boards.get_mut(n)
    }

    pub fn shown_blocks(&self) -> Vec<Block> {
        self.shown_blocks_on(self.board())
    }

    pub fn shown_blocks_on(&self, n: u8) -> Vec<Block> {
        self.drag.boards.get(n).all().map(|(b, _)| b).filter(|b| self.presences.k(block_key(n, *b)) > 0.0).collect()
    }

    pub fn hidden_blocks(&self) -> Vec<Block> {
        self.blocks().all().map(|(b, _)| b).filter(|b| self.presences.shown(Key::PalBlock(*b))).collect()
    }

    pub fn shown_pill_items(&self) -> Vec<PillItem> {
        self.drag.pills.all().map(|(i, _)| i).filter(|i| !i.chip() && self.presences.k(pill_key(*i)) > 0.0).collect()
    }

    pub(super) fn chip_seat(&self, n: u8, i: PillItem) -> (usize, usize) {
        let board = self.drag.boards.get(n);
        let at = |x: Option<usize>| x.unwrap_or(usize::MAX);
        match (i.widget(), i.quick_action()) {
            (Some(b), _) => (at(board.index(b)), 0),
            (_, Some(t)) => (at(board.index(Block::Tiles)), at(self.tiles.index(t))),
            _ => (usize::MAX, usize::MAX),
        }
    }

    pub fn chips_on(&self, n: u8) -> Vec<PillItem> {
        let mut chips: Vec<PillItem> = PillItem::chips().filter(|i| self.presences.k(Key::Chip(n, *i)) > 0.0).collect();
        chips.sort_by_key(|i| self.chip_seat(n, *i));
        chips
    }

    pub fn hidden_pill_items(&self) -> Vec<PillItem> {
        self.drag.pills.all().map(|(i, _)| i).filter(|i| self.presences.shown(Key::PalPill(*i))).collect()
    }

    pub fn hidden_tiles(&self) -> Vec<Tile> {
        self.tiles.all().map(|(t, _)| t).filter(|t| self.presences.shown(Key::PalTile(*t))).collect()
    }

    pub fn palette_sections(&self) -> Vec<(&'static str, Vec<Item>)> {
        let ungrouped = |item: &Item| self.item_group(*item).is_none();
        let mut out = vec![
            ("Island", self.hidden_pill_items().into_iter().map(Item::Pill).filter(ungrouped).collect::<Vec<_>>()),
            ("Widgets", self.hidden_blocks().into_iter().map(Item::Block).filter(ungrouped).collect()),
            ("Quick actions", self.hidden_tiles().into_iter().map(Item::Tile).filter(ungrouped).collect()),
        ];
        for g in self.script_groups() {
            let mine: Vec<Item> = self
                .hidden_blocks()
                .into_iter()
                .map(Item::Block)
                .chain(self.hidden_tiles().into_iter().map(Item::Tile))
                .filter(|i| self.item_group(*i) == Some(g))
                .collect();
            out.push((g, mine));
        }
        out
    }

    pub fn every_item(&self) -> Vec<Item> {
        let mut out = Item::all();
        let tabs: Vec<Item> = self.drag.pills.all().map(|(i, _)| Item::Pill(i)).filter(|i| !out.contains(i)).collect();
        out.extend(tabs);
        out.extend(self.script_tiles().into_iter().map(Item::Tile));
        out.extend(self.script_blocks().into_iter().map(Item::Block));
        out
    }

    pub fn palette_items(&self) -> Vec<Item> {
        self.palette_sections().into_iter().flat_map(|(_, items)| items).collect()
    }

    pub fn shown_items(&self, z: Zone) -> Vec<Item> {
        match z {
            Zone::Grid => self.shown_tiles().into_iter().map(Item::Tile).collect(),
            Zone::Stack => self.shown_blocks().into_iter().map(Item::Block).collect(),
            Zone::Island => self.shown_pill_items().into_iter().map(Item::Pill).collect(),
            Zone::Palette => Vec::new(),
        }
    }

    pub fn peers(&self, item: Item) -> Vec<Item> {
        match item {
            Item::Pill(i) if i.chip() => Vec::new(),
            _ => self.shown_items(item.home()),
        }
    }

    pub fn is_on(&self, item: Item) -> bool {
        match item {
            Item::Tile(t) => self.tiles.is_on(t),
            Item::Block(b) => self.blocks().is_on(b),
            Item::Pill(i) => self.drag.pills.is_on(i),
        }
    }

    fn set_on(&mut self, item: Item, on: bool) {
        match item {
            Item::Tile(t) => {
                self.tiles.set_on(t, on);
            }
            Item::Block(b) => {
                self.blocks_mut().set_on(b, on);
            }
            Item::Pill(i) => {
                self.drag.pills.set_on(i, on);
            }
        }
    }

}

impl Model {
    pub fn morph(&self) -> f32 {
        self.drag.morph.get()
    }

    pub fn morph_at(&self, item: Item, x: f32, y: f32) -> f32 {
        if !self.drag.palette.target() {
            return 0.0;
        }
        let g = &self.drag.geom;
        if item.home() == Zone::Island {
            let band = g.pill_band();
            return ramp(y, band.y + band.h - MORPH_INSET, g.card.y + MORPH_INSET);
        }
        ramp(x, g.card.x + g.card.w - MORPH_INSET, g.palette.x + MORPH_INSET)
    }

    fn morph_target(&self) -> f32 {
        if let Some(h) = self.drag.held {
            return self.morph_at(h.item, self.drag.at.0, self.drag.at.1);
        }
        match self.drag.settling {
            Some(item) if !self.is_on(item) => 1.0,
            _ => 0.0,
        }
    }

    fn form_target(&self) -> Option<(f32, f32)> {
        self.drag.held.map(|h| h.item).or(self.drag.settling).map(|item| self.drag.geom.form(item))
    }

    pub fn size_at(&self, f: f32) -> (f32, f32) {
        let (fw, fh) = (self.drag.form.0.get(), self.drag.form.1.get());
        let (iw, ih) = self.drag.geom.pal_cell;
        let k = ramp(f, MORPH_SIZE_FROM, 1.0);
        (lerp(fw, iw, k), lerp(fh, ih, k))
    }

    pub fn held_size(&self) -> (f32, f32) {
        match self.form_target() {
            Some(_) => self.size_at(self.morph()),
            None => (0.0, 0.0),
        }
    }

    fn held_at(&self) -> (f32, f32) {
        let Some(h) = self.drag.held else { return self.drag.at };
        let (w, s) = self.size_at(self.morph());
        let x = (self.drag.at.0 - h.grab_k.0 * w).clamp(0.0, (SURFACE_W as f32 - w).max(0.0));
        let y = (self.drag.at.1 - h.grab_k.1 * s).clamp(0.0, (SURFACE_H as f32 - s).max(0.0));
        (x, y)
    }

    pub fn rect_of(&self, item: Item) -> Rect {
        if self.is_on(item) {
            return self.drag.geom.rect(item);
        }
        self.drag.geom.pal_rect(item)
    }

    pub fn set_geom(&mut self, g: Geom) {
        let measured = std::mem::replace(&mut self.drag.measured, self.drag.live);
        if self.drag.geom == g {
            return;
        }
        let before = std::mem::replace(&mut self.drag.geom, g);
        if self.drag.live && measured {
            self.follow_geom(&before);
        } else {
            self.snap_slots();
        }
    }

    pub fn geom(&self) -> &Geom {
        &self.drag.geom
    }

    pub fn grid_cells(&self) -> &[tiles::Cell] {
        &self.drag.geom.cells
    }

    pub fn palette_k(&self) -> f32 {
        self.drag.palette.k()
    }

    pub fn palette_showing(&self) -> bool {
        self.drag.palette.target() || self.drag.palette.active()
    }

    pub fn held(&self) -> Option<Item> {
        self.drag.item()
    }

    pub fn settling(&self) -> Option<Item> {
        self.drag.settling
    }

    pub fn busy(&self, item: Item) -> bool {
        self.drag.item() == Some(item) || self.drag.settling == Some(item)
    }

    pub fn outline_k(&self, item: Item) -> f32 {
        if self.busy(item) {
            return 1.0;
        }
        if self.drag.outlined == Some(item) {
            self.drag.outline.k()
        } else {
            0.0
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.held.is_some() || self.drag.settling.is_some()
    }

    pub fn lift(&self, item: Item) -> f32 {
        if self.busy(item) {
            self.drag.lift.k()
        } else {
            0.0
        }
    }

    pub fn cue(&self, item: Item) -> f32 {
        let hovered = self.drag.hover.get(item).map(|a| a.k()).unwrap_or(0.0);
        self.lift(item).max(hovered * HOVER_CUE)
    }

    pub(super) fn hover_item(&mut self, item: Item, over: bool, now: Instant) {
        let on = over && self.drag.live && self.drag.held.is_none() && self.drag.settling.is_none();
        for (x, a) in self.drag.hover.iter_mut() {
            if *x == item {
                a.set(on, now);
            } else if on {
                a.set(false, now);
            }
        }
    }

    pub(super) fn hover_settled(&self) -> bool {
        !self.drag.hover.active(|a| a.active())
    }

    fn natural(&self, item: Item) -> (f32, f32) {
        let r = self.rect_of(item);
        (r.x, r.y)
    }

    fn chased(&self, item: Item) -> (f32, f32) {
        let r = self.drag.geom.rect(item);
        let c = self.drag.at_of(item);
        match item {
            Item::Tile(_) => (self.drag.geom.grid.0 + c.x, self.drag.geom.grid.1 + c.y),
            Item::Block(_) => (r.x, c.y),
            Item::Pill(_) => (c.x, r.y),
        }
    }

    pub fn offset(&self, item: Item) -> (f32, f32) {
        if self.busy(item) {
            return (0.0, 0.0);
        }
        self.travel(item)
    }

    pub fn chip_offset(&self, n: u8, i: PillItem) -> f32 {
        let spot = Spot::Chip(n, i);
        match self.drag.geom.spot(spot) {
            Some(r) if self.drag.live && !self.busy(Item::Pill(i)) => self.drag.at_spot(spot).x - r.x - self.offset(Item::Pill(PillItem::Dash(n))).0,
            _ => 0.0,
        }
    }

    fn travel(&self, item: Item) -> (f32, f32) {
        if !self.drag.live {
            return (0.0, 0.0);
        }
        let (nx, ny) = self.natural(item);
        if self.drag.item() == Some(item) {
            let (mx, my) = self.held_at();
            return (mx - nx, my - ny);
        }
        if self.drag.settling == Some(item) {
            return (self.drag.ghost.0.get() - nx, self.drag.ghost.1.get() - ny);
        }
        let (cx, cy) = self.chased(item);
        (cx - nx, cy - ny)
    }

    pub fn tile_drawn(&self, t: Tile, cell: Rect) -> Rect {
        let item = Item::Tile(t);
        match self.drag.geom.slot(item) {
            Some(rest) if self.drag.live && !self.busy(item) => cell.shifted(rest, Rect { h: rest.h, ..self.drag.at_of(item) }),
            _ => cell,
        }
    }

    pub fn block_h(&self, b: Block, rest: f32) -> f32 {
        match self.drag.heights.get(b) {
            Some(h) if self.drag.live && self.drag.measured => h.get(),
            _ => rest,
        }
    }

    fn block_rests(&self) -> Vec<(Block, f32)> {
        self.drag.geom.blocks.iter().map(|(b, _)| (*b, self.drag.geom.rest_h(*b))).collect()
    }

    pub fn ghost(&self) -> Option<(Item, f32, f32)> {
        if self.drag.held.is_some() {
            let (x, y) = self.held_at();
            return Some((self.drag.item()?, x, y));
        }
        let item = self.drag.settling?;
        Some((item, self.drag.ghost.0.get(), self.drag.ghost.1.get()))
    }

    fn slots_now(&self) -> Vec<(Spot, Rect)> {
        let g = &self.drag.geom;
        let items = self.drag.pos.keys().filter(|s| matches!(s, Spot::Item(_))).filter_map(|s| Some((s, g.spot(s)?)));
        items.chain(g.chips.iter().map(|(n, i, r)| (Spot::Chip(*n, *i), *r))).collect()
    }

    fn glide(&mut self, s: Spot) -> &mut Glide {
        let a = self.run.anim_scale;
        self.drag.pos.entry(s, || Glide::new(tau(a, SLOT_TAU)))
    }

    pub(super) fn snap_slots(&mut self) {
        for (spot, to) in self.slots_now() {
            self.glide(spot).snap(to);
        }
        for (b, rest) in self.block_rests() {
            if let Some(h) = self.drag.heights.get_mut(b) {
                h.snap(rest);
            }
        }
    }

    fn follow_geom(&mut self, before: &Geom) {
        for (spot, to) in self.slots_now() {
            let arrived = before.spot(spot).is_none();
            let both = |x: Spot| before.spot(x).is_some() && self.drag.geom.spot(x).is_some();
            let reflows = !matches!(spot, Spot::Item(Item::Tile(_)));
            let kept_place = reflows && before.place_among(spot, both) == self.drag.geom.place_among(spot, both);
            let g = self.glide(spot);
            if arrived {
                g.snap(to);
            } else if kept_place {
                g.carry(to);
            } else {
                g.head(to);
            }
        }
        for (b, rest) in self.block_rests() {
            let arrived = !before.blocks.iter().any(|(x, _)| *x == b);
            if let Some(h) = self.drag.heights.get_mut(b).filter(|_| arrived) {
                h.snap(rest);
            }
        }
    }

    pub(super) fn drag_step(&mut self, dt: f32, now: Instant) {
        self.drag.hover.step(|_, a| {
            a.step(now);
        });
        if self.drag.held.is_some() || self.drag.settling.is_some() || !self.drag.live {
            for (_, a) in self.drag.hover.iter_mut() {
                a.set(false, now);
            }
        }
        self.drag.pos.step(|_, g| g.step(dt));
        for (spot, to) in self.slots_now() {
            let carried = match spot {
                Spot::Item(item) => item,
                Spot::Chip(_, i) => Item::Pill(i),
            };
            if self.busy(carried) {
                self.glide(spot).snap(to);
            }
        }
        for (b, rest) in self.block_rests() {
            if let Some(h) = self.drag.heights.get_mut(b) {
                h.step(rest, dt);
            }
        }
        if self.drag.held.is_some() && !self.zone_moving() {
            self.sample_slots();
        }
        let morph = self.morph_target();
        self.drag.morph.step(morph, dt);
        if let Some((fw, fh)) = self.form_target() {
            self.drag.form.0.step(fw, dt);
            self.drag.form.1.step(fh, dt);
        }
        self.settle_step(dt, now);
        self.drag.outline.step(now);
    }

    fn settle_step(&mut self, dt: f32, now: Instant) {
        let Some(item) = self.drag.settling else { return };
        let (tx, ty) = self.natural(item);
        self.drag.ghost.0.step(tx, dt);
        self.drag.ghost.1.step(ty, dt);
        let (fw, fh) = self.form_target().unwrap_or((0.0, 0.0));
        if !self.drag.ghost.0.moving(tx) && !self.drag.ghost.1.moving(ty) && !self.drag.morph.moving(self.morph_target()) && !self.drag.form.0.moving(fw) && !self.drag.form.1.moving(fh) {
            self.drag.settling = None;
            if self.drag.held.is_none() {
                self.drag.cols = None;
            }
            self.drag.outline.set(false, now);
        }
    }

    fn zone_moving(&self) -> bool {
        let Some(h) = self.drag.held else { return false };
        self.peers(h.item).into_iter().any(|i| i != h.item && self.slot_moving(i))
    }

    fn slot_moving(&self, item: Item) -> bool {
        self.drag.pos.get(Spot::Item(item)).is_some_and(Glide::moving)
    }

    pub(super) fn drag_moving(&self) -> bool {
        if self.drag.settling.is_some() || self.drag.outline.active() || self.drag.morph.moving(self.morph_target()) || self.form_target().is_some_and(|(fw, fh)| self.drag.form.0.moving(fw) || self.drag.form.1.moving(fh)) {
            return true;
        }
        self.drag.live && (self.drag.pos.active(Glide::moving) || self.block_rests().into_iter().any(|(b, rest)| self.drag.heights.get(b).is_some_and(|h| h.moving(rest))))
    }
}

impl Model {
    pub(super) fn grid_edit(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        if self.drag.live == on {
            return;
        }
        self.drag.live = on;
        self.drag.measured = false;
        self.drag.held = None;
        self.drag.settling = None;
        self.drag.cols = None;
        self.drag.outlined = None;
        self.drag.outline.snap(false);
        self.drag.hold = None;
        self.drag.slots = Vec::new();
        if !on {
            self.drag.opener = None;
        }
        self.drag.palette.set(on && self.drag.opener.is_none(), now);
        self.island.touch(now);
        if on {
            self.offer_board();
            self.snap_slots();
        } else {
            self.withdraw_board();
            fx.push(self.save(LayoutSection::Tiles));
            fx.push(self.save(LayoutSection::Dashboard));
            fx.push(self.save(LayoutSection::Island));
        }
    }

    pub fn unmade_board(&self) -> Option<u8> {
        self.drag.pills.all().filter_map(|(i, _)| i.dash()).find(|n| !self.drag.boards.has(*n))
    }

    fn offer_board(&mut self) {
        if self.unmade_board().is_some() {
            return;
        }
        let Some(n) = self.drag.boards.next_free() else { return };
        let tab = PillItem::Dash(n);
        self.drag.pills.admit(&[tab]);
        self.drag.pills.set_on(tab, false);
        self.drag.admit(&[Item::Pill(tab)], self.run.anim_scale);
    }

    fn withdraw_board(&mut self) {
        while let Some(n) = self.unmade_board() {
            self.drag.pills.remove(PillItem::Dash(n));
        }
    }

    pub(super) fn board_follows_tab(&mut self, n: u8, now: Instant, fx: &mut Vec<Effect>) {
        match self.drag.pills.is_on(PillItem::Dash(n)) {
            true => self.make_board(n, now, fx),
            false => self.unmake_board(n, now, fx),
        }
    }

    fn make_board(&mut self, n: u8, now: Instant, fx: &mut Vec<Effect>) {
        if self.drag.boards.has(n) {
            return;
        }
        let mut blocks = Blocks::none_on();
        blocks.admit(&self.script_blocks());
        self.drag.boards.add(n, blocks);
        fx.push(self.save_board(n));
        self.offer_board();
        self.press_dash(n, now, fx);
    }

    fn unmake_board(&mut self, n: u8, now: Instant, fx: &mut Vec<Effect>) {
        if !self.drag.boards.has(n) || self.drag.boards.ids().len() == 1 {
            return;
        }
        self.withdraw_board();
        self.drag.boards.remove(n);
        let showing = self.nav.showing_board(n);
        let first = self.drag.boards.first();
        self.nav.forget_board(n, first);
        fx.push(Effect::Run(Action::ResetLayout(vec![LayoutSection::board_file(n).to_string()])));
        if showing {
            self.press_dash(first, now, fx);
        }
    }

    pub(super) fn close_edit(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if !self.drag.live {
            return;
        }
        self.grid_edit(false, now, fx);
        self.drag.palette.snap(true);
        self.drag.closing = true;
    }

    pub(super) fn settle_palette(&mut self) {
        if self.drag.closing && !self.nav.is_open() && !self.nav.active() {
            self.drag.palette.snap(false);
            self.drag.closing = false;
        }
    }

    pub(super) fn edit_grab(&mut self, x: f32, y: f32, now: Instant) {
        if !self.drag.live {
            return;
        }
        if self.drag.opener == Some(Opener::Still) {
            self.drag.opener = Some(Opener::Dragged);
            if self.drag.held.is_some() {
                return;
            }
        }
        self.grab(x, y, now);
    }

    fn grab(&mut self, x: f32, y: f32, now: Instant) {
        self.drag.at = (x, y);
        let Some((item, r, from)) = self.drag.geom.grab_at(x, y) else { return };
        self.drag.cols = Some(self.tile_columns_a_drop_lands_on());
        let grab_k = if from == Zone::Palette { (0.5, 0.5) } else { ((x - r.x) / r.w.max(1.0), (y - r.y) / r.h.max(1.0)) };
        self.drag.morph.snap(if from == Zone::Palette { 1.0 } else { 0.0 });
        let (fw, fh) = self.drag.geom.form(item);
        self.drag.form.0.snap(fw);
        self.drag.form.1.snap(fh);
        self.drag.held = Some(Held { item, from, over: from, grab_k, grab_at: (x, y) });
        self.drag.outlined = Some(item);
        self.drag.outline.snap(true);
        self.sample_slots();
        self.drag.lift.set(true, now);
        self.island.touch(now);
    }

    fn sample_slots(&mut self) {
        let Some(h) = self.drag.held else { return };
        let zone = self.drag.geom.peers(h.item);
        let sideways = matches!(h.item, Item::Pill(_));
        let start = |r: &Rect| if sideways { r.x } else { r.y };
        let end = |r: &Rect| if sideways { r.x + r.w } else { r.y + r.h };
        let here = zone.iter().position(|(i, _)| *i == h.item);
        let (span, gap) = here
            .map(|k| match (zone.get(k + 1), k.checked_sub(1).and_then(|p| zone.get(p))) {
                (Some((_, next)), _) => (start(next) - start(&zone[k].1), start(next) - end(&zone[k].1)),
                (None, Some((_, prev))) => (start(&zone[k].1) - start(prev), start(&zone[k].1) - end(prev)),
                _ => (0.0, 0.0),
            })
            .unwrap_or((0.0, 0.0));
        self.drag.slot_gap = gap;
        self.drag.slots = zone
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != here)
            .map(|(i, (item, r))| {
                let back = if here.is_some_and(|k| i > k) { span } else { 0.0 };
                (*item, Rect { x: r.x - if sideways { back } else { 0.0 }, y: r.y - if sideways { 0.0 } else { back }, ..*r })
            })
            .collect();
    }

    fn over(&self, h: Held, x: f32, y: f32) -> Zone {
        if !self.drag.palette.target() {
            return h.item.home();
        }
        if self.drag.geom.palette.has(x, y) || self.morph_at(h.item, x, y) >= 0.5 {
            return Zone::Palette;
        }
        if let Item::Tile(_) = h.item {
            let cells = &self.drag.geom.cells;
            let (gx, gy) = (x - self.drag.geom.grid.0, y - self.drag.geom.grid.1);
            if !cells.is_empty() && !tiles::inside(cells, gx, gy) {
                return Zone::Palette;
            }
        }
        h.item.home()
    }

    pub(super) fn edit_move(&mut self, x: f32, y: f32, now: Instant) {
        self.drag.at = (x, y);
        self.island.touch(now);
        let Some(mut h) = self.drag.held else { return };
        h.over = self.over(h, x, y);
        self.drag.held = Some(h);
        if h.over == Zone::Palette {
            self.set_on(h.item, false);
        } else {
            if !self.is_on(h.item) {
                self.set_on(h.item, true);
            }
            self.reorder(h);
        }
        self.drag.cols = Some(self.tile_columns_a_drop_lands_on());
    }

    fn slot_wanted(&self, h: Held) -> usize {
        if let Item::Tile(_) = h.item {
            let (gx, gy) = (self.drag.at.0 - self.drag.geom.grid.0, self.drag.at.1 - self.drag.geom.grid.1);
            return tiles::slot_at(&self.drag.geom.cells, gx, gy).unwrap_or(0);
        }
        let (mx, my) = self.held_at();
        let (w, s) = self.size_at(self.morph());
        let sideways = matches!(h.item, Item::Pill(_));
        let (centre, size) = if sideways { (mx + w / 2.0, w) } else { (my + s / 2.0, s) };
        let start = |r: &Rect| if sideways { r.x } else { r.y };
        let end = |r: &Rect| if sideways { r.x + r.w } else { r.y + r.h };
        let slots = &self.drag.slots;
        let landing = |i: usize| match slots.get(i) {
            Some((_, r)) => start(r),
            None => slots.last().map(|(_, r)| end(r) + self.drag.slot_gap).unwrap_or(0.0),
        } + size / 2.0;
        (0..=slots.len()).min_by(|a, b| (landing(*a) - centre).abs().total_cmp(&(landing(*b) - centre).abs())).unwrap_or(0)
    }

    fn reorder(&mut self, h: Held) {
        let others: Vec<Item> = self.peers(h.item).into_iter().filter(|i| *i != h.item).collect();
        if others.is_empty() {
            return;
        }
        let slot = self.slot_wanted(h).min(others.len());
        match h.item {
            Item::Tile(t) => {
                let ids: Vec<Tile> = others.iter().filter_map(|i| i.tile()).collect();
                place(&mut self.tiles, t, &ids, slot);
            }
            Item::Block(b) => {
                let ids: Vec<Block> = others.iter().filter_map(|i| i.block()).collect();
                place(self.blocks_mut(), b, &ids, slot);
            }
            Item::Pill(i) => {
                let ids: Vec<PillItem> = others.iter().filter_map(|x| x.pill()).collect();
                place(&mut self.drag.pills, i, &ids, slot);
            }
        }
    }

    pub(super) fn edit_drop(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if let Some(h) = self.drag.held {
            let landing = self.held_at();
            self.drag.held = None;
            self.drag.lift.set(false, now);
            if h.over == Zone::Palette {
                self.set_on(h.item, false);
            }
            self.settle_from(h, landing);
            if let Item::Tile(t) = h.item {
                self.layout_set_switch(LayoutRow::Tile(t), now);
            }
            if let Item::Pill(PillItem::Dash(n)) = h.item {
                match still(h.grab_at, self.drag.at) && self.drag.boards.has(n) && !self.nav.showing_board(n) {
                    true => self.press_dash(n, now, fx),
                    false => self.board_follows_tab(n, now, fx),
                }
            }
            fx.push(self.save(h.item.section()));
            return;
        }
        let (x, y) = self.drag.at;
        let g = &self.drag.geom;
        if !g.card.has(x, y) && !g.palette.has(x, y) && !g.pill_band().has(x, y) {
            self.grid_edit(false, now, fx);
        }
    }

    fn settle_from(&mut self, h: Held, landing: (f32, f32)) {
        let (x, y) = landing;
        self.drag.ghost.0.snap(x);
        self.drag.ghost.1.snap(y);
        self.drag.settling = Some(h.item);
    }

    pub fn settle_to(&self) -> Option<(f32, f32)> {
        let item = self.drag.settling?;
        Some(self.natural(item))
    }
}

impl Model {
    pub(super) fn press_hold(&mut self, x: f32, y: f32, fx: &mut Vec<Effect>) {
        self.drag.hold = None;
        if self.drag.live || !self.nav.is_open() || !self.nav.at_root() || !self.drag.geom.card.has(x, y) {
            return;
        }
        self.drag.holds = self.drag.holds.wrapping_add(1);
        let token = self.drag.holds;
        self.drag.hold = Some(Hold { at: (x, y), token });
        fx.push(Effect::Timer { after: Duration::from_millis(HOLD_MS), msg: Msg::PressHeld(token) });
    }

    pub(super) fn press_moved(&mut self, x: f32, y: f32) {
        let Some(h) = self.drag.hold else { return };
        if !still(h.at, (x, y)) {
            self.drag.hold = None;
        }
    }

    pub(super) fn press_ended(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.drag.hold = None;
        let Some(opener) = self.drag.opener.take() else { return };
        if opener == Opener::Still {
            self.edit_drop(now, fx);
        }
        self.drag.palette.set(self.drag.live, now);
    }

    pub(super) fn press_held(&mut self, token: u64, now: Instant, fx: &mut Vec<Effect>) {
        let Some(h) = self.drag.hold.take() else { return };
        if h.token != token || self.drag.live {
            return;
        }
        self.drag.opener = Some(Opener::Still);
        self.grid_edit(true, now, fx);
        self.grab(h.at.0, h.at.1, now);
    }
}
