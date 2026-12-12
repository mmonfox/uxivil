use super::support::*;
use super::super::*;

use crate::blocks::Block;
use crate::pill_items::PillItem;

fn opened() -> Model {
    let mut m = Model::new(Features::default(), at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::Go(Page::Tiles), at(0));
    m
}

#[test]
fn dragging_a_tile_reorders_live_and_saves_on_release() {
    let mut m = opened();
    let first = m.tiles.all().next().unwrap().0;
    let row = LayoutRow::Tile(first);
    m.update(Msg::LayoutGrab(LayoutSection::Tiles, 0.5), at(1));
    assert_eq!(m.layout_dragging(LayoutSection::Tiles), Some(row));
    let fx = m.update(Msg::LayoutCursor(LayoutSection::Tiles, 2.5), at(2));
    assert!(fx.is_empty());
    assert_eq!(m.tiles.index(first), Some(2));
    assert_eq!(m.layout_index(row), Some(2));
    let fx = m.update(Msg::LayoutDrop(LayoutSection::Tiles), at(3));
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Tiles, _, names)] if names[2] == first.name()));
    assert!(m.layout_dragging(LayoutSection::Tiles).is_none());
    for ms in (16..=1500).step_by(16) {
        m.update(Msg::Tick, at(ms));
    }
    assert!((m.layout_y(row) - 2.0).abs() < 0.01);
    assert!(!m.animating());
}

#[test]
fn a_drag_stays_inside_its_own_section() {
    let mut m = opened();
    let block = m.drag.boards.get(0).all().next().unwrap().0;
    m.update(Msg::LayoutGrab(LayoutSection::Dashboard, 0.5), at(1));
    assert_eq!(m.layout_dragging(LayoutSection::Dashboard), Some(LayoutRow::Block(block)));
    m.update(Msg::LayoutCursor(LayoutSection::Tiles, 5.5), at(2));
    assert_eq!(m.drag.boards.get(0).index(block), Some(0), "a cursor in another section moves nothing");
    m.update(Msg::LayoutCursor(LayoutSection::Dashboard, 99.5), at(3));
    assert_eq!(m.drag.boards.get(0).index(block), Some(Block::NATIVE.len() - 1), "a drag past the end stops at the last row of its own section");
    assert_eq!(m.tiles.all().count(), Tile::NATIVE.len());
    let fx = m.update(Msg::LayoutDrop(LayoutSection::Dashboard), at(4));
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Dashboard, _, _)]), "only the dashboard file is written");
}

#[test]
fn a_switch_on_a_block_or_an_island_item_flips_it_and_saves_its_file() {
    let mut m = opened();
    let fx = m.update(Msg::LayoutToggle(LayoutRow::Block(Block::Media)), at(1));
    assert!(!m.drag.boards.get(0).is_on(Block::Media));
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Dashboard, _, names)] if names.contains(&"-media".to_string())));
    let fx = m.update(Msg::LayoutToggle(LayoutRow::Pill(PillItem::Battery)), at(2));
    assert!(!m.drag.pills.is_on(PillItem::Battery));
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Island, _, names)] if names.contains(&"-battery".to_string())));
    let fx = m.update(Msg::LayoutToggle(LayoutRow::Tile(Tile::Wifi)), at(3));
    assert!(!m.tiles.is_on(Tile::Wifi));
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Tiles, _, _)]));
    let fx = m.update(Msg::LayoutToggle(LayoutRow::Block(Block::Media)), at(4));
    assert!(m.drag.boards.get(0).is_on(Block::Media), "a second press turns it back on");
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Dashboard, _, _)]));
}

#[test]
fn every_island_tab_picks_up_and_the_icons_any_dashboard_tab_wears_are_listed_after_the_tabs() {
    let mut m = opened();
    let rows = m.layout_rows(LayoutSection::Island);
    let tabs = rows.iter().take_while(|r| matches!(r, LayoutRow::Pill(i) if !i.chip())).count();
    assert!(rows[tabs..].iter().all(|r| matches!(r, LayoutRow::Pill(i) if i.chip())), "the icons sit together after every tab: no one dashboard tab owns them (\"there should be 0 technical difference\", 2026-10-04)");
    assert_eq!(rows.first(), Some(&LayoutRow::Pill(PillItem::Apps)));
    assert_eq!(rows[tabs - 1], LayoutRow::Pill(PillItem::Bell));
    m.update(Msg::LayoutGrab(LayoutSection::Island, 0.5), at(1));
    assert_eq!(m.layout_dragging(LayoutSection::Island), Some(LayoutRow::Pill(PillItem::Apps)));
    m.update(Msg::LayoutCursor(LayoutSection::Island, rows.len() as f32 - 0.5), at(2));
    assert_eq!(m.layout_index(LayoutRow::Pill(PillItem::Apps)), Some(tabs - 1), "apps can be the last tab, and carried among the icons it stays a tab");
    let fx = m.update(Msg::LayoutDrop(LayoutSection::Island), at(3));
    assert!(matches!(runs(&fx).as_slice(), [Action::SaveLayout(LayoutSection::Island, _, names)] if names.last().unwrap() == "apps"));

    let head = m.layout_index(LayoutRow::Pill(PillItem::Dash(0))).unwrap();
    m.update(Msg::LayoutGrab(LayoutSection::Island, head as f32 + 0.5), at(4));
    assert_eq!(m.layout_dragging(LayoutSection::Island), Some(LayoutRow::Pill(PillItem::Dash(0))));
    m.update(Msg::LayoutCursor(LayoutSection::Island, 0.5), at(5));
    assert_eq!(m.layout_index(LayoutRow::Pill(PillItem::Dash(0))), Some(0));
    m.update(Msg::LayoutDrop(LayoutSection::Island), at(6));

    let rows = m.layout_rows(LayoutSection::Island);
    let LayoutRow::Pill(chip) = rows[tabs] else { panic!("an icon row") };
    assert!(chip.chip());
    m.update(Msg::LayoutGrab(LayoutSection::Island, tabs as f32 + 0.5), at(7));
    assert_eq!(m.layout_dragging(LayoutSection::Island), None, "an icon is not a thing of its own to pick up, only the tabs move");
    m.update(Msg::LayoutCursor(LayoutSection::Island, 0.5), at(8));
    assert_eq!(m.layout_index(LayoutRow::Pill(chip)), Some(tabs), "so the pointer moves nothing");
    m.update(Msg::LayoutDrop(LayoutSection::Island), at(9));
}

#[test]
fn the_switch_of_the_one_locked_tab_is_a_no_op_while_the_clock_switches_like_the_rest() {
    let mut m = opened();
    let dashboard = LayoutRow::Pill(PillItem::Dash(0));
    assert!(m.layout_locked(dashboard));
    let fx = m.update(Msg::LayoutToggle(dashboard), at(1));
    assert!(fx.is_empty(), "nothing is saved");
    assert!(m.drag.pills.is_on(PillItem::Dash(0)));
    settle(&mut m, 400);
    assert!((m.layout_switch_k(dashboard) - 1.0).abs() < 1e-6, "the locked switch never animates away from on");

    let clock = LayoutRow::Pill(PillItem::Clock);
    assert!(!m.layout_locked(clock), "the clock opens nothing, so its switch is the user's");
    let fx = m.update(Msg::LayoutToggle(clock), at(500));
    assert!(!fx.is_empty(), "switching it off is saved");
    assert!(!m.drag.pills.is_on(PillItem::Clock));
    settle(&mut m, 400);
    assert!(m.layout_switch_k(clock) < 1e-6, "and the switch settles off");
}

#[test]
fn a_tile_gaining_a_wide_span_widens_smoothly_and_reverses_without_a_jump() {
    let mut m = opened();
    m.air.available = true;
    for t in [Tile::Air, Tile::Settings, Tile::Files, Tile::Timer] {
        m.tiles.set_on(t, true);
    }
    settle(&mut m, 400);
    assert_eq!(m.shown_tiles().len(), 6, "six always-available tiles, evenly divided across three columns");
    assert_eq!(m.shown_tiles()[0], Tile::Wifi);
    assert!((m.tile_span_k(Tile::Wifi) - 0.0).abs() < 1e-6, "starts narrow, one cell wide");

    m.notif.available = true;

    let mut prev = m.tile_span_k(Tile::Wifi);
    let mut ms = 0u64;
    for _ in 0..200 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        let k = m.tile_span_k(Tile::Wifi);
        assert!(k >= prev - 1e-6, "width chases toward two cells monotonically, was {prev} now {k}");
        prev = k;
    }
    assert_eq!(m.shown_tiles().len(), 7, "the seventh tile is now shown");
    assert!((prev - 1.0).abs() < 1e-6, "rest is exact at two cells wide");

    m.tiles.set_on(Tile::Dnd, false);
    while m.shown_tiles().contains(&Tile::Dnd) {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        assert!((m.tile_span_k(Tile::Wifi) - prev).abs() < 1e-6, "the grid holds its shape while the hidden tile fades in its cell");
        assert!(ms < 4000, "the hidden tile never finished leaving");
    }
    ms += 16;
    m.update(Msg::Tick, at(ms));
    let after_reverse = m.tile_span_k(Tile::Wifi);
    assert!(after_reverse < prev, "once the tile is gone the span turns around from the current value");

    let mut prev = after_reverse;
    for _ in 0..200 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        let k = m.tile_span_k(Tile::Wifi);
        assert!(k <= prev + 1e-6, "and narrows back monotonically, was {prev} now {k}");
        prev = k;
    }
    assert!((prev - 0.0).abs() < 1e-6, "rest is exact back at one cell wide");
}

#[test]
fn every_switch_opens_already_in_its_state() {
    let mut m = Model::new(Features::default(), at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::LayoutToggle(LayoutRow::Block(Block::Mic)), at(1));
    settle(&mut m, 400);
    m.update(Msg::Go(Page::Tiles), at(500));
    for s in LayoutSection::ALL {
        for r in m.layout_rows(s) {
            let want = if m.layout_is_on(r) { 1.0 } else { 0.0 };
            assert!((m.layout_switch_k(r) - want).abs() < 1e-6, "{r:?} arrives mid-transition");
        }
    }
}

fn abandon_layout_drag(leave: impl FnOnce(&mut Model, Instant) -> Vec<Effect>, leave_at: u64) {
    let mut dropped = opened();
    let first = dropped.tiles.all().next().unwrap().0;
    let row = LayoutRow::Tile(first);
    dropped.update(Msg::LayoutGrab(LayoutSection::Tiles, 0.5), at(1));
    dropped.update(Msg::LayoutCursor(LayoutSection::Tiles, 2.5), at(2));
    let fx_dropped = dropped.update(Msg::LayoutDrop(LayoutSection::Tiles), at(3));
    assert!(matches!(runs(&fx_dropped).as_slice(), [Action::SaveLayout(LayoutSection::Tiles, _, _)]), "a real drop saves the layout: {fx_dropped:?}");
    let order_a_real_drop_would_leave = dropped.layout_rows(LayoutSection::Tiles);

    let mut abandoned = opened();
    abandoned.update(Msg::LayoutGrab(LayoutSection::Tiles, 0.5), at(1));
    abandoned.update(Msg::LayoutCursor(LayoutSection::Tiles, 2.5), at(2));
    assert!(abandoned.layout_dragging(LayoutSection::Tiles).is_some(), "the row is still held going into the close");

    let fx = leave(&mut abandoned, at(leave_at));
    assert_eq!(abandoned.layout_dragging(LayoutSection::Tiles), None, "leaving ends the press that was never let go");
    assert_eq!(abandoned.layout_rows(LayoutSection::Tiles), order_a_real_drop_would_leave, "the abandoned drag lands exactly where letting go there would have");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveLayout(LayoutSection::Tiles, _, _))), "and the layout is saved, the same as a real drop: {fx:?}");

    let mut ms = leave_at;
    let mut iters = 0;
    while abandoned.animating() {
        ms += 16;
        abandoned.update(Msg::Tick, at(ms));
        iters += 1;
        assert!(iters < 1000, "the layout rows never settled after the abandoned drag");
    }
    assert_eq!(abandoned.layout_dragging(LayoutSection::Tiles), None);
    assert!((abandoned.layout_y(row) - abandoned.layout_index(row).unwrap() as f32).abs() < 0.01, "rests exactly at its slot, nothing is left stuck mid-swap");
}

#[test]
fn closing_the_panel_mid_drag_ends_the_layout_reorder_the_way_a_drop_would() {
    abandon_layout_drag(|m, now| m.update(Msg::Backdrop, now), 10);
}

#[test]
fn leaving_the_layout_page_mid_drag_ends_the_reorder_the_way_a_drop_would() {
    abandon_layout_drag(|m, now| m.update(Msg::Go(Page::Settings), now), 10);
}

#[test]
fn a_chip_is_arranged_by_its_tab_and_never_picked_up_on_its_own() {
    let mut m = opened();
    let rows = m.layout_rows(LayoutSection::Island);
    for (i, r) in rows.iter().enumerate() {
        let chip = matches!(r, LayoutRow::Pill(p) if p.chip());
        m.update(Msg::LayoutGrab(LayoutSection::Island, i as f32 + 0.5), at(20));
        assert_eq!(m.layout_dragging(LayoutSection::Island).is_none(), chip, "{r:?}: a tab is picked up, a chip inside one is not");
        m.update(Msg::LayoutDrop(LayoutSection::Island), at(21));
    }
    assert_eq!(m.layout_rows(LayoutSection::Island), rows, "and nothing moved");
}
