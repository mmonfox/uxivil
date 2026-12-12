use crate::geom::Rect;
use crate::tiles::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Block {
    Volume,
    Mic,
    Brightness,
    Media,
    Tiles,
    System,
    Script(&'static str),
}

impl Block {
    pub const NATIVE: [Block; 6] = [Block::Volume, Block::Mic, Block::Brightness, Block::Media, Block::Tiles, Block::System];

    pub fn name(self) -> &'static str {
        match self {
            Block::Volume => "volume",
            Block::Mic => "mic",
            Block::Brightness => "brightness",
            Block::Media => "media",
            Block::Tiles => "tiles",
            Block::System => "system",
            Block::Script(name) => name,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Block::Volume => "Volume",
            Block::Mic => "Microphone",
            Block::Brightness => "Brightness",
            Block::Media => "Media",
            Block::Tiles => "Tiles",
            Block::System => "System",
            Block::Script(name) => crate::scripts::id_of(name).unwrap_or(name),
        }
    }

    pub fn parse(s: &str) -> Option<Block> {
        if crate::scripts::id_of(s).is_some() {
            return Some(Block::Script(crate::scripts::intern(s)));
        }
        Block::NATIVE.into_iter().find(|b| b.name() == s)
    }

    pub fn script(self) -> Option<&'static str> {
        match self {
            Block::Script(name) => Some(name),
            _ => None,
        }
    }
}

impl crate::ordered::Named for Block {
    const ALL: &'static [Block] = &Block::NATIVE;

    fn name(self) -> &'static str {
        Block::name(self)
    }

    fn parse(s: &str) -> Option<Block> {
        Block::parse(s)
    }

    fn default_on(self, _saved: bool) -> bool {
        self.script().is_none()
    }
}

pub type Blocks = crate::ordered::Ordered<Block>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boards {
    list: Vec<(u8, Blocks)>,
}

impl Default for Boards {
    fn default() -> Self {
        Self::new(0, Blocks::default())
    }
}

impl Boards {
    pub fn new(n: u8, first: Blocks) -> Self {
        Self { list: vec![(n, first)] }
    }

    pub fn get(&self, n: u8) -> &Blocks {
        let at = self.list.iter().position(|(x, _)| *x == n).unwrap_or(0);
        &self.list[at].1
    }

    pub fn get_mut(&mut self, n: u8) -> &mut Blocks {
        let at = self.list.iter().position(|(x, _)| *x == n).unwrap_or(0);
        &mut self.list[at].1
    }

    pub fn has(&self, n: u8) -> bool {
        self.list.iter().any(|(x, _)| *x == n)
    }

    pub fn ids(&self) -> Vec<u8> {
        self.list.iter().map(|(n, _)| *n).collect()
    }

    pub fn add(&mut self, n: u8, blocks: Blocks) {
        if !self.has(n) {
            let at = self.list.partition_point(|(x, _)| *x < n);
            self.list.insert(at, (n, blocks));
        }
    }

    pub fn remove(&mut self, n: u8) {
        if self.list.len() > 1 {
            self.list.retain(|(x, _)| *x != n);
        }
    }

    pub fn first(&self) -> u8 {
        self.list[0].0
    }

    pub fn next_free(&self) -> Option<u8> {
        (0..=u8::MAX).find(|n| !self.has(*n))
    }

    pub fn admit(&mut self, members: &[Block]) {
        for (_, blocks) in &mut self.list {
            blocks.admit(members);
        }
    }
}

pub type Slot = Rect;

pub fn stack(cells: &[(f32, f32)]) -> Vec<Slot> {
    let mut y = 0.0;
    let mut out = Vec::with_capacity(cells.len());
    for (gap, h) in cells {
        y += gap;
        out.push(Slot { y, h: *h, ..Default::default() });
        y += h;
    }
    out
}

pub fn span(cells: &[(f32, f32)]) -> f32 {
    stack(cells).last().map(|s| s.y + s.h).unwrap_or(0.0)
}

fn evenly(heights: &[f32], gap: f32) -> Vec<(f32, f32)> {
    heights.iter().enumerate().map(|(i, h)| (if i == 0 { 0.0 } else { gap }, *h)).collect()
}

pub fn slots(heights: &[f32], gap: f32) -> Vec<Slot> {
    stack(&evenly(heights, gap))
}

pub fn stack_h(heights: &[f32], gap: f32) -> f32 {
    span(&evenly(heights, gap))
}

pub fn slot_at(slots: &[Slot], y: f32) -> Option<usize> {
    crate::geom::nearest(slots, 0.0, y)
}

pub fn slot_y(slots: &[Slot], index: usize) -> f32 {
    slots.get(index).map(|s| s.y).unwrap_or(0.0)
}

pub fn rows(n: usize, top: f32, w: f32, h: f32, gap: f32) -> Vec<Cell> {
    (0..n).map(|i| Cell { x: 0.0, y: top + i as f32 * (h + gap), w, h }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_default_dashboard_shows_every_block_in_the_declared_order() {
        let b = Blocks::default();
        assert_eq!(b.shown(), Block::NATIVE.to_vec());
        assert!(b.hidden().is_empty());
    }

    #[test]
    fn names_round_trip_with_order_and_hidden_marks() {
        let mut b = Blocks::default();
        assert!(b.set_on(Block::Mic, false));
        assert!(b.move_to(Block::Tiles, 0));
        let names = b.names();
        assert_eq!(names[0], "tiles");
        assert!(names.contains(&"-mic".to_string()));
        assert_eq!(Blocks::from_names(&names), b);
    }

    #[test]
    fn a_saved_list_keeps_its_order_and_ignores_junk_while_new_blocks_arrive_on() {
        let b = Blocks::from_names(&s(&["media", "junk", "-tiles"]));
        assert_eq!(b.all().next(), Some((Block::Media, true)));
        assert_eq!(b.all().count(), Block::NATIVE.len());
        assert!(!b.is_on(Block::Tiles));
        assert!(b.is_on(Block::Volume), "a block the file never mentions stays on");
    }

    #[test]
    fn a_missing_file_is_the_default_order_with_everything_on() {
        assert_eq!(Blocks::from_names(&[]), Blocks::default());
        assert_eq!(Blocks::from_names(&s(&[])).shown().len(), Block::NATIVE.len());
    }

    #[test]
    fn hiding_and_showing_reports_whether_anything_changed() {
        let mut b = Blocks::default();
        assert!(b.set_on(Block::Media, false));
        assert!(!b.set_on(Block::Media, false));
        assert!(b.set_on(Block::Media, true));
        assert_eq!(b.shown(), Block::NATIVE.to_vec(), "showing again restores the slot it had");
    }

    #[test]
    fn a_block_moves_to_the_slot_it_is_dropped_on() {
        let mut b = Blocks::default();
        assert!(b.move_to(Block::Tiles, 0));
        assert_eq!(b.index(Block::Tiles), Some(0));
        assert!(b.move_to(Block::Tiles, 99));
        assert_eq!(b.index(Block::Tiles), Some(Block::NATIVE.len() - 1));
        assert!(!b.move_to(Block::Tiles, 99));
        assert!(!b.move_before(Block::Tiles, Block::Tiles));
        assert_eq!(b.all().count(), Block::NATIVE.len(), "a move never adds or drops a block");
    }

    #[test]
    fn slots_stack_with_one_gap_between_neighbours() {
        let h = [32.0, 32.0, 120.0];
        let s = slots(&h, 6.0);
        assert_eq!(s[0], Slot { y: 0.0, h: 32.0, ..Default::default() });
        assert_eq!(s[1], Slot { y: 38.0, h: 32.0, ..Default::default() });
        assert_eq!(s[2], Slot { y: 76.0, h: 120.0, ..Default::default() });
        assert_eq!(stack_h(&h, 6.0), 196.0);
        assert_eq!(slot_y(&s, 2), 76.0);
        assert_eq!(slot_y(&s, 9), 0.0);
        assert_eq!(stack_h(&[], 6.0), 0.0);
        assert_eq!(stack_h(&[32.0], 6.0), 32.0);
    }

    #[test]
    fn a_stacked_cell_carries_its_lead_gap_outside_the_slot_it_rests_in() {
        let cells = [(0.0, 34.0), (6.0, 82.0), (6.0, 34.0)];
        let s = stack(&cells);
        assert_eq!(s[0], Slot { y: 0.0, h: 34.0, ..Default::default() });
        assert_eq!(s[1], Slot { y: 40.0, h: 82.0, ..Default::default() }, "the gap sits above the slot, never inside it");
        assert_eq!(s[2], Slot { y: 128.0, h: 34.0, ..Default::default() });
        for w in s.windows(2) {
            assert_eq!(w[1].y - (w[0].y + w[0].h), 6.0, "neighbours are one gap apart, edge to edge");
        }
        assert_eq!(span(&cells), 162.0);
        assert_eq!(span(&[]), 0.0);
        assert_eq!(stack(&[(0.0, 34.0), (6.0, 0.0), (0.0, 34.0)])[2].y, 40.0, "a block with no height and no gap leaves nothing behind");
    }

    #[test]
    fn an_even_stack_is_the_same_stack_with_one_gap_before_every_block_but_the_first() {
        let heights = [34.0, 82.0, 34.0];
        assert_eq!(slots(&heights, 6.0), stack(&[(0.0, 34.0), (6.0, 82.0), (6.0, 34.0)]));
        assert_eq!(stack_h(&heights, 6.0), span(&[(0.0, 34.0), (6.0, 82.0), (6.0, 34.0)]));
    }

    #[test]
    fn a_dragged_block_takes_the_slot_whose_centre_is_nearest() {
        let s = slots(&[32.0, 32.0, 120.0], 6.0);
        assert_eq!(slot_at(&s, 0.0), Some(0));
        assert_eq!(slot_at(&s, 16.0), Some(0));
        assert_eq!(slot_at(&s, 54.0), Some(1));
        assert_eq!(slot_at(&s, 136.0), Some(2));
        assert_eq!(slot_at(&s, -400.0), Some(0), "above the stack is the first slot");
        assert_eq!(slot_at(&s, 4000.0), Some(2), "below it is the last");
        assert_eq!(slot_at(&[], 0.0), None);
    }

    #[test]
    fn palette_rows_stack_from_their_top_without_overlapping() {
        let r = rows(3, 60.0, 176.0, 34.0, 4.0);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].y, 60.0);
        assert_eq!(r[1].y, 98.0);
        assert_eq!(r[2].y, 136.0);
        for c in &r {
            assert_eq!((c.x, c.w, c.h), (0.0, 176.0, 34.0));
        }
        assert!(rows(0, 60.0, 176.0, 34.0, 4.0).is_empty());
    }
}
