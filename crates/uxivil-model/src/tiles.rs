pub const MIN_COLS: usize = 3;
pub const MAX_COLS: usize = 6;
pub const DEFAULT_COLS: usize = 4;
pub const SQUARE_COLS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tile {
    Wifi,
    Bt,
    Air,
    Dnd,
    Kb,
    Night,
    Shot,
    Record,
    Pick,
    Vpn,
    Power,
    Wall,
    Emoji,
    Settings,
    Files,
    Caffeine,
    Clipboard,
    Timer,
    Profile,
    Script(&'static str),
}

impl Tile {
    pub const NATIVE: [Tile; 19] = [Tile::Wifi, Tile::Bt, Tile::Dnd, Tile::Power, Tile::Kb, Tile::Shot, Tile::Record, Tile::Pick, Tile::Emoji, Tile::Wall, Tile::Night, Tile::Air, Tile::Vpn, Tile::Settings, Tile::Files, Tile::Caffeine, Tile::Clipboard, Tile::Timer, Tile::Profile];
    const DEFAULT_ON: [Tile; 6] = [Tile::Wifi, Tile::Bt, Tile::Dnd, Tile::Power, Tile::Kb, Tile::Shot];

    pub fn name(self) -> &'static str {
        match self {
            Tile::Wifi => "wifi",
            Tile::Bt => "bluetooth",
            Tile::Air => "airplane",
            Tile::Dnd => "dnd",
            Tile::Kb => "keyboard",
            Tile::Night => "night",
            Tile::Shot => "screenshot",
            Tile::Record => "record",
            Tile::Pick => "color",
            Tile::Vpn => "vpn",
            Tile::Power => "power",
            Tile::Wall => "wallpaper",
            Tile::Emoji => "emoji",
            Tile::Settings => "settings",
            Tile::Files => "files",
            Tile::Caffeine => "caffeine",
            Tile::Clipboard => "clipboard",
            Tile::Timer => "timer",
            Tile::Profile => "profile",
            Tile::Script(name) => name,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tile::Wifi => "Wi-Fi",
            Tile::Bt => "Bluetooth",
            Tile::Air => "Airplane mode",
            Tile::Dnd => "Do not disturb",
            Tile::Kb => "Keyboard layout",
            Tile::Night => "Night light",
            Tile::Shot => "Screenshot",
            Tile::Record => "Record screen",
            Tile::Pick => "Pick a color",
            Tile::Vpn => "VPN",
            Tile::Power => "Power",
            Tile::Wall => "Wallpaper",
            Tile::Emoji => "Emoji",
            Tile::Settings => "Settings",
            Tile::Files => "Files",
            Tile::Caffeine => "Caffeine",
            Tile::Clipboard => "Clipboard",
            Tile::Timer => "Timer",
            Tile::Profile => "Power profile",
            Tile::Script(name) => crate::scripts::id_of(name).unwrap_or(name),
        }
    }

    pub fn parse(s: &str) -> Option<Tile> {
        if crate::scripts::id_of(s).is_some() {
            return Some(Tile::Script(crate::scripts::intern(s)));
        }
        Tile::NATIVE.into_iter().find(|t| t.name() == s)
    }

    pub fn script(self) -> Option<&'static str> {
        match self {
            Tile::Script(name) => Some(name),
            _ => None,
        }
    }
}

impl crate::ordered::Named for Tile {
    const ALL: &'static [Tile] = &Tile::NATIVE;

    fn name(self) -> &'static str {
        Tile::name(self)
    }

    fn parse(s: &str) -> Option<Tile> {
        Tile::parse(s)
    }

    fn default_on(self, saved: bool) -> bool {
        !saved && Tile::DEFAULT_ON.contains(&self)
    }

}

pub type Tiles = crate::ordered::Ordered<Tile>;

pub fn columns(n: usize, preferred: usize) -> usize {
    let preferred = preferred.clamp(MIN_COLS, MAX_COLS);
    if n == 0 {
        return preferred;
    }
    let spare = |cols: usize| {
        let rows = n.div_ceil(cols);
        cols - (n - cols * (rows - 1))
    };
    let distance = |cols: usize| (cols as i32 - preferred as i32).unsigned_abs();
    (MIN_COLS..=MAX_COLS).min_by_key(|&c| (spare(c), distance(c), MAX_COLS - c)).unwrap_or(preferred)
}

pub fn spans(n: usize, cols: usize) -> Vec<Vec<usize>> {
    let cols = cols.clamp(MIN_COLS, MAX_COLS);
    if n == 0 {
        return Vec::new();
    }
    let rows = n.div_ceil(cols);
    let top = n - cols * (rows - 1);
    let mut out = Vec::with_capacity(rows);
    for r in 0..rows {
        let k = if r == 0 { top } else { cols };
        let extra = cols - k;
        let mut row = vec![1; k];
        for i in 0..extra {
            row[i % k] += 1;
        }
        out.push(row);
    }
    out
}

pub fn tile_spans(shown: &[Tile], cols: usize) -> Vec<(Tile, usize)> {
    let mut out = Vec::with_capacity(shown.len());
    let mut it = shown.iter().copied();
    for row in spans(shown.len(), cols) {
        for span in row {
            let Some(t) = it.next() else { break };
            out.push((t, span));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn defaults_show_six_tiles_and_list_every_tile_once() {
        let t = Tiles::default();
        assert_eq!(t.shown().len(), 6);
        assert_eq!(t.all().count(), Tile::NATIVE.len());
    }

    #[test]
    fn names_round_trip_with_order_and_disabled_marks() {
        let mut t = Tiles::default();
        assert!(t.toggle(Tile::Kb));
        assert!(t.move_to(Tile::Power, 0));
        let names = t.names();
        assert_eq!(names[0], "power");
        assert!(names.contains(&"-keyboard".to_string()));
        assert_eq!(Tiles::from_names(&names), t);
    }

    #[test]
    fn saved_lists_disable_unlisted_tiles_and_ignore_junk() {
        let t = Tiles::from_names(&s(&["power", "junk", "wifi"]));
        assert_eq!(t.shown(), vec![Tile::Power, Tile::Wifi]);
        assert_eq!(t.all().count(), Tile::NATIVE.len());
    }

    #[test]
    fn every_tile_can_be_enabled_and_moved_anywhere() {
        let mut t = Tiles::default();
        for tile in Tile::NATIVE {
            if !t.is_on(tile) {
                assert!(t.toggle(tile));
            }
        }
        assert_eq!(t.shown().len(), Tile::NATIVE.len());
        assert!(t.move_to(Tile::Vpn, 0));
        assert_eq!(t.index(Tile::Vpn), Some(0));
        assert!(t.move_to(Tile::Vpn, 99));
        assert_eq!(t.index(Tile::Vpn), Some(Tile::NATIVE.len() - 1));
        assert!(!t.move_to(Tile::Vpn, 99));
    }

    #[test]
    fn columns_avoid_spare_cells_then_stay_near_the_preference() {
        assert_eq!(columns(6, 4), 3);
        assert_eq!(columns(5, 4), 5);
        assert_eq!(columns(4, 4), 4);
        assert_eq!(columns(3, 4), 3);
        assert_eq!(columns(7, 4), 4);
        assert_eq!(columns(8, 4), 4);
        assert_eq!(columns(10, 4), 5);
        assert_eq!(columns(0, 4), 4);
        for n in 1..=12 {
            for pref in MIN_COLS..=MAX_COLS {
                let c = columns(n, pref);
                assert!((MIN_COLS..=MAX_COLS).contains(&c));
            }
        }
    }

    #[test]
    fn spans_fill_every_row_and_balance_rows() {
        assert_eq!(spans(0, 4), Vec::<Vec<usize>>::new());
        assert_eq!(spans(1, 3), vec![vec![3]]);
        assert_eq!(spans(2, 3), vec![vec![2, 1]]);
        assert_eq!(spans(6, 4), vec![vec![2, 2], vec![1, 1, 1, 1]]);
        assert_eq!(spans(7, 5), vec![vec![3, 2], vec![1, 1, 1, 1, 1]]);
        assert_eq!(spans(8, 5), vec![vec![2, 2, 1], vec![1, 1, 1, 1, 1]]);
        assert_eq!(spans(10, 5), vec![vec![1, 1, 1, 1, 1], vec![1, 1, 1, 1, 1]]);
        for n in 1..=12 {
            for cols in MIN_COLS..=MAX_COLS {
                let rows = spans(n, cols);
                let per = rows[0].iter().sum::<usize>();
                assert_eq!(per, cols);
                assert_eq!(rows.iter().map(|r| r.len()).sum::<usize>(), n);
                for r in &rows {
                    assert_eq!(r.iter().sum::<usize>(), per, "n={n} cols={cols}");
                }
            }
        }
    }

    #[test]
    fn tile_spans_pairs_every_shown_tile_with_its_row_span() {
        let shown = [Tile::Wifi, Tile::Bt, Tile::Dnd, Tile::Power, Tile::Kb, Tile::Shot];
        let paired = tile_spans(&shown, 4);
        assert_eq!(paired.len(), shown.len());
        assert_eq!(paired.iter().map(|(t, _)| *t).collect::<Vec<_>>(), shown);
        assert_eq!(paired[0].1, 2, "the first row's spare cell widens the first tile");
        assert!(tile_spans(&[], 4).is_empty());
    }
}

pub type Cell = crate::geom::Rect;

pub fn edge(cell: f32, gap: f32, col: usize) -> f32 {
    (col as f32 * (cell + gap)).round()
}

pub fn span_w(cell: f32, gap: f32, col: usize, span: usize) -> f32 {
    edge(cell, gap, col + span) - gap - edge(cell, gap, col)
}

pub fn cells(n: usize, cols: usize, cell: f32, gap: f32, h: f32) -> Vec<Cell> {
    let mut out = Vec::with_capacity(n);
    for (r, row) in spans(n, cols).into_iter().enumerate() {
        let mut col = 0;
        for span in row {
            out.push(Cell { x: edge(cell, gap, col), y: r as f32 * (h + gap), w: span_w(cell, gap, col, span), h });
            col += span;
        }
    }
    out.truncate(n);
    out
}

pub fn slot_at(cells: &[Cell], x: f32, y: f32) -> Option<usize> {
    hit(cells, x, y).or_else(|| crate::geom::nearest(cells, x, y))
}

pub fn inside(cells: &[Cell], x: f32, y: f32) -> bool {
    let bottom = cells.iter().map(|c| c.y + c.h).fold(0.0, f32::max);
    let right = cells.iter().map(|c| c.x + c.w).fold(0.0, f32::max);
    x >= -TILE_SLACK && x <= right + TILE_SLACK && y >= -TILE_SLACK && y <= bottom + TILE_SLACK
}

pub const TILE_SLACK: f32 = 16.0;

pub fn hit(cells: &[Cell], x: f32, y: f32) -> Option<usize> {
    cells.iter().position(|c| c.contains(x, y))
}

#[cfg(test)]
mod grid_tests {
    use super::*;

    #[test]
    fn cells_fill_every_row_edge_to_edge() {
        let (cell, gap, h) = (66.0, 4.0, 42.0);
        let width = 4.0 * cell + 3.0 * gap;
        for n in 1..=12 {
            let cols = columns(n, 4);
            let boxes = cells(n, cols, cell, gap, h);
            assert_eq!(boxes.len(), n, "{n} tiles");
            let rows = n.div_ceil(cols);
            for r in 0..rows {
                let row: Vec<&Cell> = boxes.iter().filter(|c| (c.y - r as f32 * (h + gap)).abs() < 0.01).collect();
                let used: f32 = row.iter().map(|c| c.w).sum::<f32>() + gap * (row.len() as f32 - 1.0);
                let full = cols as f32 * cell + gap * (cols as f32 - 1.0);
                assert!((used - full).abs() < 0.01 || row.len() < cols, "n={n} row={r} used={used} full={full}");
            }
            assert!(boxes.iter().all(|c| c.x >= 0.0 && c.x + c.w <= width + 0.01) || cols != 4);
        }
    }

    #[test]
    fn cells_snap_their_edges_to_whole_pixels_and_still_fill_the_row() {
        let (width, gap, h) = (276.0, 4.0, 42.0);
        for cols in 3..=6 {
            let cell = (width - (cols as f32 - 1.0) * gap) / cols as f32;
            let boxes = cells(cols, cols, cell, gap, h);
            for c in &boxes {
                assert_eq!(c.x, c.x.trunc(), "{cols} columns: a cell starts on a whole pixel");
                assert_eq!(c.w, c.w.trunc(), "{cols} columns: a cell is a whole number of pixels wide");
                assert!((c.w - cell).abs() <= 1.0, "{cols} columns: a cell is within a pixel of its share");
            }
            assert_eq!(boxes[0].x, 0.0);
            assert_eq!(boxes[cols - 1].x + boxes[cols - 1].w, width, "{cols} columns: the last cell ends on the card frame");
            for pair in boxes.windows(2) {
                assert_eq!(pair[1].x - (pair[0].x + pair[0].w), gap, "{cols} columns: every gap is exactly the gap");
            }
        }
        let wide = cells(7, 4, 66.0, 4.0, 42.0);
        assert_eq!(wide[0].w, 2.0 * 66.0 + 4.0, "a spanning tile covers its cells and the gap between them");
        assert_eq!(wide[1].x, 2.0 * 66.0 + 2.0 * 4.0, "the next tile starts one gap after it");
    }

    #[test]
    fn a_pointer_lands_on_the_nearest_slot() {
        let boxes = cells(6, 3, 60.0, 4.0, 42.0);
        assert_eq!(slot_at(&boxes, 10.0, 5.0), Some(0));
        assert_eq!(slot_at(&boxes, 200.0, 5.0), Some(2), "the far right of the top row");
        assert_eq!(slot_at(&boxes, 10.0, 60.0), Some(3), "the second row starts again at the left");
        assert_eq!(slot_at(&boxes, -50.0, -50.0), Some(0), "outside still snaps to the closest");
        assert_eq!(slot_at(&[], 0.0, 0.0), None);
        let wide = cells(7, 4, 66.0, 4.0, 42.0);
        assert_eq!(slot_at(&wide, 12.0, 21.0), Some(0), "the edge of a wide slot is that slot, not the nearer centre below it");
        assert_eq!(slot_at(&wide, 12.0, 67.0), Some(3));
    }

    #[test]
    fn the_grid_knows_when_the_pointer_has_left_it() {
        let boxes = cells(6, 3, 60.0, 4.0, 42.0);
        assert!(inside(&boxes, 10.0, 10.0));
        assert!(inside(&boxes, 0.0, 0.0));
        assert!(!inside(&boxes, 10.0, 200.0), "below the grid is the tray");
        assert!(!inside(&boxes, 400.0, 10.0));
    }
}

#[cfg(test)]
mod shown_tests {
    use super::*;

    fn state() -> Tiles {
        Tiles::from_names(&Tile::NATIVE.iter().map(|t| t.name().to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn a_tile_moves_to_a_slot_counted_among_the_shown_ones() {
        let mut s = state();
        for t in [Tile::Kb, Tile::Shot] {
            s.set_on(t, false);
        }
        let before = s.shown();
        let last = *before.last().expect("shown");
        let first = before[0];
        assert!(s.move_before(last, first), "the last shown tile moves in front of the first");
        assert_eq!(s.shown_index(last), Some(0));
        assert_eq!(s.shown().len(), before.len(), "hiding is untouched by a move");
        assert!(!s.move_before(last, last), "moving onto itself changes nothing");
        assert_eq!(s.shown_index(Tile::Kb), None, "a hidden tile has no slot");
    }

    #[test]
    fn showing_and_hiding_reports_whether_anything_changed() {
        let mut s = state();
        assert!(s.set_on(Tile::Vpn, false) || !s.is_on(Tile::Vpn));
        assert!(!s.set_on(Tile::Vpn, false), "setting the same state twice is a no-op");
        assert!(s.set_on(Tile::Vpn, true));
        assert!(s.is_on(Tile::Vpn));
    }
}
