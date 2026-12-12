use super::*;
use uxivil_model::tiles::Tile;

fn band(shot: &tiny_skia::Pixmap, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>, bg: [u8; 4]) -> Option<(u32, u32)> {
    let inked = |y: u32| xs.clone().any(|x| x < shot.width() && y < shot.height() && diff::diff(diff::pixel(shot, x, y), bg) > 25);
    let rows: Vec<u32> = ys.filter(|y| inked(*y)).collect();
    Some((*rows.first()?, *rows.last()?))
}

fn in_a_labelled_cell(first: Tile, shown: &[Tile], cols: usize) -> Vec<String> {
    std::iter::once(first).chain(shown.iter().copied().filter(|t| *t != first).take(2 * cols - 2)).map(|t| t.name().to_string()).collect()
}

#[test]
fn every_quick_action_names_itself_on_one_line() {
    let mut measured = 0;
    let mut all = Sim::new(&Options { tiles: Tile::NATIVE.iter().map(|t| t.name().to_string()).collect(), ..Options::default() });
    script::run(&mut all, "open panel\ntick 900\n", &std::env::temp_dir()).expect("the dashboard opens");
    let (shown, cols) = (all.model.shown_tiles(), all.model.tile_columns());
    for tile in Tile::NATIVE.into_iter() {
        let mut sim = Sim::new(&Options { tiles: in_a_labelled_cell(tile, &shown, cols), ..Options::default() });
        script::run(&mut sim, "open panel\ntick 900\n", &std::env::temp_dir()).expect("the dashboard opens");
        let shot = sim.shot();
        let Some((_, r)) = sim.model.geom().tiles.iter().find(|(t, _)| *t == tile).copied() else { continue };
        let label_w = r.w - r.h - 2.0 * crate::layout::GAP_S;
        if label_w < 10.0 || !sim.model.shown_tiles().contains(&tile) {
            continue;
        }
        let xs = (r.x + r.h + crate::layout::GAP_S) as u32..(r.x + r.w - crate::layout::GAP_S) as u32;
        let bg = diff::pixel(&shot, xs.start + 1, r.y as u32 + 4);
        let Some((top, bottom)) = band(&shot, xs, (r.y as u32 + 5)..((r.y + r.h) as u32 - 5), bg) else { continue };
        measured += 1;
        let tall = bottom - top + 1;
        assert!(tall <= 16, "{:?} draws {:?} over {tall} px of rows in a {label_w} px box, which is more than one line of {} px text", tile, tile.label(), crate::layout::TEXT);
    }
    assert!(measured >= 10, "the sweep really does measure the labels: {measured} of them");
}
