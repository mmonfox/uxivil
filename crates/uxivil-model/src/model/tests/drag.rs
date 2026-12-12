use super::super::*;
use super::support::*;
use crate::blocks::Block;
use crate::model::drag::HOLD_SLOP;
use crate::pill_items::PillItem;

const CARD_X: f32 = 25.0;
const CARD_TOP: f32 = 54.0;
const PAD: f32 = 12.0;
const PANEL_W: f32 = 300.0;
const PALETTE_X: f32 = CARD_X + PANEL_W + 10.0;
const PALETTE_W: f32 = 200.0;
const ROW_H: f32 = 32.0;
const BLOCK_GAP: f32 = 6.0;
const CELL: f32 = 56.0;
const TILE_CELL: f32 = 64.0;
const TILE_H: f32 = 42.0;
const ITEM_W: f32 = 40.0;
const PILL_TOP: f32 = 12.0;
const PILL_H: f32 = 32.0;

#[test]
fn a_known_grid_answers_slot_at_hit_and_inside_the_same_way_before_and_after_the_geometry_merge() {
    let boxes = tiles::cells(6, 3, 66.0, 4.0, 42.0);
    assert_eq!(boxes[0], tiles::Cell { x: 0.0, y: 0.0, w: 66.0, h: 42.0 });
    assert_eq!(boxes[2], tiles::Cell { x: 140.0, y: 0.0, w: 66.0, h: 42.0 });
    assert_eq!(boxes[3], tiles::Cell { x: 0.0, y: 46.0, w: 66.0, h: 42.0 });

    assert_eq!(tiles::hit(&boxes, 30.0, 20.0), Some(0));
    assert_eq!(tiles::hit(&boxes, 67.0, 20.0), None, "a point in the gap between cells hits nothing");
    assert_eq!(tiles::hit(&boxes, 500.0, 500.0), None, "a point outside the grid hits nothing");

    assert_eq!(tiles::slot_at(&boxes, 30.0, 20.0), Some(0));
    assert_eq!(tiles::slot_at(&boxes, 67.0, 20.0), Some(0), "the nearest centre still answers inside a gap");
    assert_eq!(tiles::slot_at(&boxes, 500.0, 500.0), Some(5), "even far outside, the nearest slot wins");

    assert!(tiles::inside(&boxes, 30.0, 20.0));
    assert!(tiles::inside(&boxes, 67.0, 20.0));
    assert!(!tiles::inside(&boxes, 500.0, 500.0));
}

fn ready() -> Model {
    ready_scaled(0.0)
}

fn ready_scaled(a: f32) -> Model {
    let mut m = Model::new(
        Features {
            night: true,
            screenshot: true,
            pick: true,
            copy: true,
            type_text: true,
            emoji: true,
            wallpapers: true,
            ..scaled(a)
        },
        at(0),
    );
    m.update(Msg::Start, at(0));
    m.update(Msg::Audio(audio::Audio { volume: 40, mic: Some(audio::Level { volume: 50, muted: false }), ..Default::default() }), at(0));
    m.update(Msg::Backlight(session::Backlight { available: true, percent: 60 }), at(0));
    settle(&mut m, 300);
    m
}

fn island_ready() -> Model {
    let mut m = ready();
    m.update(Msg::Notif(notify::Notifications { available: true, ..Default::default() }), at(0));
    settle(&mut m, 300);
    m
}

type Island = (Vec<(PillItem, Rect)>, Vec<(u8, PillItem, Rect)>);

fn island_rects(m: &Model, w: impl Fn(PillItem) -> f32, gap: f32) -> Island {
    let (mut tabs, mut chips) = (Vec::new(), Vec::new());
    let mut x = 100.0;
    for it in m.shown_pill_items() {
        let worn = it.dash().map(|n| (n, m.chips_on(n))).filter(|(_, c)| !c.is_empty());
        let Some((n, worn)) = worn else {
            tabs.push((it, Rect { x, y: PILL_TOP, w: w(it), h: PILL_H }));
            x += w(it) + gap;
            continue;
        };
        let start = x;
        let mut end = x;
        for c in worn {
            chips.push((n, c, Rect { x, y: PILL_TOP, w: w(c), h: PILL_H }));
            end = x + w(c);
            x += w(c) + gap;
        }
        tabs.push((it, Rect { x: start, y: PILL_TOP, w: end - start, h: PILL_H }));
    }
    (tabs, chips)
}

fn pill_rects(m: &Model) -> Island {
    island_rects(m, |_| ITEM_W, 0.0)
}

const PAL_SECTION_H: f32 = 21.0;

fn pal_slots(m: &Model) -> Vec<(Item, Rect)> {
    let pitch = CELL + 4.0;
    let mut out = Vec::new();
    let mut y = CARD_TOP + PAD;
    let mut drawn = 0;
    for (_, section) in m.palette_sections() {
        if section.is_empty() {
            continue;
        }
        if drawn > 0 {
            y += 4.0;
        }
        y += PAL_SECTION_H;
        for (i, item) in section.iter().enumerate() {
            out.push((*item, Rect { x: PALETTE_X + PAD + (i % 3) as f32 * pitch, y: y + 4.0 + (i / 3) as f32 * pitch, w: CELL, h: CELL }));
        }
        y += section.len().div_ceil(3) as f32 * pitch;
        drawn += 1;
    }
    out
}

fn geom(m: &mut Model) -> Geom {
    let blocks = m.shown_blocks();
    let mut y = CARD_TOP + PAD;
    let mut rects = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        let gap = if i == 0 { 0.0 } else { BLOCK_GAP };
        let h = gap + if *b == Block::Tiles { 90.0 } else { ROW_H };
        rects.push((*b, Rect { x: CARD_X + PAD, y, w: 276.0, h }));
        y += h;
    }
    let grid_y = rects.iter().find(|(b, _)| *b == Block::Tiles).map(|(_, r)| r.y + BLOCK_GAP).unwrap_or(0.0);
    let shown = m.shown_tiles();
    let cols = m.tile_columns();
    let cells = tiles::cells(shown.len(), cols, TILE_CELL, 4.0, TILE_H);
    let grid = (CARD_X + PAD, grid_y);
    let tile_rects: Vec<(Tile, Rect)> = shown.iter().zip(&cells).map(|(t, c)| (*t, Rect { x: grid.0 + c.x, y: grid.1 + c.y, w: c.w, h: c.h })).collect();
    let (pill, worn) = pill_rects(m);
    let forms: Vec<(Item, (f32, f32))> = Item::all()
        .into_iter()
        .map(|item| {
            let size = match item {
                Item::Tile(t) => tile_rects.iter().find(|(x, _)| *x == t).map(|(_, r)| (r.w, r.h)).unwrap_or((TILE_CELL, TILE_H)),
                Item::Block(b) => (276.0, if b == Block::Tiles { 90.0 } else { ROW_H }),
                Item::Pill(i) => pill.iter().map(|(x, r)| (*x, *r)).chain(worn.iter().map(|(_, x, r)| (*x, *r))).find(|(x, _)| *x == i).map(|(_, r)| (r.w, r.h)).unwrap_or((ITEM_W, PILL_H)),
            };
            (item, size)
        })
        .collect();
    let g = Geom {
        card: Rect { x: CARD_X, y: CARD_TOP, w: PANEL_W, h: y - CARD_TOP + PAD },
        palette: Rect { x: PALETTE_X, y: CARD_TOP, w: PALETTE_W, h: 400.0 },
        grid,
        tiles: tile_rects,
        cells,
        blocks: rects,
        pal: pal_slots(m),
        pal_cell: (CELL, CELL),
        forms,
        pill,
        chips: worn,
        board: m.board(),
    };
    m.set_geom(g.clone());
    g
}

fn edit(m: &mut Model, ms: u64) {
    m.update(Msg::GridEdit(true), at(ms));
    settle(m, 400);
}

fn tile_rect(g: &Geom, t: Tile) -> Rect {
    g.tiles.iter().find(|(x, _)| *x == t).map(|(_, r)| *r).expect("a tile on the grid")
}

fn pill_rect(g: &Geom, i: PillItem) -> Rect {
    g.rect(Item::Pill(i))
}

#[test]
fn turning_edit_on_slides_the_palette_in_and_turning_it_off_slides_it_back() {
    let mut m = ready();
    assert_eq!(m.palette_k(), 0.0);
    assert!(!m.palette_showing());
    m.update(Msg::GridEdit(true), at(10));
    assert!(m.palette_showing());
    settle(&mut m, 400);
    assert_eq!(m.palette_k(), 1.0);
    let fx = m.update(Msg::GridEdit(false), at(500));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Dashboard, _, _))), "leaving edit mode saves the dashboard");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Tiles, _, _))));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Island, _, _))));
    settle(&mut m, 900);
    assert_eq!(m.palette_k(), 0.0);
    assert!(!m.palette_showing());
}

#[test]
fn the_palette_slide_reverses_from_where_it_got_to_instead_of_restarting() {
    let mut m = Model::new(scaled(1.0), at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::GridEdit(true), at(0));
    for ms in (16..=96).step_by(16) {
        m.update(Msg::Tick, at(ms));
    }
    let mid = m.palette_k();
    assert!(mid > 0.0 && mid < 1.0, "caught mid-slide at {mid}");
    m.update(Msg::GridEdit(false), at(96));
    assert_eq!(m.palette_k(), mid, "reversing never jumps");
    m.update(Msg::Tick, at(112));
    assert!(m.palette_k() < mid, "and continues from there, backwards");
    m.update(Msg::GridEdit(true), at(112));
    let back = m.palette_k();
    m.update(Msg::Tick, at(128));
    assert!(m.palette_k() > back, "reversing again picks the progress back up");
}

#[test]
fn a_block_is_dragged_by_its_body_and_a_drag_downwards_reorders_the_dashboard() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let first = g.blocks[0].0;
    let third = g.blocks[2].1;
    let body = g.blocks[0].1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Block(first)), "the whole block body is the handle");
    settle(&mut m, 60);
    assert!(m.lift(Item::Block(first)) > 0.0, "the held block is lifted");
    assert_eq!(m.lift(Item::Block(g.blocks[1].0)), 0.0, "the others are not");
    m.update(Msg::EditMove(body.center().0, third.center().1), at(30));
    assert_eq!(m.shown_blocks().iter().position(|b| *b == first), Some(2), "the block takes the slot under the pointer");
    let fx = m.update(Msg::EditDrop, at(40));
    assert_eq!(m.held(), None);
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Dashboard, _, _))));
    assert_eq!(m.shown_blocks().len(), g.blocks.len(), "a reorder never adds or drops a block");
}

#[test]
fn a_block_dragged_into_the_palette_leaves_the_dashboard_and_comes_back_from_it() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = g.blocks[1].0;
    let body = g.blocks[1].1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    let fx = m.update(Msg::EditDrop, at(40));
    assert!(!m.drag.boards.get(0).is_on(victim), "a block dropped on the palette is hidden");
    assert!(m.hidden_blocks().contains(&victim));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Dashboard, _, _))));
    settle(&mut m, 400);

    let g = geom(&mut m);
    let row = g.pal_rect(Item::Block(victim));
    m.update(Msg::EditGrab(row.center().0, row.center().1), at(50));
    assert_eq!(m.held(), Some(Item::Block(victim)));
    assert!(!m.drag.boards.get(0).is_on(victim), "it stays hidden until the pointer is over the card");
    let slot = g.blocks[0].1;
    m.update(Msg::EditMove(slot.center().0, slot.y + 2.0), at(60));
    assert!(m.drag.boards.get(0).is_on(victim));
    settle(&mut m, 400);
    assert_eq!(m.shown_blocks().first(), Some(&victim), "it lands in the slot under the pointer");
    m.update(Msg::EditDrop, at(70));
    assert!(m.drag.boards.get(0).is_on(victim));
}

#[test]
fn a_tile_travels_between_the_grid_and_the_palette_in_surface_coordinates() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = m.shown_tiles()[1];
    let start = tile_rect(&g, victim);
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Tile(victim)), "a tile grab never picks up the block under it");
    m.update(Msg::EditMove(PALETTE_X + 30.0, CARD_TOP + 30.0), at(30));
    let fx = m.update(Msg::EditDrop, at(40));
    assert!(!m.shown_tiles().contains(&victim));
    assert!(m.hidden_tiles().contains(&victim));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Tiles, _, _))));
    settle(&mut m, 400);

    let g = geom(&mut m);
    let face = g.pal_rect(Item::Tile(victim));
    m.update(Msg::EditGrab(face.center().0, face.center().1), at(50));
    assert_eq!(m.held(), Some(Item::Tile(victim)));
    let head = g.cells[0];
    m.update(Msg::EditMove(g.grid.0 + head.center().0, g.grid.1 + head.center().1), at(60));
    settle(&mut m, 400);
    assert_eq!(m.shown_tiles().first(), Some(&victim), "it lands in the slot under the pointer");
    m.update(Msg::EditDrop, at(70));
    assert!(m.shown_tiles().contains(&victim));
}

#[test]
fn a_tile_dragged_onto_another_slot_reorders_the_grid() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let before = m.shown_tiles();
    assert!(before.len() >= 3, "{before:?}");
    let first = before[0];
    let third = g.cells[2];
    m.update(Msg::EditGrab(g.grid.0 + g.cells[0].x + 5.0, g.grid.1 + g.cells[0].y + 5.0), at(20));
    assert_eq!(m.held(), Some(Item::Tile(first)));
    m.update(Msg::EditMove(g.grid.0 + third.center().0, g.grid.1 + third.center().1), at(30));
    assert_eq!(m.shown_tiles().iter().position(|t| *t == first), Some(2), "the held tile takes the slot under the pointer");
    let fx = m.update(Msg::EditDrop, at(40));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Tiles, _, _))), "the new order is saved");
    assert_eq!(m.shown_tiles().len(), before.len(), "reordering never adds or drops a tile");
}

#[test]
fn a_tile_pulled_from_the_palette_and_dropped_outside_stays_hidden() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let spare = m.hidden_tiles().first().copied().expect("a hidden tile");
    let before = m.shown_tiles();
    let face = g.pal_rect(Item::Tile(spare));
    m.update(Msg::EditGrab(face.center().0, face.center().1), at(20));
    assert!(!m.shown_tiles().contains(&spare), "it is not in the grid until the pointer is");
    m.update(Msg::EditMove(g.grid.0 + g.cells[0].center().0, g.grid.1 + g.cells[0].center().1), at(30));
    assert!(m.tiles.is_on(spare), "the pointer over a cell puts it back");
    m.update(Msg::EditMove(PALETTE_X + 30.0, CARD_TOP + 30.0), at(40));
    m.update(Msg::EditDrop, at(50));
    assert!(!m.shown_tiles().contains(&spare), "changing your mind leaves the grid as it was");
    assert_eq!(m.shown_tiles(), before);
}

#[test]
fn leaving_edit_mode_saves_and_forgets_the_held_item() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let start = tile_rect(&g, m.shown_tiles()[0]);
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(20));
    assert!(m.held().is_some());
    let fx = m.update(Msg::GridEdit(false), at(30));
    assert_eq!(m.held(), None);
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Tiles, _, _))));
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(40));
    assert_eq!(m.held(), None, "nothing can be grabbed when editing is off");
}

#[test]
fn nothing_can_be_grabbed_while_edit_mode_is_off() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    m.update(Msg::GridEdit(false), at(20));
    settle(&mut m, 400);
    m.update(Msg::EditGrab(g.blocks[0].1.center().0, g.blocks[0].1.center().1), at(30));
    assert_eq!(m.held(), None);
    assert_eq!(m.offset(Item::Block(g.blocks[0].0)), (0.0, 0.0), "blocks sit exactly where the column puts them");
}

#[test]
fn an_unavailable_block_never_reaches_the_dashboard_even_when_it_is_on() {
    let mut m = Model::new(scaled(0.0), at(0));
    m.update(Msg::Start, at(0));
    settle(&mut m, 300);
    assert!(m.drag.boards.get(0).is_on(Block::Mic));
    assert!(!m.block_available(Block::Mic), "there is no microphone on this machine");
    assert!(!m.shown_blocks().contains(&Block::Mic));
    assert!(m.shown_blocks().contains(&Block::Volume));
}

#[test]
fn a_machine_that_answers_wpctl_is_absent_loses_volume_too_not_only_mic() {
    let mut m = Model::new(scaled(0.0), at(0));
    m.update(Msg::Start, at(0));
    settle(&mut m, 300);
    assert!(m.shown_blocks().contains(&Block::Volume), "nothing has asked wpctl yet, so audio is assumed to work (2026-10-03: \"Ensure uxivil works on other platforms/environments\")");

    m.update(Msg::Audio(audio::Audio { available: false, ..Default::default() }), at(301));
    settle(&mut m, 300);
    assert!(!m.block_available(Block::Volume), "wpctl itself answered that there is no audio here");
    assert!(!m.block_available(Block::Mic));
    assert!(!m.shown_blocks().contains(&Block::Volume));
    assert!(!m.shown_blocks().contains(&Block::Mic));
}

#[test]
fn an_unavailable_tile_is_offered_by_neither_the_grid_nor_the_palette() {
    let mut m = Model::new(scaled(0.0), at(0));
    m.update(Msg::Start, at(0));
    settle(&mut m, 300);
    assert!(!m.tile_available(Tile::Night), "no night-light tool on this machine");
    assert!(!m.shown_tiles().contains(&Tile::Night));
    assert!(!m.hidden_tiles().contains(&Tile::Night));
}

#[test]
fn the_held_block_follows_the_pointer_and_the_others_glide_to_their_slots() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let first = g.blocks[0].0;
    let second = g.blocks[1].0;
    let body = g.blocks[0].1;
    m.update(Msg::EditGrab(body.x + 4.0, body.y + 5.0), at(20));
    assert_eq!(m.offset(Item::Block(second)).1, 0.0, "nothing has moved yet");
    let up = m.ghost().expect("a ghost is in hand").2;
    let down = g.blocks[1].1.center().1 - body.center().1;
    m.update(Msg::EditMove(body.x + 4.0, body.y + 5.0 + down), at(30));
    assert_eq!(m.shown_blocks().first(), Some(&second), "they have swapped");
    assert_eq!((m.ghost().expect("still in hand").2 - up).round(), down.round(), "the grab point stays under the pointer");
    geom(&mut m);
    assert!(m.offset(Item::Block(second)).1 != 0.0, "its neighbour has a slot to chase, not a jump");
    settle(&mut m, 600);
    assert!(m.offset(Item::Block(second)).1.abs() < 0.5, "and it gets there");
    assert_eq!(m.offset(Item::Block(first)), (0.0, 0.0), "the slot it left waits where it rests; only the ghost travels");
}

#[test]
fn the_held_tile_follows_the_pointer_and_the_others_are_left_alone() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let first = m.shown_tiles()[0];
    let other = m.shown_tiles()[1];
    let c = g.cells[0];
    m.update(Msg::EditGrab(g.grid.0 + c.x + 3.0, g.grid.1 + c.y + 4.0), at(20));
    settle(&mut m, 60);
    let (_, x0, y0) = m.ghost().expect("a ghost is in hand");
    m.update(Msg::EditMove(g.grid.0 + c.x + 43.0, g.grid.1 + c.y + 34.0), at(30));
    let (_, x1, y1) = m.ghost().expect("still in hand");
    assert_eq!(((x1 - x0).round(), (y1 - y0).round()), (40.0, 30.0), "the grab point stays under the pointer");
    assert_eq!(m.offset(Item::Tile(first)), (0.0, 0.0), "the slot it left waits where it rests; only the ghost travels");
    assert!(m.lift(Item::Tile(first)) > 0.0, "the held tile is lifted");
    assert_eq!(m.lift(Item::Tile(other)), 0.0, "the others are not");
}

#[test]
fn a_pointer_held_still_reorders_at_most_once_however_long_it_rests() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let held = g.blocks[0].0;
    let body = g.blocks[0].1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    for step in 0..40 {
        let y = g.blocks[2].1.center().1 - 20.0 + step as f32;
        m.update(Msg::EditMove(body.center().0, y), at(30));
        let mut seen = vec![m.shown_blocks()];
        for f in 0..60 {
            m.update(Msg::Tick, at(40 + f * 16));
            geom(&mut m);
            m.update(Msg::EditMove(body.center().0, y), at(40 + f * 16));
            let now = m.shown_blocks();
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        assert!(seen.len() <= 2, "a still pointer at {y} reordered {} times: {seen:?}", seen.len() - 1);
        assert!(m.shown_blocks().contains(&held));
    }
}

#[test]
fn a_sweep_down_the_stack_visits_the_slots_in_order() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let held = g.blocks[0].0;
    let body = g.blocks[0].1;
    let top = g.blocks[0].1.y;
    let bottom = g.blocks.last().unwrap().1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    let mut last = 0;
    let steps = ((bottom.y + bottom.h - top) / 4.0) as usize;
    for step in 0..=steps {
        let y = top + step as f32 * 4.0;
        m.update(Msg::EditMove(body.center().0, y), at(30 + step as u64 * 16));
        m.update(Msg::Tick, at(30 + step as u64 * 16));
        geom(&mut m);
        let i = m.shown_blocks().iter().position(|b| *b == held).expect("still shown");
        assert!(i >= last, "a downward sweep sent {held:?} back from {last} to {i}");
        last = i;
    }
    assert_eq!(last, m.shown_blocks().len() - 1, "the sweep reaches the last slot");
}

#[test]
fn hiding_a_tile_hands_its_presence_from_the_grid_to_the_palette_without_a_gap() {
    let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(1.0) }, at(0));
    m.update(Msg::Start, at(0));
    settle(&mut m, 300);
    m.update(Msg::GridEdit(true), at(300));
    settle(&mut m, 700);
    let victim = m.shown_tiles()[1];
    assert_eq!(m.presences.k(tile_key(victim)), 1.0);
    assert_eq!(m.presences.k(Key::PalTile(victim)), 0.0);

    m.tiles.set_on(victim, false);
    m.update(Msg::Tick, at(1000));
    assert!(m.presences.entering(Key::PalTile(victim)), "the palette copy is rising");
    assert!(!m.presences.entering(tile_key(victim)), "the grid copy is falling");
    for ms in (1000..=1160).step_by(20) {
        m.update(Msg::Tick, at(ms));
        let sum = m.presences.k(tile_key(victim)) + m.presences.k(Key::PalTile(victim));
        assert!((sum - 1.0).abs() < 0.01, "at {ms}ms the pair sums to {sum}");
    }
    assert!(m.hidden_tiles().contains(&victim), "the palette lists it while it fades in");
}

#[test]
fn several_tiles_becoming_spare_at_once_animate_in_on_a_cascade_not_all_together() {
    let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(1.0) }, at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::GridEdit(true), at(0));
    m.drag.boards.get_mut(0).set_on(Block::Tiles, false);
    settle(&mut m, 700);
    assert!(m.hidden_tiles().is_empty(), "no quick action can be placed before the grid exists on the dashboard");

    m.drag.boards.get_mut(0).set_on(Block::Tiles, true);
    for ms in (716..=780).step_by(16) {
        m.update(Msg::Tick, at(ms));
    }
    let eligible = eligible_pal_tiles(&m);
    assert!(eligible.len() > 3, "several quick actions become eligible for the palette at once: {eligible:?}");
    let ks: Vec<f32> = eligible.iter().map(|t| m.presences.k(Key::PalTile(*t))).collect();
    assert!(ks.iter().any(|k| *k > 0.0), "the first ones in line start rising right away");
    assert!(ks.iter().any(|k| *k == 0.0), "but not every one of them: the rest wait their turn instead of jumping in together");
}

fn eligible_pal_tiles(m: &Model) -> Vec<Tile> {
    m.tiles.all().map(|(t, on)| (t, on)).filter(|(t, on)| !on && m.item_supported(Item::Tile(*t))).map(|(t, _)| t).collect()
}

#[test]
fn at_zero_motion_every_spare_cell_is_admitted_in_the_one_update_that_makes_it_spare() {
    let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(0.0) }, at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::GridEdit(true), at(0));
    m.drag.boards.get_mut(0).set_on(Block::Tiles, false);
    m.update(Msg::Tick, at(0));
    assert!(m.hidden_tiles().is_empty(), "no quick action can be placed before the grid exists on the dashboard");

    m.drag.boards.get_mut(0).set_on(Block::Tiles, true);
    m.update(Msg::Tick, at(16));
    let eligible = eligible_pal_tiles(&m);
    assert!(eligible.len() > 3, "several quick actions become eligible for the palette at once: {eligible:?}");
    for t in &eligible {
        assert_eq!(m.presences.k(Key::PalTile(*t)), 1.0, "{t:?} is admitted in the one update that made it spare, at anim_scale 0");
    }
    assert!(!m.animating(), "nothing is left pending once every cell snapped in");
}

#[test]
fn the_palette_admission_stagger_is_real_time_not_tick_count() {
    fn admitted_by(ms_per_tick: u64, until: u64) -> usize {
        let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(1.0) }, at(0));
        m.update(Msg::Start, at(0));
        m.update(Msg::GridEdit(true), at(0));
        m.drag.boards.get_mut(0).set_on(Block::Tiles, false);
        settle(&mut m, 700);
        m.drag.boards.get_mut(0).set_on(Block::Tiles, true);
        let mut ms = 700;
        while ms < until {
            ms = (ms + ms_per_tick).min(until);
            m.update(Msg::Tick, at(ms));
        }
        eligible_pal_tiles(&m).iter().filter(|t| m.presences.k(Key::PalTile(**t)) > 0.0).count()
    }

    for ms_per_tick in [16, 7] {
        assert_eq!(admitted_by(ms_per_tick, 720), 1, "only the first row is in by a tick or two after the drop, at {ms_per_tick}ms ticks");
    }
    let settled_16 = admitted_by(16, 1200);
    let settled_7 = admitted_by(7, 1200);
    assert!(settled_16 > 1, "several rows are admitted well after the drop");
    assert_eq!(settled_16, settled_7, "the same real time admits the same number of rows whether ticks arrive every 16ms or every 7ms: {settled_16} vs {settled_7}");
}

#[test]
fn a_block_leaving_the_dashboard_fades_into_the_palette_over_the_same_span() {
    let mut m = Model::new(scaled(1.0), at(0));
    m.update(Msg::Start, at(0));
    settle(&mut m, 300);
    let victim = Block::Volume;
    m.drag.boards.get_mut(0).set_on(victim, false);
    m.update(Msg::Tick, at(400));
    assert!(m.presences.entering(Key::PalBlock(victim)));
    for ms in (400..=560).step_by(20) {
        m.update(Msg::Tick, at(ms));
        let sum = m.presences.k(block_key(0, victim)) + m.presences.k(Key::PalBlock(victim));
        assert!((sum - 1.0).abs() < 0.01, "at {ms}ms the pair sums to {sum}");
    }
    assert!(m.hidden_blocks().contains(&victim));
}

#[test]
fn an_island_item_leaving_the_pill_fades_into_the_palette_over_the_same_span() {
    let mut m = Model::new(scaled(1.0), at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(notify::Notifications { available: true, ..Default::default() }), at(0));
    settle(&mut m, 300);
    let victim = PillItem::Bell;
    m.drag.pills.set_on(victim, false);
    m.update(Msg::Tick, at(400));
    assert!(m.presences.entering(Key::PalPill(victim)));
    for ms in (400..=560).step_by(20) {
        m.update(Msg::Tick, at(ms));
        let sum = m.presences.k(pill_key(victim)) + m.presences.k(Key::PalPill(victim));
        assert!((sum - 1.0).abs() < 0.01, "at {ms}ms the pair sums to {sum}");
    }
    assert!(m.hidden_pill_items().contains(&victim));
}

#[test]
fn a_dropped_tile_chases_from_the_pointer_to_its_cell_instead_of_snapping() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = m.shown_tiles()[0];
    m.update(Msg::EditGrab(g.grid.0 + g.cells[0].center().0, g.grid.1 + g.cells[0].center().1), at(20));
    assert_eq!(m.held(), Some(Item::Tile(victim)));
    settle(&mut m, 60);
    let (px, py) = (g.grid.0 + g.cells[2].center().0 + 9.0, g.grid.1 + g.cells[2].center().1 - 7.0);
    m.update(Msg::EditMove(px, py), at(30));
    let pointer = m.ghost().expect("a ghost while held");
    m.update(Msg::EditDrop, at(40));
    assert_eq!(m.settling(), Some(Item::Tile(victim)), "the dropped tile keeps chasing");
    assert_eq!(m.ghost(), Some(pointer), "and starts exactly where the pointer left it");
    let g = geom(&mut m);
    assert_eq!(m.settle_to(), Some((tile_rect(&g, victim).x, tile_rect(&g, victim).y)), "aimed at its own cell");
    assert!(m.lift(Item::Tile(victim)) > 0.0, "the lift shadow is still on it while it travels");
}

#[test]
fn a_dropped_block_chases_from_the_pointer_to_its_slot_instead_of_snapping() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = g.blocks[0].0;
    let body = g.blocks[0].1;
    m.update(Msg::EditGrab(body.x + 4.0, body.y + 5.0), at(20));
    settle(&mut m, 60);
    let down = g.blocks[2].1.center().1 - body.center().1;
    m.update(Msg::EditMove(body.x + 4.0, body.y + 5.0 + down), at(30));
    let pointer = m.ghost().expect("a ghost while held");
    m.update(Msg::EditDrop, at(40));
    assert_eq!(m.settling(), Some(Item::Block(victim)));
    assert_eq!(m.ghost(), Some(pointer), "the ghost stays under the pointer at the moment of the drop");
    geom(&mut m);
    assert_eq!(m.settle_to(), Some((m.geom().rect(Item::Block(victim)).x, m.geom().rect(Item::Block(victim)).y)), "and is aimed at its slot");
    assert!(m.lift(Item::Block(victim)) > 0.0);
}

#[test]
fn a_long_press_on_the_grid_enters_edit_mode_with_the_tile_already_held() {
    let mut m = ready();
    m.update(Msg::TogglePanel, at(5));
    settle(&mut m, 300);
    let g = geom(&mut m);
    let victim = m.shown_tiles()[0];
    let (x, y) = (g.grid.0 + g.cells[0].center().0, g.grid.1 + g.cells[0].center().1);
    let fx = m.update(Msg::PressHold(x, y), at(20));
    let token = fx
        .iter()
        .find_map(|e| if let Effect::Timer { msg: Msg::PressHeld(t), .. } = e { Some(*t) } else { None })
        .expect("the press arms a hold timer");
    assert!(!m.drag.live, "nothing happens before the timer");
    m.update(Msg::PressHeld(token), at(520));
    assert!(m.drag.live, "the hold enters edit mode");
    assert_eq!(m.held(), Some(Item::Tile(victim)), "with the tile under the press already grabbed");
}

#[test]
fn a_press_that_moves_or_lifts_before_the_timer_never_enters_edit_mode() {
    let mut m = ready();
    m.update(Msg::TogglePanel, at(5));
    settle(&mut m, 300);
    let g = geom(&mut m);
    let (gx, gy) = g.grid;
    let fx = m.update(Msg::PressHold(gx + 10.0, gy + 10.0), at(20));
    let moved = fx.iter().find_map(|e| if let Effect::Timer { msg: Msg::PressHeld(t), .. } = e { Some(*t) } else { None }).unwrap();
    m.update(Msg::PressMoved(gx + 10.0 + HOLD_SLOP + 1.0, gy + 10.0), at(100));
    m.update(Msg::PressHeld(moved), at(520));
    assert!(!m.drag.live, "a press that wandered is a drag, not a hold");

    let fx = m.update(Msg::PressHold(gx + 10.0, gy + 10.0), at(600));
    let lifted = fx.iter().find_map(|e| if let Effect::Timer { msg: Msg::PressHeld(t), .. } = e { Some(*t) } else { None }).unwrap();
    m.update(Msg::PressEnded, at(700));
    m.update(Msg::PressHeld(lifted), at(1100));
    assert!(!m.drag.live, "a press that let go early is a click");
}

#[test]
fn a_drag_that_ends_outside_both_cards_leaves_edit_mode() {
    let mut m = ready();
    edit(&mut m, 10);
    geom(&mut m);
    m.update(Msg::EditGrab(2.0, 2.0), at(20));
    m.update(Msg::EditMove(2.0, 580.0), at(30));
    m.update(Msg::EditDrop, at(40));
    assert!(!m.drag.live);
}

#[test]
fn a_click_on_the_bare_surface_while_editing_leaves_edit_mode() {
    let mut m = ready();
    edit(&mut m, 10);
    geom(&mut m);
    m.update(Msg::EditGrab(4.0, 560.0), at(20));
    assert_eq!(m.held(), None);
    let fx = m.update(Msg::EditDrop, at(30));
    assert!(!m.drag.live, "a click on the wallpaper is done");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Tiles, _, _))));
}

#[test]
fn a_press_inside_either_card_never_leaves_edit_mode() {
    let mut m = ready();
    edit(&mut m, 10);
    geom(&mut m);
    let r = m.geom().palette;
    m.update(Msg::EditGrab(r.x + r.w - 4.0, r.y + r.h - 4.0), at(20));
    m.update(Msg::EditDrop, at(30));
    assert!(m.drag.live, "a press on empty palette space stays in edit mode");
    let card = m.geom().card;
    m.update(Msg::EditGrab(card.x + 1.0, card.y + card.h - 1.0), at(40));
    m.update(Msg::EditDrop, at(50));
    assert!(m.drag.live, "and so does a press on the card");
}

#[test]
fn opening_a_page_from_the_palette_leaves_edit_mode_first() {
    let mut m = ready();
    edit(&mut m, 10);
    geom(&mut m);
    m.update(Msg::Go(Page::Settings), at(20));
    assert!(!m.drag.live, "the settings page must not open under the edit layer");
    assert_eq!(m.nav.page(), Some(Page::Settings));
}

#[test]
fn the_island_lists_what_is_on_and_available_in_the_saved_order() {
    let m = island_ready();
    let shown = m.shown_pill_items();
    assert_eq!(shown.first(), Some(&PillItem::Apps));
    assert_eq!(shown.last(), Some(&PillItem::Bell));
    assert!(shown.contains(&PillItem::Clock));
    assert!(!shown.contains(&PillItem::Battery), "there is no battery on this machine");
    assert!(m.drag.pills.is_on(PillItem::Battery), "an absent item is still on, just not present");
}

#[test]
fn a_pill_item_dragged_sideways_takes_the_slot_under_the_pointer() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let tabs = m.shown_items(Zone::Island);
    let victim = PillItem::Bell;
    let start = pill_rect(&g, victim);
    let target = pill_rect(&g, PillItem::Apps);
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(victim)));
    settle(&mut m, 60);
    assert!(m.lift(Item::Pill(victim)) > 0.0, "the held item is lifted");
    m.update(Msg::EditMove(target.center().0, target.center().1), at(30));
    assert_eq!(m.shown_items(Zone::Island).first(), Some(&Item::Pill(victim)), "it takes the slot under the pointer, even the first one");
    let fx = m.update(Msg::EditDrop, at(40));
    assert_eq!(m.held(), None);
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Island, _, _))), "the drop saves the island");
    assert_eq!(m.shown_items(Zone::Island).len(), tabs.len(), "a reorder never adds or drops a tab");
}

#[test]
fn a_tab_dragged_down_into_the_palette_leaves_the_island_and_comes_back_where_it_is_dropped() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = PillItem::Bell;
    let start = pill_rect(&g, victim);
    assert!(start.w > 0.0, "the bell is on the island to begin with");
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    let fx = m.update(Msg::EditDrop, at(40));
    assert!(!m.drag.pills.is_on(victim), "a tab dropped in the palette is hidden");
    assert!(m.hidden_pill_items().contains(&victim));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Island, _, _))));
    settle(&mut m, 400);
    assert!(!m.shown_pill_items().contains(&victim));

    let g = geom(&mut m);
    let chip = g.pal_rect(Item::Pill(victim));
    m.update(Msg::EditGrab(chip.center().0, chip.center().1), at(50));
    assert_eq!(m.held(), Some(Item::Pill(victim)));
    assert!(!m.drag.pills.is_on(victim), "it stays hidden until the pointer is back on the island");
    let slot = pill_rect(&g, m.shown_pill_items()[1]);
    m.update(Msg::EditMove(slot.center().0, slot.center().1), at(60));
    assert!(m.drag.pills.is_on(victim));
    settle(&mut m, 400);
    assert_eq!(m.shown_pill_items().get(1), Some(&victim), "it lands in the slot under the pointer");
    m.update(Msg::EditDrop, at(70));
    assert!(m.drag.pills.is_on(victim));
}

#[test]
fn pressing_any_chip_picks_up_the_whole_status_tab_and_moves_every_chip_with_it() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let chips = m.chips_on(0);
    assert!(chips.len() > 1, "the stub machine shows several chips");
    let r = pill_rect(&g, chips[1]);
    m.update(Msg::EditGrab(r.center().0, r.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Dash(0))), "the tab is the thing in hand, not the chip under the pointer");
    assert!(chips.iter().all(|c| !m.busy(Item::Pill(*c))), "no chip is a thing in hand of its own");
    assert!(!m.busy(Item::Pill(PillItem::Clock)));
    let apps = pill_rect(&g, PillItem::Apps);
    m.update(Msg::EditMove(apps.center().0, apps.center().1), at(30));
    let order = m.shown_pill_items();
    assert_eq!(order.first(), Some(&PillItem::Dash(0)), "the tab takes the slot under the pointer");
    assert_eq!(m.chips_on(0), chips, "with its chips in their order inside it");
    m.update(Msg::EditDrop, at(40));
    assert!(m.shown_items(Zone::Island).iter().all(|i| !i.pill().is_some_and(|p| p.chip())), "a chip is never a tab of its own");
}

#[test]
fn a_chip_from_the_palette_joins_the_status_tab_at_the_pointer_and_never_leaves_it() {
    let mut m = island_ready();
    edit(&mut m, 10);
    m.drag.pills.set_on(PillItem::Wifi, false);
    settle(&mut m, 400);
    let g = geom(&mut m);
    let chip = g.pal_rect(Item::Pill(PillItem::Wifi));
    m.update(Msg::EditGrab(chip.center().0, chip.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Wifi)), "a chip on its own is picked up on its own");
    let chips = m.chips_on(0);
    let first = pill_rect(&g, chips[0]);
    m.update(Msg::EditMove(first.x + 1.0, first.center().1), at(30));
    settle(&mut m, 400);
    assert!(m.drag.pills.is_on(PillItem::Wifi));
    let own_order = m.chips_on(0);
    assert!(own_order.contains(&PillItem::Wifi), "it joins the tab whose dashboard holds its quick action: {own_order:?}");
    assert_eq!(own_order.len(), chips.len() + 1);
    let bell = pill_rect(&g, PillItem::Bell);
    m.update(Msg::EditMove(bell.x + bell.w + 1.0, bell.center().1), at(40));
    let order = m.shown_pill_items();
    assert_eq!(m.chips_on(0), own_order, "pulled past the bell it stays put inside the tab: the tabs reorder, not the things inside one, so the pointer picks no slot");
    assert_eq!(order.last(), Some(&PillItem::Bell), "and never becomes a tab of its own");
    let apps = pill_rect(&g, PillItem::Apps);
    m.update(Msg::EditMove(apps.x + 1.0, apps.center().1), at(50));
    let order = m.shown_pill_items();
    assert_eq!(m.chips_on(0), own_order, "pulled past apps it stays put inside the tab");
    assert_eq!(order.first(), Some(&PillItem::Apps));
    m.update(Msg::EditDrop, at(60));
    assert!(m.drag.pills.is_on(PillItem::Wifi));
}

#[test]
fn apps_and_bell_move_like_any_other_tab() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let apps = pill_rect(&g, PillItem::Apps);
    let bell = pill_rect(&g, PillItem::Bell);
    m.update(Msg::EditGrab(apps.center().0, apps.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Apps)));
    m.update(Msg::EditMove(bell.x + bell.w + 1.0, bell.center().1), at(30));
    m.update(Msg::EditDrop, at(40));
    assert_eq!(m.shown_pill_items().last(), Some(&PillItem::Apps), "apps can sit at the right end");
    assert!(m.drag.live);
    let g = geom(&mut m);
    let bell = pill_rect(&g, PillItem::Bell);
    let first = pill_rect(&g, m.shown_pill_items()[0]);
    m.update(Msg::EditGrab(bell.center().0, bell.center().1), at(50));
    m.update(Msg::EditMove(first.x + 1.0, first.center().1), at(60));
    m.update(Msg::EditDrop, at(70));
    assert_eq!(m.shown_pill_items().first(), Some(&PillItem::Bell), "and the bell at the left");
}

#[test]
fn a_bell_put_away_in_the_palette_comes_back_where_it_is_dropped() {
    let mut m = island_ready();
    edit(&mut m, 10);
    m.drag.pills.set_on(PillItem::Bell, false);
    settle(&mut m, 400);
    assert!(m.hidden_pill_items().contains(&PillItem::Bell));
    let g = geom(&mut m);
    let chip = g.pal_rect(Item::Pill(PillItem::Bell));
    m.update(Msg::EditGrab(chip.center().0, chip.center().1), at(50));
    let head = pill_rect(&g, m.shown_pill_items()[1]);
    m.update(Msg::EditMove(head.center().0, head.center().1), at(60));
    m.update(Msg::EditDrop, at(70));
    settle(&mut m, 400);
    assert_eq!(m.shown_pill_items().get(1), Some(&PillItem::Bell), "the bell lands in the slot it was dropped on");
}

#[test]
fn the_clock_is_put_away_and_brought_back_like_every_other_tab() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let r = pill_rect(&g, PillItem::Clock);
    m.update(Msg::EditGrab(r.center().0, r.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Clock)), "it picks up like any other tab");
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    m.update(Msg::EditDrop, at(40));
    settle(&mut m, 800);
    assert!(!m.drag.pills.is_on(PillItem::Clock), "it goes into the palette: it opens nothing, so nothing is lost with it away");
    assert!(m.palette_items().contains(&Item::Pill(PillItem::Clock)));

    let g = geom(&mut m);
    let cell = g.pal_rect(Item::Pill(PillItem::Clock));
    m.update(Msg::EditGrab(cell.center().0, cell.center().1), at(50));
    let slot = pill_rect(&g, PillItem::Dash(0));
    m.update(Msg::EditMove(slot.center().0, slot.center().1), at(60));
    m.update(Msg::EditDrop, at(70));
    settle(&mut m, 800);
    assert!(m.drag.pills.is_on(PillItem::Clock), "and comes back out of it");
}

#[test]
fn a_hovered_item_lifts_only_while_edit_mode_is_live_and_nothing_is_held() {
    let mut m = ready();
    let first = m.shown_tiles()[0];
    m.update(Msg::HoverItem(Item::Tile(first), true), at(10));
    settle(&mut m, 300);
    assert_eq!(m.cue(Item::Tile(first)), 0.0, "there is no cue outside edit mode");
    edit(&mut m, 400);
    let g = geom(&mut m);
    m.update(Msg::HoverItem(Item::Tile(first), true), at(500));
    settle(&mut m, 900);
    assert!(m.cue(Item::Tile(first)) > 0.0, "in edit mode the hovered item wears the lift look");
    let second = m.shown_tiles()[1];
    assert_eq!(m.cue(Item::Tile(second)), 0.0, "and its neighbour does not");
    let start = tile_rect(&g, first);
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(950));
    settle(&mut m, 1400);
    assert_eq!(m.cue(Item::Tile(second)), 0.0);
    m.update(Msg::EditDrop, at(1500));
}

const GAP_MID: f32 = CARD_X + PANEL_W + 5.0;

#[test]
fn the_morph_runs_from_the_full_form_in_the_card_to_the_icon_inside_the_palette() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let item = Item::Block(g.blocks[0].0);
    let y = g.blocks[0].1.center().1;
    assert_eq!(m.morph_at(item, CARD_X + 40.0, y), 0.0, "deep inside the card it is the full form");
    assert_eq!(m.morph_at(item, PALETTE_X + 40.0, y), 1.0, "a few px inside the palette it is the icon");
    let mut last = 0.0;
    for step in 0..=140 {
        let x = CARD_X + 200.0 + step as f32;
        let f = m.morph_at(item, x, y);
        assert!(f >= last - 1e-6, "the morph backed up at x={x}: {last} then {f}");
        assert!((0.0..=1.0).contains(&f));
        last = f;
    }
    assert_eq!(last, 1.0);
    assert!(m.morph_at(item, GAP_MID, y) > 0.4 && m.morph_at(item, GAP_MID, y) < 0.6, "the gap centre is the half-way form");
}

#[test]
fn the_island_morph_runs_downwards_from_the_pill_to_the_palette() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let item = Item::Pill(PillItem::Wifi);
    let x = pill_rect(&g, PillItem::Wifi).center().0;
    assert_eq!(m.morph_at(item, x, PILL_TOP), 0.0, "on the island it is the full form");
    assert_eq!(m.morph_at(item, x, CARD_TOP + 40.0), 1.0, "below the card top it is the icon");
    let mut last = 0.0;
    for step in 0..=80 {
        let y = PILL_TOP + step as f32;
        let f = m.morph_at(item, x, y);
        assert!(f >= last - 1e-6, "the island morph backed up at y={y}");
        last = f;
    }
    assert_eq!(last, 1.0);
}

#[test]
fn a_release_in_the_gap_resolves_to_whichever_side_the_pointer_is_on() {
    for (x, hidden) in [(GAP_MID - 4.0, false), (GAP_MID + 4.0, true)] {
        let mut m = ready();
        edit(&mut m, 10);
        let g = geom(&mut m);
        let victim = g.blocks[0].0;
        let body = g.blocks[0].1;
        m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
        m.update(Msg::EditMove(x, body.center().1), at(30));
        m.update(Msg::EditDrop, at(40));
        assert_eq!(!m.drag.boards.get(0).is_on(victim), hidden, "released at {x}, the block should be hidden = {hidden}");
    }
}

#[test]
fn a_block_dropped_in_the_palette_takes_an_icon_cell_on_the_next_geometry_push() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = g.blocks[1].0;
    let body = g.blocks[1].1;
    assert_eq!(g.pal_rect(Item::Block(victim)), Rect::default(), "a shown block has no palette cell");
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    m.update(Msg::EditDrop, at(40));
    let g = geom(&mut m);
    let cell = g.pal_rect(Item::Block(victim));
    assert_eq!((cell.w, cell.h), g.pal_cell, "it becomes one uniform icon cell, not a row");
    assert!(g.palette.has(cell.center().0, cell.center().1), "and the cell sits inside the palette");
    assert!(m.palette_items().contains(&Item::Block(victim)));
}

#[test]
fn an_island_item_dropped_in_the_palette_takes_the_same_icon_cell_as_a_tile() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = PillItem::Apps;
    let start = pill_rect(&g, victim);
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(20));
    m.update(Msg::EditMove(start.center().0, CARD_TOP + 80.0), at(30));
    m.update(Msg::EditDrop, at(40));
    let g = geom(&mut m);
    let cell = g.pal_rect(Item::Pill(victim));
    assert_eq!((cell.w, cell.h), g.pal_cell, "one palette holds one kind of thing");
    let spare = m.hidden_tiles().first().copied().expect("a hidden tile to compare with");
    assert_eq!((cell.w, cell.h), (g.pal_rect(Item::Tile(spare)).w, g.pal_rect(Item::Tile(spare)).h));
}

#[test]
fn an_icon_dragged_back_into_the_stack_restores_the_block_at_the_pointer_slot() {
    let mut m = ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = g.blocks[1].0;
    let body = g.blocks[1].1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    m.update(Msg::EditDrop, at(40));
    settle(&mut m, 400);

    let g = geom(&mut m);
    let icon = g.pal_rect(Item::Block(victim));
    m.update(Msg::EditGrab(icon.center().0, icon.center().1), at(50));
    assert_eq!(m.held(), Some(Item::Block(victim)));
    assert_eq!(m.morph(), 1.0, "an icon starts the drag as an icon");
    let head = g.blocks[0].1;
    m.update(Msg::EditMove(head.center().0, head.y + 2.0), at(60));
    assert!(m.drag.boards.get(0).is_on(victim), "crossing back into the card restores it");
    settle(&mut m, 500);
    assert_eq!(m.shown_blocks().first(), Some(&victim), "in the slot the pointer is over");
    assert_eq!(m.morph(), 0.0, "and it is the full block again");
    m.update(Msg::EditDrop, at(70));
}

#[test]
fn the_morph_reverses_mid_flight_without_a_jump() {
    let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(1.0) }, at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::Audio(audio::Audio { volume: 40, ..Default::default() }), at(0));
    settle(&mut m, 400);
    m.update(Msg::GridEdit(true), at(400));
    settle(&mut m, 1200);
    let g = geom(&mut m);
    let body = g.blocks[0].1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(1200));
    assert_eq!(m.morph(), 0.0);
    let mut t = 1200;
    m.update(Msg::EditMove(PALETTE_X + 40.0, body.center().1), at(t));
    let mut rising = Vec::new();
    for _ in 0..5 {
        t += 16;
        m.update(Msg::Tick, at(t));
        geom(&mut m);
        rising.push(m.morph());
    }
    let caught = *rising.last().unwrap();
    assert!(caught > 0.0 && caught < 1.0, "caught the morph mid-flight at {caught}");
    assert!(rising.windows(2).all(|w| w[1] >= w[0]), "it only grew on the way out: {rising:?}");

    m.update(Msg::EditMove(CARD_X + 40.0, body.center().1), at(t));
    assert_eq!(m.morph(), caught, "flipping the target never jumps the value");
    let mut last = caught;
    for _ in 0..5 {
        t += 16;
        m.update(Msg::Tick, at(t));
        geom(&mut m);
        let now = m.morph();
        assert!(now <= last + 1e-6, "it runs back from where it got to: {last} then {now}");
        assert!((now - last).abs() < 0.5, "and never in one jump");
        last = now;
    }
    assert!(last < caught, "the reverse made progress");
    m.update(Msg::EditDrop, at(t));
}

#[test]
fn closing_the_panel_takes_the_palette_with_it_in_one_motion() {
    let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(1.0) }, at(0));
    m.update(Msg::Start, at(0));
    settle(&mut m, 400);
    m.update(Msg::TogglePanel, at(400));
    settle(&mut m, 1200);
    m.update(Msg::GridEdit(true), at(1200));
    settle(&mut m, 2000);
    assert!(m.drag.live);
    assert_eq!(m.palette_k(), 1.0);

    m.update(Msg::Ipc(Command::Close), at(2000));
    assert!(!m.drag.live, "the close leaves edit mode");
    let mut panel = m.nav.panel.k();
    assert_eq!(panel, 1.0, "the pair has not jumped anywhere yet");
    let mut t = 2000;
    let mut fell = 0;
    for _ in 0..24 {
        t += 16;
        m.update(Msg::Tick, at(t));
        let now = m.nav.panel.k();
        if now >= panel && panel > 0.0 {
            continue;
        }
        if panel > 0.0 {
            fell += 1;
        }
        assert!(now <= panel, "the panel alpha only falls: {panel} then {now}");
        if now > 0.0 {
            assert_eq!(m.palette_k(), 1.0, "the palette holds its place and fades with the card, it never slides out on its own");
        }
        panel = now;
    }
    assert!(fell > 2, "the close is a fade over several frames, not a pop");
    settle(&mut m, 3000);
    assert_eq!(m.palette_k(), 0.0, "once the panel is gone the pair is back to a lone centred card");
    assert!(!m.drag.live);
    assert!(!m.nav.is_open());

    m.update(Msg::TogglePanel, at(3100));
    assert_eq!(m.palette_k(), 0.0, "reopening starts with edit mode off and the card centred");
    assert!(!m.drag.live);
}

#[test]
fn the_long_press_is_a_gesture_so_it_keeps_its_own_clock_at_every_animation_scale() {
    for scale in [0.0, 1.0, 20.0] {
        let mut m = Model::new(Features { night: true, screenshot: true, pick: true, emoji: true, wallpapers: true, ..scaled(scale) }, at(0));
        m.update(Msg::Start, at(0));
        settle(&mut m, 400);
        m.update(Msg::TogglePanel, at(400));
        settle(&mut m, 1200);
        let g = geom(&mut m);
        let (x, y) = (g.grid.0 + g.cells[0].center().0, g.grid.1 + g.cells[0].center().1);

        let fx = m.update(Msg::PressHold(x, y), at(1200));
        let armed = fx
            .iter()
            .find_map(|e| if let Effect::Timer { after, msg: Msg::PressHeld(t) } = e { Some((*after, *t)) } else { None })
            .expect("the press arms a hold timer");
        assert_eq!(armed.0, Duration::from_millis(crate::model::HOLD_MS), "at scale {scale} the hold is still half a second");

        m.update(Msg::PressEnded, at(1300));
        m.update(Msg::PressHeld(armed.1), at(1700));
        assert!(!m.drag.live, "at scale {scale} a press released after 100 ms is a click, not an edit");
        assert_eq!(m.held(), None);

        let fx = m.update(Msg::PressHold(x, y), at(2000));
        let token = fx.iter().find_map(|e| if let Effect::Timer { msg: Msg::PressHeld(t), .. } = e { Some(*t) } else { None }).unwrap();
        m.update(Msg::PressHeld(token), at(2500));
        assert!(m.drag.live, "at scale {scale} half a second of stillness enters edit mode");
        assert_eq!(m.held(), Some(Item::Tile(m.shown_tiles()[0])), "with the tile under the press held and nothing moved");
        assert_eq!(m.morph(), 0.0, "and no morph, because the pointer has not gone anywhere");
    }
}

#[test]
fn the_palette_lists_the_island_then_the_widgets_then_the_quick_actions() {
    let mut m = island_ready();
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim_block = g.blocks[1].0;
    let body = g.blocks[1].1;
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    m.update(Msg::EditDrop, at(40));
    let start = pill_rect(&geom(&mut m), PillItem::Apps);
    m.update(Msg::EditGrab(start.center().0, start.center().1), at(50));
    m.update(Msg::EditMove(start.center().0, CARD_TOP + 80.0), at(60));
    m.update(Msg::EditDrop, at(70));
    settle(&mut m, 500);

    let sections = m.palette_sections();
    let named = |want: &str| sections.iter().find(|(name, _)| *name == want).map(|(_, items)| items.clone()).expect("every native section is named");
    let (island, widgets, quick) = (named("Island"), named("Widgets"), named("Quick actions"));
    assert_eq!(
        sections.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        ["Island", "Widgets", "Quick actions"],
        "no section of pre-made dashboards waits to be inserted (\"why we have premade dashboards to insert? wtf? ... remove that no one asked for that\")"
    );
    assert!(island.iter().all(|i| matches!(i, Item::Pill(_))), "the island section holds island items only");
    assert!(widgets.iter().all(|i| matches!(i, Item::Block(_))), "the widgets section holds blocks only");
    assert!(quick.iter().all(|i| matches!(i, Item::Tile(_))), "the quick actions section holds tiles only");
    assert!(island.contains(&Item::Pill(PillItem::Apps)));
    assert!(widgets.contains(&Item::Block(victim_block)));
    assert!(!quick.is_empty(), "this machine starts with spare tiles");
    assert_eq!(m.palette_items(), [island.clone(), widgets.clone(), quick.clone()].concat(), "the palette reads island, widgets, quick actions");

    let g = geom(&mut m);
    let top = g.pal_rect(Item::Pill(PillItem::Apps));
    let mid = g.pal_rect(Item::Block(victim_block));
    assert!(top.y < mid.y, "the island section sits above the widgets one");
    assert!(mid.y < g.pal_rect(m.palette_items().last().copied().unwrap()).y, "and the widgets above the quick actions");
    for item in m.palette_items() {
        let r = g.pal_rect(item);
        assert_eq!((r.w, r.h), g.pal_cell, "every section uses the same icon cell");
    }
}

const MEDIA_H: f32 = 82.0;
const TILES_H: f32 = 90.0;
const WIDE_ITEM_W: f32 = 76.0;

fn body_h(b: Block) -> f32 {
    match b {
        Block::Tiles => TILES_H,
        Block::Media => MEDIA_H,
        _ => ROW_H,
    }
}

fn item_w(i: PillItem) -> f32 {
    if i == PillItem::Clock {
        WIDE_ITEM_W
    } else {
        ITEM_W
    }
}

fn chip_rects(m: &Model) -> Island {
    island_rects(m, item_w, BLOCK_GAP)
}

fn varied_geom(m: &mut Model) -> Geom {
    let shown_blocks = m.shown_blocks();
    let cells: Vec<(f32, f32)> = shown_blocks.iter().enumerate().map(|(i, b)| (if i == 0 { 0.0 } else { BLOCK_GAP }, body_h(*b))).collect();
    let top = CARD_TOP + PAD;
    let rects: Vec<(Block, Rect)> = shown_blocks
        .iter()
        .zip(crate::blocks::stack(&cells))
        .map(|(b, s)| (*b, Rect { x: CARD_X + PAD, y: top + s.y, w: 276.0, h: s.h }))
        .collect();
    let grid = (CARD_X + PAD, rects.iter().find(|(b, _)| *b == Block::Tiles).map(|(_, r)| r.y).unwrap_or(0.0));
    let shown = m.shown_tiles();
    let cols = m.tile_columns();
    let cells_grid = tiles::cells(shown.len(), cols, TILE_CELL, 4.0, TILE_H);
    let tile_rects: Vec<(Tile, Rect)> = shown.iter().zip(&cells_grid).map(|(t, c)| (*t, Rect { x: grid.0 + c.x, y: grid.1 + c.y, w: c.w, h: c.h })).collect();
    let (chips, worn) = chip_rects(m);
    let forms: Vec<(Item, (f32, f32))> = Item::all()
        .into_iter()
        .map(|item| {
            let size = match item {
                Item::Tile(t) => tile_rects.iter().find(|(x, _)| *x == t).map(|(_, r)| (r.w, r.h)).unwrap_or((TILE_CELL, TILE_H)),
                Item::Block(b) => rects.iter().find(|(x, _)| *x == b).map(|(_, r)| (r.w, r.h)).unwrap_or((276.0, body_h(b))),
                Item::Pill(i) => chips.iter().map(|(x, r)| (*x, *r)).chain(worn.iter().map(|(_, x, r)| (*x, *r))).find(|(x, _)| *x == i).map(|(_, r)| (r.w, r.h)).unwrap_or((item_w(i), PILL_H)),
            };
            (item, size)
        })
        .collect();
    let g = Geom {
        card: Rect { x: CARD_X, y: CARD_TOP, w: PANEL_W, h: crate::blocks::span(&cells) + 2.0 * PAD },
        palette: Rect { x: PALETTE_X, y: CARD_TOP, w: PALETTE_W, h: 400.0 },
        grid,
        tiles: tile_rects,
        cells: cells_grid,
        blocks: rects,
        pal: pal_slots(m),
        pal_cell: (CELL, CELL),
        forms,
        pill: chips,
        chips: worn,
        board: m.board(),
    };
    m.set_geom(g.clone());
    g
}

fn playing(a: f32) -> Model {
    let mut m = ready_scaled(a);
    m.update(
        Msg::Media(media::Media {
            players: vec![media::Player {
                bus: "a".into(),
                identity: "a".into(),
                title: "One".into(),
                playing: true,
                can_seek: true,
                track: "/t".into(),
                length: Duration::from_secs(200),
                ..Default::default()
            }],
        }),
        at(5),
    );
    m.update(Msg::Notif(notify::Notifications { available: true, ..Default::default() }), at(5));
    settle(&mut m, 300);
    m
}

fn drawn_y(m: &Model, b: Block) -> f32 {
    m.offset(Item::Block(b)).1 + m.rect_of(Item::Block(b)).y
}

fn drawn_x(m: &Model, i: PillItem) -> f32 {
    m.offset(Item::Pill(i)).0 + m.rect_of(Item::Pill(i)).x
}

fn run(m: &mut Model, ms: u64, steps: u64, read: impl Fn(&Model) -> Vec<f32>) -> Vec<Vec<f32>> {
    (0..steps)
        .map(|i| {
            m.update(Msg::Tick, at(ms + i * 10));
            varied_geom(m);
            read(m)
        })
        .collect()
}

fn swap_blocks(m: &mut Model, a: Block, b: Block, ms: u64) {
    let g = varied_geom(m);
    let from = g.blocks.iter().find(|(x, _)| *x == a).expect("a shown block").1;
    let onto = g.blocks.iter().find(|(x, _)| *x == b).expect("a shown block").1;
    m.update(Msg::EditGrab(from.center().0, from.center().1), at(ms));
    varied_geom(m);
    m.update(Msg::EditMove(from.center().0, onto.center().1), at(ms + 10));
    varied_geom(m);
    m.update(Msg::EditDrop, at(ms + 20));
    varied_geom(m);
}

#[test]
fn swapping_a_short_block_with_a_tall_one_lands_on_the_rect_the_fresh_geometry_reports() {
    let mut m = playing(1.0);
    edit(&mut m, 400);
    let before = varied_geom(&mut m);
    let tall = before.blocks.iter().find(|(b, _)| *b == Block::Media).expect("the media block").1;
    let short = before.blocks.iter().find(|(b, _)| *b == Block::Volume).expect("the volume block").1;
    assert!((tall.h - short.h).abs() > 40.0, "the two blocks differ in height: {} and {}", tall.h, short.h);

    swap_blocks(&mut m, Block::Media, Block::Volume, 410);
    assert_eq!(m.shown_blocks().first(), Some(&Block::Media), "the tall block took the short one's place");
    let vals = run(&mut m, 440, 200, |m| m.shown_blocks().iter().map(|b| drawn_y(m, *b)).collect());
    assert!(m.settling().is_none(), "the settle finished inside the sample");

    let g = varied_geom(&mut m);
    for (b, r) in &g.blocks {
        assert!((drawn_y(&m, *b) - r.y).abs() < 0.5, "{} rests at {} while the geometry reports {}", b.name(), drawn_y(&m, *b), r.y);
    }
    assert_eq!(vals.last().expect("a sample").len(), g.blocks.len());
}

#[test]
fn a_block_swap_settles_without_a_jump_at_the_end_of_the_animation() {
    let mut m = playing(1.0);
    edit(&mut m, 400);
    varied_geom(&mut m);
    swap_blocks(&mut m, Block::Media, Block::Volume, 410);
    let vals = run(&mut m, 440, 200, |m| m.shown_blocks().iter().map(|b| drawn_y(m, *b)).collect());
    let order = m.shown_blocks();
    let ends: Vec<f32> = order.iter().map(|b| drawn_y(&m, *b)).collect();
    for (frame, pair) in vals.windows(2).enumerate() {
        for (i, b) in order.iter().enumerate() {
            let (was, now) = (pair[0][i], pair[1][i]);
            let left = (ends[i] - was).abs();
            assert!(
                (now - was).abs() <= left + 0.5,
                "{} jumped {} px at frame {frame} with only {left} px left to go",
                b.name(),
                (now - was).abs()
            );
        }
    }
}

#[test]
fn swapping_two_island_tabs_of_different_widths_lands_on_the_rect_the_geometry_reports() {
    let mut m = playing(1.0);
    edit(&mut m, 400);
    let g = varied_geom(&mut m);
    let wide = g.pill.iter().find(|(i, _)| *i == PillItem::Clock).expect("the clock tab").1;
    let narrow = g.pill.iter().find(|(i, _)| *i == PillItem::Bell).expect("the bell tab").1;
    assert!((wide.w - narrow.w).abs() > 20.0, "the two tabs differ in width: {} and {}", wide.w, narrow.w);

    m.update(Msg::EditGrab(narrow.center().0, narrow.center().1), at(410));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Bell)), "the narrow tab is the one in hand");
    varied_geom(&mut m);
    m.update(Msg::EditMove(wide.center().0, wide.center().1), at(420));
    varied_geom(&mut m);
    m.update(Msg::EditDrop, at(430));
    varied_geom(&mut m);
    let order = m.shown_pill_items();
    assert!(
        order.iter().position(|i| *i == PillItem::Bell) < order.iter().position(|i| *i == PillItem::Clock),
        "the narrow tab took the wide one's place: {order:?}"
    );
    let vals = run(&mut m, 440, 200, |m| m.shown_pill_items().iter().map(|i| drawn_x(m, *i)).collect());
    assert!(m.settling().is_none(), "the settle finished inside the sample");

    let g = varied_geom(&mut m);
    for (i, r) in &g.pill {
        assert!((drawn_x(&m, *i) - r.x).abs() < 0.5, "{i:?} rests at {} while the geometry reports {}", drawn_x(&m, *i), r.x);
    }
    let ends: Vec<f32> = m.shown_pill_items().iter().map(|i| drawn_x(&m, *i)).collect();
    for (frame, pair) in vals.windows(2).enumerate() {
        for (k, i) in m.shown_pill_items().iter().enumerate() {
            let (was, now) = (pair[0][k], pair[1][k]);
            let left = (ends[k] - was).abs();
            assert!((now - was).abs() <= left + 0.5, "{i:?} jumped {} px at frame {frame} with only {left} px left", (now - was).abs());
        }
    }
}

#[test]
fn a_block_dropped_on_the_palette_stays_in_the_stack_while_it_fades_so_the_blocks_below_slide_not_snap() {
    let mut m = ready_scaled(1.0);
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = g.blocks[1].0;
    let body = g.blocks[1].1;
    let before = m.shown_blocks();
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    m.update(Msg::EditDrop, at(40));
    m.update(Msg::Tick, at(56));
    assert_eq!(m.shown_blocks(), before, "the moment after the drop the stack still holds the leaving block in its place");
    let k = m.presences.k(block_key(0, victim));
    assert!(k > 0.0 && k < 1.0, "the block is leaving, not gone: k = {k}");
    let mut last = k;
    for t in (72..600).step_by(16) {
        m.update(Msg::Tick, at(t));
        let now = m.presences.k(block_key(0, victim));
        assert!(now <= last, "the leave never reverses: {now} after {last}");
        last = now;
    }
    assert_eq!(last, 0.0, "it settles at zero");
    assert!(!m.shown_blocks().contains(&victim), "only then does it leave the stack");
    assert_eq!(m.shown_blocks().len(), before.len() - 1);
}

#[test]
fn a_tile_dropped_on_the_palette_keeps_its_cell_while_it_fades() {
    let mut m = ready_scaled(1.0);
    edit(&mut m, 10);
    let g = geom(&mut m);
    let (victim, cell) = g.tiles[1];
    let before = m.shown_tiles();
    m.update(Msg::EditGrab(cell.center().0, cell.center().1), at(20));
    m.update(Msg::EditMove(PALETTE_X + 40.0, CARD_TOP + 60.0), at(30));
    m.update(Msg::EditDrop, at(40));
    m.update(Msg::Tick, at(56));
    assert!(!m.tiles.is_on(victim));
    assert_eq!(m.shown_tiles(), before, "a leaving tile keeps its cell until it has faded");
    settle(&mut m, 900);
    assert!(!m.shown_tiles().contains(&victim));
}

#[test]
fn a_wide_tile_carried_onto_a_narrow_slot_narrows_its_form_over_frames_never_in_one() {
    let mut m = ready_scaled(1.0);
    m.air.available = true;
    for t in [Tile::Air, Tile::Settings, Tile::Files, Tile::Timer] {
        if geom(&mut m).tiles.iter().all(|(_, r)| r.w <= TILE_CELL + 1.0) {
            m.tiles.set_on(t, true);
        }
    }
    edit(&mut m, 10);
    let g = geom(&mut m);
    let (wide, wide_rect) = g.tiles.iter().find(|(_, r)| r.w > TILE_CELL + 1.0).map(|(t, r)| (*t, *r)).expect("the first row carries one wide tile");
    let (_, narrow_rect) = g.tiles.iter().find(|(t, r)| *t != wide && r.w < wide_rect.w).map(|(t, r)| (*t, *r)).expect("a narrow slot");
    m.update(Msg::EditGrab(wide_rect.center().0, wide_rect.center().1), at(20));
    settle(&mut m, 300);
    assert_eq!(m.held_size().0, wide_rect.w, "the lifted form is exactly the tile it came from");
    m.update(Msg::EditMove(narrow_rect.center().0, narrow_rect.center().1), at(320));
    let g = geom(&mut m);
    let target = g.forms.iter().find(|(i, _)| *i == Item::Tile(wide)).map(|(_, s)| s.0).expect("the held tile has a form");
    assert!(target < wide_rect.w, "its resting form is now one cell wide: {target} < {}", wide_rect.w);
    let mut prev = m.held_size().0;
    let mut ms = 320;
    let mut frames = 0;
    while (m.held_size().0 - target).abs() > 0.01 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        let now = m.held_size().0;
        assert!(now <= prev + 1e-3, "the form only narrows: {now} after {prev}");
        assert!(prev - now < (wide_rect.w - target) / 2.0, "never half the way in one frame: {prev} -> {now}");
        prev = now;
        frames += 1;
        assert!(frames < 400, "the form never settled on its slot");
    }
    assert!(frames > 3, "narrowing takes several frames, not one");
}

#[test]
fn tapping_another_island_tab_ends_the_layout_edit_and_its_palette() {
    let mut m = ready_scaled(1.0);
    edit(&mut m, 10);
    assert!(m.drag.live);
    let fx = m.update(Msg::OpenNotif, at(500));
    assert!(!m.drag.live, "an island tab leaves the editor like a page change does");
    edit(&mut m, 600);
    m.update(Msg::ToggleCal, at(1000));
    assert!(!m.drag.live, "the calendar tab goes through the same door");
    assert!(m.nav.showing(Page::Cal));
    edit(&mut m, 1100);
    m.update(Msg::OpenNotif, at(1500));
    assert!(!m.drag.palette.target(), "the palette is on its way out");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(_, _, _))), "the layout is saved on the way out");
    assert!(m.nav.showing(Page::Notif));
}

#[test]
fn a_widget_takes_the_slot_whose_landing_is_nearest_so_a_tall_one_never_has_to_pass_above_where_it_will_sit() {
    let mut m = playing(1.0);
    edit(&mut m, 400);
    swap_blocks(&mut m, Block::Media, Block::Tiles, 400);
    settle(&mut m, 900);
    let g = varied_geom(&mut m);
    let tiles = g.blocks.iter().find(|(b, _)| *b == Block::Tiles).expect("the tiles block").1;
    let above = g.blocks.iter().position(|(b, _)| *b == Block::Tiles).and_then(|i| g.blocks.get(i - 1)).expect("a block above the tiles").1;
    assert!(tiles.h > above.h + 20.0, "the tiles block is the taller one");
    let media = above;
    let (x, y0) = tiles.center();
    m.update(Msg::EditGrab(x, y0), at(410));
    varied_geom(&mut m);
    let before = m.shown_blocks();
    let mut y = y0;
    let mut swapped_at = None;
    while y > media.y - 40.0 {
        y -= 1.0;
        m.update(Msg::EditMove(x, y), at(420));
        varied_geom(&mut m);
        if m.shown_blocks() != before {
            swapped_at = Some(y);
            break;
        }
    }
    let y = swapped_at.expect("the tall block moved above the mic row");
    let (_, _, ghost_top) = m.ghost().expect("in hand");
    assert!(ghost_top >= media.y - 1.0, "the swap came while the block was still below where it lands ({ghost_top} vs {}), not after it was dragged above it", media.y);
    let (ghost_centre, own, landing) = (ghost_top + tiles.h / 2.0, tiles.center().1, media.y + tiles.h / 2.0);
    assert!((ghost_centre - landing).abs() <= (ghost_centre - own).abs() + 1.0, "it moved once its centre was nearer the new slot than its old one: pointer {y}");
    m.update(Msg::EditDrop, at(430));
    settle(&mut m, 900);
    let was = before.iter().position(|b| *b == Block::Tiles).expect("tiles were shown");
    assert_eq!(m.shown_blocks().iter().position(|b| *b == Block::Tiles), Some(was - 1), "one slot up");
}

#[test]
fn the_slot_outline_is_there_the_moment_something_is_lifted_and_fades_out_after_it_lands() {
    let mut m = playing(1.0);
    edit(&mut m, 10);
    let g = geom(&mut m);
    let victim = g.blocks[1].0;
    let body = g.blocks[1].1;
    let item = Item::Block(victim);
    assert_eq!(m.outline_k(item), 0.0);
    m.update(Msg::EditGrab(body.center().0, body.center().1), at(20));
    assert_eq!(m.outline_k(item), 1.0, "no fade in: the outline is simply there");
    m.update(Msg::EditMove(body.center().0, body.center().1 + 4.0), at(30));
    m.update(Msg::EditDrop, at(40));
    let mut ms = 40;
    while m.settling().is_some() {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        geom(&mut m);
        assert_eq!(m.outline_k(item), 1.0, "the outline stays while the ghost settles");
    }
    let mut last = m.outline_k(item);
    assert!(last > 0.0, "it does not vanish with the ghost");
    let mut steps = 0;
    while m.outline_k(item) > 0.0 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        let k = m.outline_k(item);
        assert!(k <= last, "the outline only fades out: {k} after {last}");
        assert!(k == 0.0 || m.animating(), "the fade is stepped by the one tick path");
        last = k;
        steps += 1;
        assert!(steps < 100, "the fade ends");
    }
    assert!(steps >= 3, "it fades over several frames, not in one: {steps}");
    assert_eq!(m.outline_k(Item::Block(g.blocks[0].0)), 0.0, "only the landed slot was outlined");
}

#[test]
fn an_item_with_nothing_to_show_keeps_its_place_in_the_editor_and_only_leaves_the_bar() {
    let mut m = island_ready();
    settle(&mut m, 300);
    assert!(!m.pill_available(PillItem::Music), "nothing is playing");
    assert!(m.pill_supported(PillItem::Music), "yet this machine can play");
    assert!(!m.chips_on(0).contains(&PillItem::Music), "so the bar does not draw it");
    assert!(!m.shown_blocks().contains(&Block::Media), "nor the dashboard its player");

    edit(&mut m, 10);
    settle(&mut m, 300);
    assert!(m.chips_on(0).contains(&PillItem::Music), "the editor shows what it is arranging, playing or not");
    assert!(m.shown_blocks().contains(&Block::Media));
    let g = geom(&mut m);
    let r = g.rect(Item::Pill(PillItem::Music));
    assert!(r.w > 0.0, "and it has a slot to pick up");
    m.update(Msg::EditGrab(r.center().0, r.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Dash(0))), "and a press on it carries its tab, the way a press on any chip does");
    m.update(Msg::EditDrop, at(30));

    assert!(!m.pill_supported(PillItem::Bell) || m.notif.available);
    m.bat.percent = None;
    settle(&mut m, 300);
    assert!(!m.shown_pill_items().contains(&PillItem::Battery), "a machine without a battery never arranges one");
}

#[test]
fn the_tab_that_opens_the_dashboard_can_never_be_put_away() {
    let mut m = island_ready();
    edit(&mut m, 10);
    settle(&mut m, 400);
    let g = geom(&mut m);
    let r = g.rect(Item::Pill(PillItem::Dash(0)));
    m.update(Msg::EditGrab(r.center().0, r.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Dash(0))), "it still reorders like any other tab");
    let p = g.palette;
    m.update(Msg::EditMove(p.center().0, p.center().1), at(30));
    assert!(m.drag.pills.is_on(PillItem::Dash(0)), "but it never leaves the island: without it there is no way back to the editor");
    m.update(Msg::EditDrop, at(40));
    settle(&mut m, 800);
    assert!(m.drag.pills.is_on(PillItem::Dash(0)));
    assert!(m.shown_pill_items().contains(&PillItem::Dash(0)));
    assert!(!m.palette_items().contains(&Item::Pill(PillItem::Dash(0))));
}

#[test]
fn the_calendar_is_an_island_tab_that_is_arranged_like_every_other_one() {
    let mut m = island_ready();
    edit(&mut m, 10);
    m.drag.pills.set_on(PillItem::Cal, true);
    settle(&mut m, 400);
    assert!(m.shown_pill_items().contains(&PillItem::Cal), "it sits in the island");
    assert!(!PillItem::Cal.chip(), "it is a tab of its own, not a chip inside the status tab");

    let g = geom(&mut m);
    let r = g.rect(Item::Pill(PillItem::Cal));
    m.update(Msg::EditGrab(r.center().0, r.center().1), at(20));
    assert_eq!(m.held(), Some(Item::Pill(PillItem::Cal)), "it picks up like any other tab");
    let p = g.palette;
    m.update(Msg::EditMove(p.center().0, p.center().1), at(30));
    m.update(Msg::EditDrop, at(40));
    settle(&mut m, 800);
    assert!(!m.drag.pills.is_on(PillItem::Cal), "and it can be put away");
    assert!(m.palette_items().contains(&Item::Pill(PillItem::Cal)), "into the same palette that holds the others");

    let g = geom(&mut m);
    let cell = g.pal_rect(Item::Pill(PillItem::Cal));
    m.update(Msg::EditGrab(cell.center().0, cell.center().1), at(50));
    let slot = pill_rect(&g, PillItem::Clock);
    m.update(Msg::EditMove(slot.center().0, slot.center().1), at(60));
    m.update(Msg::EditDrop, at(70));
    settle(&mut m, 800);
    assert!(m.drag.pills.is_on(PillItem::Cal), "and dragged back out of it");
}

#[test]
fn every_edge_of_a_tile_that_changes_slot_and_span_together_moves_on_one_curve() {
    let mut m = ready_scaled(1.0);
    let seven = [Tile::Wifi, Tile::Shot, Tile::Files, Tile::Power, Tile::Night, Tile::Timer, Tile::Settings];
    for t in Tile::NATIVE {
        m.tiles.set_on(t, seven.contains(&t));
    }
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 1500);
    assert_eq!(m.shown_tiles().len(), 7, "seven tiles: one of them spans two cells");
    let mut ms = 2000u64;
    m.update(Msg::GridEdit(true), at(ms));
    settle(&mut m, 1500);
    ms += 1500;
    let g = geom(&mut m);
    let wide = g.cells.iter().map(|c| c.w).fold(0.0, f32::max);
    let wifi = tile_rect(&g, Tile::Wifi);
    assert_eq!(wifi.w, wide, "the first tile is the wide one");
    m.update(Msg::EditGrab(wifi.center().0, wifi.center().1), at(ms));
    ms += 300;
    settle_at(&mut m, &mut ms, 300);
    let slots: Vec<(f32, f32)> = g.tiles.iter().map(|(_, r)| r.center()).collect();
    let mut path = slots.clone();
    path.extend(slots.iter().rev().skip(1).copied());

    let edges = |m: &mut Model| -> Vec<(Tile, Rect, [f32; 3])> {
        let g = geom(m);
        m.shown_tiles()
            .into_iter()
            .filter(|t| !m.busy(Item::Tile(*t)))
            .map(|t| {
                let rest = tile_rect(&g, t);
                let (dx, dy) = m.offset(Item::Tile(t));
                let w = TILE_CELL + (wide - TILE_CELL) * m.tile_span_k(t);
                (t, rest, [rest.x + dx, rest.y + dy, rest.x + dx + w])
            })
            .collect()
    };
    for leg in path.windows(2) {
        let ((sx, sy), (tx, ty)) = (leg[0], leg[1]);
        for s in 1..=4 {
            let k = s as f32 / 4.0;
            m.update(Msg::EditMove(sx + (tx - sx) * k, sy + (ty - sy) * k), at(ms));
            let mut last = edges(&mut m);
            let mut trend: Vec<(Tile, [f32; 3])> = last.iter().map(|(t, _, _)| (*t, [0.0; 3])).collect();
            for _ in 0..24 {
                ms += 16;
                m.update(Msg::Tick, at(ms));
                let now = edges(&mut m);
                for (t, rest, e) in &now {
                    let Some((_, last_rest, le)) = last.iter().find(|(x, _, _)| x == t) else { continue };
                    let Some((_, dir)) = trend.iter_mut().find(|(x, _)| x == t) else { continue };
                    let retargeted = last_rest.x != rest.x || last_rest.y != rest.y || last_rest.w != rest.w;
                    for (i, name) in ["left", "top", "right"].into_iter().enumerate() {
                        let d = e[i] - le[i];
                        if retargeted {
                            dir[i] = 0.0;
                        }
                        if d.abs() < 0.01 {
                            continue;
                        }
                        assert!(dir[i] == 0.0 || dir[i].signum() == d.signum(), "{t:?}'s {name} edge turned back at {ms} ms while wifi was carried toward ({tx:.0},{ty:.0}): it moved {d:+.2} after moving the other way (drawn {e:?}, resting {rest:?})");
                        dir[i] = d.signum();
                    }
                }
                last = now;
            }
        }
    }
}

fn settle_at(m: &mut Model, ms: &mut u64, budget: u64) {
    let end = *ms + budget;
    while *ms < end {
        *ms += 16;
        m.update(Msg::Tick, at(*ms));
    }
}

#[test]
fn the_grid_shows_the_shape_a_drop_would_land_on_while_a_tile_is_carried_past_its_edge_and_back() {
    let every = [Tile::Wifi, Tile::Shot, Tile::Files, Tile::Power, Tile::Night, Tile::Timer, Tile::Settings, Tile::Pick, Tile::Emoji, Tile::Wall, Tile::Air, Tile::Dnd];
    for n in 2..=every.len() {
        carried_past_the_edge(&every[..n]);
    }
}

fn carried_past_the_edge(on: &[Tile]) {
    let mut m = ready_scaled(1.0);
    m.air.available = true;
    m.notif.available = true;
    for t in Tile::NATIVE {
        m.tiles.set_on(t, on.contains(&t));
    }
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 1500);
    let mut ms = 2000u64;
    m.update(Msg::GridEdit(true), at(ms));
    settle_at(&mut m, &mut ms, 1500);
    let g = geom(&mut m);
    assert_eq!(m.shown_tiles().len(), on.len(), "every tile asked for is on the grid");
    let wifi = tile_rect(&g, Tile::Wifi);
    m.update(Msg::EditGrab(wifi.center().0, wifi.center().1), at(ms));
    settle_at(&mut m, &mut ms, 300);
    let above = g.grid.1 - tiles::TILE_SLACK - 8.0;
    let preferred = m.settings.cfg.tile_columns;
    let mut seen = Vec::new();
    for (y, kept) in [(wifi.center().1, true), (above, false), (wifi.center().1, true), (above, false), (wifi.center().1, true)] {
        m.update(Msg::EditMove(wifi.center().0, y), at(ms));
        settle_at(&mut m, &mut ms, 200);
        seen.push((y, m.tile_columns(), tiles::columns(on.len() - usize::from(!kept), preferred)));
    }
    assert!(
        seen.iter().all(|(_, shown, lands)| shown == lands),
        "with {} tiles the grid in hand is not the grid a drop there lands on, which the user asked for (\"it is not accurate when u drag smth in, it then updates to actual correct grid afterwards\"): {seen:?}",
        on.len()
    );
}

#[test]
fn a_quick_action_carried_out_to_the_palette_leaves_exactly_the_grid_shown_while_it_was_in_hand() {
    let every = [Tile::Wifi, Tile::Shot, Tile::Files, Tile::Power, Tile::Night, Tile::Timer, Tile::Settings, Tile::Pick, Tile::Emoji, Tile::Wall, Tile::Air, Tile::Dnd];
    let picks: [fn(usize) -> usize; 3] = [|_| 0, |n| n / 2, |n| n - 1];
    for n in 2..=every.len() {
        for pick in picks {
            carried_out(&every[..n], pick);
        }
    }
}

fn carried_out(on: &[Tile], pick: fn(usize) -> usize) {
    let mut m = ready_scaled(1.0);
    m.air.available = true;
    m.notif.available = true;
    for t in Tile::NATIVE {
        m.tiles.set_on(t, on.contains(&t));
    }
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 1500);
    let mut ms = 2000u64;
    m.update(Msg::GridEdit(true), at(ms));
    frames_drawn(&mut m, &mut ms, 1500);
    let g = geom(&mut m);
    let on_card: Vec<(Tile, Rect)> = g.tiles.iter().copied().filter(|(_, r)| g.card.has(r.center().0, r.center().1) && r.center().0 < g.card.x + g.card.w - MORPH_INSET).collect();
    let (leaving, from) = on_card[pick(on_card.len())];
    m.update(Msg::EditGrab(from.center().0, from.center().1), at(ms));
    frames_drawn(&mut m, &mut ms, 300);
    assert!(m.dragging(), "{leaving:?} is picked up");
    m.update(Msg::EditMove(from.center().0, g.grid.1 - tiles::TILE_SLACK - 8.0), at(ms));
    frames_drawn(&mut m, &mut ms, 1200);
    let held = geom(&mut m).tiles;
    assert!(held.iter().all(|(t, _)| *t != leaving), "{leaving:?} is out of the grid while it is carried over the palette");
    m.update(Msg::EditDrop, at(ms));
    let end = ms + 4000;
    while m.animating() && ms < end {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        geom(&mut m);
    }
    assert!(!m.dragging(), "the drop settles");
    let landed = geom(&mut m).tiles;
    assert_eq!(held, landed, "{leaving:?} carried out of {} tiles showed one grid in hand and left another", on.len());
}

#[test]
fn a_quick_action_carried_in_from_the_palette_lands_on_exactly_the_grid_shown_while_it_was_in_hand() {
    let every = [Tile::Wifi, Tile::Shot, Tile::Files, Tile::Power, Tile::Night, Tile::Timer, Tile::Settings, Tile::Pick, Tile::Emoji, Tile::Wall, Tile::Air, Tile::Dnd];
    let slots: [fn(usize) -> usize; 3] = [|_| 0, |n| n / 2, |n| n - 1];
    for n in 5..every.len() {
        for spare in &every[n..] {
            for slot in slots {
                carried_in(&every[..n], *spare, slot);
            }
        }
    }
}

fn frames_drawn(m: &mut Model, ms: &mut u64, budget: u64) {
    let end = *ms + budget;
    while *ms < end {
        *ms += 16;
        m.update(Msg::Tick, at(*ms));
        geom(m);
    }
}

fn carried_in(on: &[Tile], spare: Tile, slot: fn(usize) -> usize) {
    let mut m = ready_scaled(1.0);
    m.air.available = true;
    m.notif.available = true;
    for t in Tile::NATIVE {
        m.tiles.set_on(t, on.contains(&t));
    }
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 1500);
    let mut ms = 2000u64;
    m.update(Msg::GridEdit(true), at(ms));
    frames_drawn(&mut m, &mut ms, 1500);
    let from = geom(&mut m).pal_rect(Item::Tile(spare));
    assert!(from.w > 0.0, "{spare:?} waits in the palette beside {} tiles", on.len());
    m.update(Msg::EditGrab(from.center().0, from.center().1), at(ms));
    frames_drawn(&mut m, &mut ms, 300);
    let g = geom(&mut m);
    let on_card: Vec<(f32, f32)> = g.cells.iter().map(|c| (g.grid.0 + c.x + c.w / 2.0, g.grid.1 + c.y + c.h / 2.0)).filter(|(x, _)| *x < g.card.x + g.card.w - MORPH_INSET).collect();
    let (x, y) = on_card[slot(on_card.len())];
    m.update(Msg::EditMove(x, y), at(ms));
    frames_drawn(&mut m, &mut ms, 800);
    let held = geom(&mut m).tiles;
    assert!(held.iter().any(|(t, _)| *t == spare), "{spare:?} is in the grid while it is carried over it");
    m.update(Msg::EditDrop, at(ms));
    let end = ms + 4000;
    while m.animating() && ms < end {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        geom(&mut m);
    }
    assert!(!m.dragging(), "the drop settles");
    let landed = geom(&mut m).tiles;
    assert_eq!(held, landed, "{spare:?} carried into {} tiles showed one grid in hand and landed on another", on.len());
}

#[test]
fn the_editor_pair_asks_for_frames_until_it_rests_on_its_target_even_when_nothing_else_moves() {
    let mut m = ready();
    edit(&mut m, 10);
    let mut ms = 400;
    while m.animating() && ms < 5000 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
    }
    assert!(!m.animating(), "the editor settles: {:?}", m.in_motion());
    m.pair_travels_to(300.0);
    m.pair_travels_to(340.0);
    assert!(m.animating(), "a pair height still on its way asks for the next frame, or it stops wherever the last frame left it");
    while m.animating() && ms < 10000 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
    }
    assert_eq!(m.pair_reached(), 340.0, "and it rests exactly on its target");
}
