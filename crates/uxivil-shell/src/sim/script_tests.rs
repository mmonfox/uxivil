use super::*;
use uxivil_model::blocks::Block;
use uxivil_model::model::{block_key, tile_key, Item, LayoutRow, Msg, Zone};
use uxivil_model::pill_items::PillItem;
use uxivil_model::scripts::saved;
use uxivil_model::tiles::Tile;

fn with_scripts(tiles: &str, blocks: &str) -> Sim {
    let list = |s: &str| s.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let mut sim = Sim::new(&Options { tiles: list(tiles), blocks: list(blocks), ..Options::default() });
    sim.dispatch(Msg::Scripts(stubs::scripts()));
    sim.tick(900);
    sim
}

#[test]
fn a_script_widget_draws_what_it_said_and_takes_a_row_of_its_own() {
    let mut sim = with_scripts("wifi", "script:api-usage,script:disk-free");
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\n", &out).expect("the dashboard opens");
    let two = sim.model.shown_blocks();
    assert!(two.contains(&Block::Script(saved("api-usage"))), "the widget is on the dashboard: {two:?}");
    let tall = sim.model.geom().rect(Item::Block(Block::Script(saved("api-usage"))));
    let short = sim.model.geom().rect(Item::Block(Block::Script(saved("disk-free"))));
    assert!(tall.h > short.h, "a widget with a second line is the taller row: {} against {}", tall.h, short.h);
    assert_eq!(short.w, tall.w, "and both fill the content width");
}

#[test]
fn a_script_quick_action_lights_from_its_own_state_and_runs_its_own_file() {
    let mut sim = with_scripts("script:stay-awake,script:api-credits", "tiles");
    let awake = Tile::Script(saved("stay-awake"));
    let credits = Tile::Script(saved("api-credits"));
    assert!(sim.model.tile_state(awake), "the script says it is on, so the tile is lit");
    assert!(!sim.model.tile_state(credits));
    let fx = sim.model.update(Msg::ScriptRun(saved("stay-awake")), std::time::Instant::now());
    let ran: Vec<&uxivil_model::model::Action> = fx
        .iter()
        .filter_map(|e| match e {
            uxivil_model::model::Effect::Run(a) => Some(a),
            _ => None,
        })
        .collect();
    assert!(matches!(ran.as_slice(), [uxivil_model::model::Action::RunScript(p)] if p.ends_with("stay-awake")), "{ran:?}");
    assert!(sim.model.presences.k(tile_key(awake)) > 0.0, "and it is drawn on the grid");
}

#[test]
fn a_named_group_is_a_palette_section_of_its_own_under_the_native_ones() {
    let mut sim = with_scripts("wifi", "tiles");
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &out).expect("the editor opens");
    let names: Vec<&str> = sim.model.palette_sections().iter().map(|(n, _)| *n).collect();
    assert_eq!(names.last(), Some(&"API"), "the group comes after Island, Widgets and Quick actions: {names:?}");
    let g = sim.model.geom();
    let native = g.pal_rect(Item::Tile(Tile::Script(saved("stay-awake"))));
    let grouped = g.pal_rect(Item::Tile(Tile::Script(saved("api-credits"))));
    assert!(grouped.y > native.y, "and its cells sit below the ungrouped ones: {grouped:?} against {native:?}");
    assert_eq!((grouped.w, grouped.h), g.pal_cell, "a grouped cell is the same cell as any other");
}

#[test]
fn a_script_arriving_or_leaving_never_moves_a_thing_the_user_put_somewhere() {
    let mut sim = with_scripts("script:stay-awake,wifi,bluetooth", "tiles");
    let before: Vec<Tile> = sim.model.tiles.all().map(|(t, _)| t).collect();
    let awake = Tile::Script(saved("stay-awake"));
    assert_eq!(before.first(), Some(&awake), "the file put the script first");
    let mut fewer = stubs::scripts();
    fewer.items.retain(|s| s.id != "stay-awake");
    sim.dispatch(Msg::Scripts(fewer));
    sim.tick(900);
    assert_eq!(sim.model.tiles.all().map(|(t, _)| t).collect::<Vec<_>>(), before, "a script going away moves nothing");
    assert!(!sim.model.tile_available(awake), "it is only unavailable");
    assert_eq!(sim.model.presences.k(tile_key(awake)), 0.0, "so the grid stops drawing it");
    sim.dispatch(Msg::Scripts(stubs::scripts()));
    sim.tick(900);
    assert!(sim.model.tile_available(awake), "and coming back it is drawn again where it was");
    assert!(sim.model.presences.k(tile_key(awake)) > 0.0);
}

#[test]
fn the_layout_page_names_a_script_by_its_label_and_says_which_group_it_belongs_to() {
    let mut sim = with_scripts("wifi", "tiles");
    let out = std::env::temp_dir();
    script::run(&mut sim, "open tiles\ntick 900\n", &out).expect("the layout page opens");
    let row = LayoutRow::Tile(Tile::Script(saved("api-credits")));
    assert_eq!(sim.model.row_label(row), "Credits");
    assert_eq!(sim.model.row_group(row), Some("API"));
    assert_eq!(sim.model.row_group(LayoutRow::Tile(Tile::Script(saved("stay-awake")))), None);
    assert_eq!(sim.model.row_group(LayoutRow::Tile(Tile::Wifi)), None);
    let rows = sim.model.layout_rows(uxivil_model::model::LayoutSection::Tiles);
    assert!(rows.contains(&row), "every quick action is listed, grouped or not");
    let widget = LayoutRow::Block(Block::Script(saved("api-usage")));
    assert!(sim.model.layout_rows(uxivil_model::model::LayoutSection::Dashboard).contains(&widget));
    sim.dispatch(Msg::LayoutToggle(widget));
    sim.tick(900);
    assert!(sim.model.drag.boards.get(0).is_on(Block::Script(saved("api-usage"))), "and switching one on puts it on the dashboard");
    assert!(sim.model.presences.k(block_key(0, Block::Script(saved("api-usage")))) > 0.0);
}

#[test]
fn every_item_the_editor_shows_rests_where_it_is_drawn() {
    let list = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut sim = Sim::new(&Options {
        tiles: list(&["wifi", "script:stay-awake"]),
        blocks: list(&["tiles", "script:disk-free"]),
        island: list(&["status", "board2"]),
        ..Options::default()
    });
    sim.dispatch(Msg::Scripts(stubs::scripts()));
    let out = std::env::temp_dir();
    script::run(&mut sim, "tick 900\nopen panel\ntick 900\nedit on\ntick 900\n", &out).expect("the editor opens");
    let shown: Vec<Item> = [Zone::Grid, Zone::Stack, Zone::Island].into_iter().flat_map(|z| sim.model.shown_items(z)).collect();
    for item in [Item::Tile(Tile::Script(saved("stay-awake"))), Item::Block(Block::Script(saved("disk-free"))), Item::Pill(PillItem::Dash(1))] {
        assert!(shown.contains(&item), "{item:?} is out where the editor shows it: {shown:?}");
    }
    for item in shown {
        assert_eq!(sim.model.offset(item), (0.0, 0.0), "{item:?} rests where it is drawn, not where a glide that was never made starts");
    }
}

fn differing(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap, (x0, y0, x1, y1): (f32, f32, f32, f32)) -> usize {
    let w = a.width();
    let (x0, y0, x1, y1) = (x0.max(0.0) as u32, y0.max(0.0) as u32, (x1.max(0.0) as u32).min(w), (y1.max(0.0) as u32).min(a.height()));
    let (pa, pb) = (a.pixels(), b.pixels());
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) as usize)).filter(|&i| pa[i] != pb[i]).count()
}

#[test]
fn a_script_widget_draws_the_icon_and_text_it_said_and_a_widget_with_days_is_its_grid_alone() {
    let mut sim = with_scripts("wifi", "script:disk-free,script:api-activity");
    sim.hold_open();
    script::run(&mut sim, "open panel\ntick 900\n", &std::env::temp_dir()).expect("the dashboard opens");
    sim.dispatch(Msg::Media(uxivil_core::media::Media::default()));
    sim.settle();
    let g = sim.model.geom();
    let row = g.rect(Item::Block(Block::Script(saved("disk-free"))));
    let grid = g.rect(Item::Block(Block::Script(saved("api-activity"))));
    assert_eq!(grid.h, crate::layout::DAY_GRID_H, "a widget that says days is its weeks, with no row over them");
    let lead = (row.x, row.y, row.x + crate::layout::ROW_H, row.y + row.h);
    let tail = (row.x + row.w / 2.0, row.y, row.x + row.w, row.y + row.h);
    let weeks = (grid.x, grid.y, grid.x + grid.w, grid.y + grid.h);
    let said = |sim: &mut Sim, change: &dyn Fn(&mut uxivil_core::scripts::Script)| {
        let before = sim.shot();
        let mut list = stubs::scripts();
        list.items.iter_mut().for_each(change);
        sim.dispatch(Msg::Scripts(list));
        sim.settle();
        let after = sim.shot();
        [lead, tail, weeks].map(|area| differing(&before, &after, area))
    };
    let disk_text = |s: &mut uxivil_core::scripts::Script| {
        if s.id == "disk-free" {
            s.text = "9 GB".into();
        }
    };
    let [icon, text, days] = said(&mut sim, &disk_text);
    assert!(text > 0 && icon == 0 && days == 0, "what it says changes only the text: {icon} {text} {days}");
    let [icon, text, days] = said(&mut sim, &|s| {
        disk_text(s);
        if s.id == "disk-free" {
            s.icon = "\u{f0718}".into();
        }
    });
    assert!(icon > 0 && text == 0 && days == 0, "its icon changes only the icon: {icon} {text} {days}");
    let [icon, text, days] = said(&mut sim, &|s| {
        disk_text(s);
        if s.id == "disk-free" {
            s.icon = "\u{f0718}".into();
        }
        if s.id == "api-activity" {
            s.days = vec![0; 30];
        }
    });
    assert!(days > 0 && icon == 0 && text == 0, "and the days change only the weeks: {icon} {text} {days}");
}
