use super::*;
use uxivil_model::ipc::Command;
use uxivil_model::model::LayoutSection;
use uxivil_model::nav::Page;

fn opened(page: Page) -> Sim {
    let mut sim = Sim::new(&Options::default());
    sim.dispatch(Msg::Ipc(Command::OpenPage(page)));
    sim.tick(500);
    sim
}

#[test]
fn holding_a_layout_row_lifts_it_and_letting_go_settles_it_back_to_rest() {
    let mut sim = opened(Page::Tiles);
    assert_eq!(sim.model.layout_lift(LayoutSection::Tiles), 0.0, "nothing is lifted before a press");

    sim.dispatch(Msg::LayoutGrab(LayoutSection::Tiles, 0.5));
    assert!(sim.model.layout_dragging(LayoutSection::Tiles).is_some(), "the row under the cursor is picked up");

    let mut prev = sim.model.layout_lift(LayoutSection::Tiles);
    let mut saw_lift = false;
    for _ in 0..20 {
        sim.tick(16);
        let k = sim.model.layout_lift(LayoutSection::Tiles);
        assert!(k >= prev - 1e-6, "the held row's lift only rises while it is held: was {prev} now {k}");
        saw_lift |= k > 0.0;
        prev = k;
    }
    assert!(saw_lift, "the row visibly lifted while held");
    assert_eq!(prev, 1.0, "rest under a hold is exactly lifted, no in-between snap");

    sim.dispatch(Msg::LayoutDrop(LayoutSection::Tiles));
    assert!(sim.model.layout_dragging(LayoutSection::Tiles).is_none());
    let mut prev = sim.model.layout_lift(LayoutSection::Tiles);
    for _ in 0..20 {
        sim.tick(16);
        let k = sim.model.layout_lift(LayoutSection::Tiles);
        assert!(k <= prev + 1e-6, "letting go only lowers the lift: was {prev} now {k}");
        prev = k;
    }
    assert_eq!(prev, 0.0, "the row settles flat again, exactly");
    assert!(!sim.model.animating());
}

#[test]
fn a_row_beside_the_one_held_never_becomes_the_one_that_is_dragged() {
    let mut sim = opened(Page::Tiles);
    let rows = sim.model.layout_rows(LayoutSection::Tiles);
    assert!(rows.len() >= 2, "the tiles section needs a neighbour to prove this");

    sim.dispatch(Msg::LayoutGrab(LayoutSection::Tiles, 0.5));
    let held = sim.model.layout_dragging(LayoutSection::Tiles).expect("a row is held");
    let bystander = *rows.iter().find(|r| **r != held).expect("a second row");

    for ms in (16..=320).step_by(16) {
        sim.dispatch(Msg::LayoutCursor(LayoutSection::Tiles, 0.5 + ms as f32 / 320.0));
        sim.tick(16);
        assert_eq!(sim.model.layout_dragging(LayoutSection::Tiles), Some(held), "the row the shell remembers as held never changes to its neighbour");
        assert_ne!(sim.model.layout_dragging(LayoutSection::Tiles), Some(bystander), "the bystander is never the one picked up");
    }
    sim.dispatch(Msg::LayoutDrop(LayoutSection::Tiles));
}

#[test]
fn holding_a_calendar_row_lifts_it_and_letting_go_settles_it_back_to_rest() {
    let mut sim = opened(Page::CalSources);
    assert_eq!(sim.model.cal.rows.lift_k(), 0.0, "nothing is lifted before a press");

    sim.dispatch(Msg::CalGrab(0.5));
    assert!(sim.model.cal.rows.dragging().is_some(), "the row under the cursor is picked up");

    let mut prev = sim.model.cal.rows.lift_k();
    let mut saw_lift = false;
    for _ in 0..20 {
        sim.tick(16);
        let k = sim.model.cal.rows.lift_k();
        assert!(k >= prev - 1e-6, "the held row's lift only rises while it is held: was {prev} now {k}");
        saw_lift |= k > 0.0;
        prev = k;
    }
    assert!(saw_lift, "the row visibly lifted while held");
    assert_eq!(prev, 1.0, "rest under a hold is exactly lifted, no in-between snap");

    sim.dispatch(Msg::CalDrop);
    assert!(sim.model.cal.rows.dragging().is_none());
    let mut prev = sim.model.cal.rows.lift_k();
    for _ in 0..20 {
        sim.tick(16);
        let k = sim.model.cal.rows.lift_k();
        assert!(k <= prev + 1e-6, "letting go only lowers the lift: was {prev} now {k}");
        prev = k;
    }
    assert_eq!(prev, 0.0, "the row settles flat again, exactly");
    assert!(!sim.model.animating());
}

#[test]
fn a_calendar_row_beside_the_one_held_never_becomes_the_one_that_is_dragged() {
    let mut sim = opened(Page::CalSources);
    let names = sim.model.calendar_names();
    assert!(names.len() >= 2, "the sim seeds more than one calendar so this has a neighbour to prove against");

    sim.dispatch(Msg::CalGrab(0.5));
    let held = sim.model.cal.rows.dragging().expect("a row is held");
    let bystander = names.into_iter().find(|n| *n != held).expect("a second calendar");

    for ms in (16..=320).step_by(16) {
        sim.dispatch(Msg::CalCursor(0.5 + ms as f32 / 320.0));
        sim.tick(16);
        assert_eq!(sim.model.cal.rows.dragging(), Some(held.clone()), "the row the shell remembers as held never changes to its neighbour");
        assert_ne!(sim.model.cal.rows.dragging(), Some(bystander.clone()), "the bystander is never the one picked up");
    }
    sim.dispatch(Msg::CalDrop);
}

fn press_the_first_tile(editing: bool) -> Sim {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    let open = if editing { "toggle\ntick 900\nedit on\ntick 1500\n" } else { "toggle\ntick 1500\n" };
    script::run(&mut sim, open, &out).expect("the panel opens");
    assert_eq!(sim.model.drag.live, editing);
    let tile = sim.model.shown_tiles().first().copied().expect("a tile to press");
    assert_eq!(tile, uxivil_model::tiles::Tile::Wifi, "the first tile is the one whose state this test watches");
    let x = if editing { crate::layout::PAIR_X } else { crate::layout::SOLO_X } + crate::layout::PAD + 40.0;
    let y = crate::layout::CARD_TOP + 145.0;
    script::run(&mut sim, &format!("click {x} {y}\ntick 900\n"), &out).expect("a press on the tile");
    sim
}

#[test]
fn a_press_on_a_frozen_tile_in_edit_mode_neither_fires_it_nor_takes_the_panel_away() {
    let plain = press_the_first_tile(false);
    assert!(!plain.model.net.wifi_enabled, "the control: the same press with the editor closed does turn wi-fi off");
    assert!(plain.model.nav.is_open());

    let editing = press_the_first_tile(true);
    assert!(editing.model.net.wifi_enabled, "a frozen tile does not do its job while the editor is open");
    assert!(editing.model.nav.is_open(), "and the press does not reach the backdrop and close everything");
    assert!(editing.model.drag.live, "the editor is still open too");
}

const SECTION_SNAP: f32 = 12.0;

fn on_screen(m: &uxivil_model::model::Model, item: uxivil_model::model::Item) -> f32 {
    use uxivil_model::model::Item;
    let here = match item {
        Item::Block(b) => m.presences.k(uxivil_model::model::block_key(0, b)),
        Item::Tile(t) => m.presences.k(uxivil_model::model::tile_key(t)),
        Item::Pill(i) => m.presences.k(uxivil_model::model::pill_key(i)),
    };
    here + m.presences.k(uxivil_model::model::pal_key(item))
}

fn arranging_an_empty_dashboard() -> Sim {
    let blocks = uxivil_model::blocks::Block::NATIVE.iter().map(|b| format!("-{}", b.name())).collect();
    let mut sim = Sim::new(&Options { anim_scale: 4.0, blocks, ..Options::default() });
    script::run(&mut sim, "open panel\ntick 1500\nedit on\ntick 1500\n", &std::env::temp_dir()).expect("the editor opens on an empty dashboard");
    sim
}

#[test]
fn an_item_dragged_in_from_the_editor_is_never_off_screen_between_the_two_places_it_lives() {
    use uxivil_model::model::{Item, Msg};
    let mut sim = arranging_an_empty_dashboard();

    let spare = *sim.model.hidden_blocks().first().expect("an empty dashboard has spare widgets");
    let item = Item::Block(spare);
    assert!(on_screen(&sim.model, item) > 0.9, "the spare widget starts fully drawn in the palette");

    let from = sim.model.rect_of(item);
    sim.dispatch(Msg::EditGrab(from.center().0, from.center().1));
    assert_eq!(sim.model.held(), Some(item), "the press picks it up");

    let card = sim.model.geom().card;
    let mut dips = Vec::new();
    for step in 1..=12 {
        let t = step as f32 / 12.0;
        let x = from.center().0 + (card.x + card.w / 2.0 - from.center().0) * t;
        let y = from.center().1 + (card.y + 60.0 - from.center().1) * t;
        sim.dispatch(Msg::EditMove(x, y));
        sim.tick(16);
        dips.push(on_screen(&sim.model, item));
    }
    sim.dispatch(Msg::EditDrop);
    for _ in 0..90 {
        sim.tick(16);
        dips.push(on_screen(&sim.model, item));
        if !sim.model.animating() {
            break;
        }
    }
    let worst = dips.iter().cloned().fold(f32::INFINITY, f32::min);
    let most = dips.iter().cloned().fold(0.0f32, f32::max);
    assert!(worst > 0.9, "the widget is a whole widget's worth of drawn at every step of the journey, never blinking out between the palette and the card: worst {worst} over {dips:?}");
    assert!(most < 1.1, "and exactly one of it, never one in each place at once: most {most} over {dips:?}");
}

#[test]
fn a_quick_action_dragged_into_the_grid_is_never_off_screen_while_the_grid_reflows_around_it() {
    use uxivil_model::model::{Item, Msg, Zone};
    let mut sim = Sim::new(&Options { anim_scale: 4.0, ..Options::default() });
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 1500\nedit on\ntick 1500\n", &out).expect("the editor opens");

    let spare = *sim.model.hidden_tiles().first().expect("some quick actions are spare");
    let item = Item::Tile(spare);
    assert!(on_screen(&sim.model, item) > 0.9, "the spare action starts fully drawn in the palette");
    let landing = sim.model.shown_items(Zone::Grid).first().map(|i| sim.model.rect_of(*i)).expect("the grid already holds one");

    let from = sim.model.rect_of(item);
    sim.dispatch(Msg::EditGrab(from.center().0, from.center().1));
    assert_eq!(sim.model.held(), Some(item), "the press picks it up");

    let mut drawn = Vec::new();
    for step in 1..=12 {
        let t = step as f32 / 12.0;
        sim.dispatch(Msg::EditMove(from.center().0 + (landing.center().0 - from.center().0) * t, from.center().1 + (landing.center().1 - from.center().1) * t));
        sim.tick(16);
        drawn.push(on_screen(&sim.model, item));
    }
    sim.dispatch(Msg::EditDrop);
    for _ in 0..90 {
        sim.tick(16);
        drawn.push(on_screen(&sim.model, item));
        if !sim.model.animating() {
            break;
        }
    }
    let worst = drawn.iter().cloned().fold(f32::INFINITY, f32::min);
    let most = drawn.iter().cloned().fold(0.0f32, f32::max);
    assert!(worst > 0.9, "the action stays a whole action's worth of drawn while the grid makes room for it: worst {worst} over {drawn:?}");
    assert!(most < 1.1, "and exactly one of it, never one in each place at once: most {most} over {drawn:?}");
}

#[test]
fn emptying_a_palette_section_does_not_make_the_rest_of_the_palette_jump() {
    use uxivil_model::model::{Item, Msg};
    let mut sim = arranging_an_empty_dashboard();

    let card = sim.model.geom().card;
    let mut heights = vec![sim.model.geom().palette.h];
    for _ in 0..4 {
        let Some(spare) = sim.model.hidden_blocks().first().copied() else { break };
        let from = sim.model.rect_of(Item::Block(spare));
        sim.dispatch(Msg::EditGrab(from.center().0, from.center().1));
        sim.dispatch(Msg::EditMove(card.x + card.w / 2.0, card.y + 40.0));
        sim.tick(16);
        sim.dispatch(Msg::EditDrop);
        for _ in 0..60 {
            sim.tick(16);
            heights.push(sim.model.geom().palette.h);
            if !sim.model.animating() {
                break;
            }
        }
    }
    assert!(heights.len() > 20, "several widgets were moved over many frames: {} frames", heights.len());
    let steps: Vec<f32> = heights.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let worst = steps.iter().cloned().fold(0.0f32, f32::max);
    let at = steps.iter().position(|s| *s == worst).unwrap_or(0);
    assert!(worst < SECTION_SNAP, "the palette closes up over frames rather than snapping when a section empties: {worst} px in one frame around {:?}", &heights[at.saturating_sub(2)..(at + 3).min(heights.len())]);
}

const REFLOW_STEP: f32 = 16.0;

struct GridFrame {
    tiles: Vec<(uxivil_model::tiles::Tile, bool, [f32; 3])>,
    h: f32,
    cols: usize,
    lands: usize,
}

fn grid_frame(sim: &Sim) -> GridFrame {
    use uxivil_model::blocks::Block;
    use uxivil_model::model::Item;
    use uxivil_model::tiles::{self, Tile};
    let m = &sim.model;
    let g = m.geom();
    let block = g.blocks.iter().find(|(b, _)| *b == Block::Tiles).map(|(_, r)| *r).expect("the dashboard holds the tiles");
    let top = block.y + m.offset(Item::Block(Block::Tiles)).1;
    let tiles = m.shown_tiles().into_iter().map(|t| {
        let r = m.tile_drawn(t, g.slot(Item::Tile(t)).unwrap_or_default());
        (t, m.busy(Item::Tile(t)), [g.grid.0 + r.x, top + r.y, r.w])
    });
    let resting = Tile::NATIVE.into_iter().filter(|t| m.tiles.is_on(*t) && m.tile_available(*t)).count();
    GridFrame { tiles: tiles.collect(), h: block.h, cols: m.tile_columns(), lands: tiles::columns(resting, m.settings.cfg.tile_columns) }
}

fn carry(sim: &mut Sim, frames: &mut Vec<GridFrame>, from: (f32, f32), to: (f32, f32)) {
    for step in 1..=12 {
        let k = step as f32 / 12.0;
        sim.dispatch(Msg::EditMove(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
        sim.tick(FRAME_MS);
        frames.push(grid_frame(sim));
    }
}

fn wait(sim: &mut Sim, frames: &mut Vec<GridFrame>, n: usize) {
    for _ in 0..n {
        sim.tick(FRAME_MS);
        frames.push(grid_frame(sim));
    }
}

fn let_go(sim: &mut Sim, frames: &mut Vec<GridFrame>) {
    sim.dispatch(Msg::EditDrop);
    for _ in 0..600 {
        if !sim.model.dragging() {
            break;
        }
        wait(sim, frames, 1);
    }
    assert!(!sim.model.dragging(), "the drop settles");
}

fn reflow_frames(position: &str, n: usize) -> Vec<GridFrame> {
    use uxivil_model::model::{Item, Msg};
    use uxivil_model::tiles::Tile;
    let available: Vec<Tile> = {
        let probe = Sim::new(&Options::default());
        Tile::NATIVE.into_iter().filter(|t| probe.model.tile_available(*t)).collect()
    };
    assert!(available.len() >= n + 2, "the simulator offers {} quick actions, {} are needed", available.len(), n + 2);
    let tiles = available.iter().enumerate().map(|(i, t)| if i < n { t.name().to_string() } else { format!("-{}", t.name()) }).collect();
    let blocks = ["volume", "tiles", "media"].map(String::from).to_vec();
    let mut sim = Sim::new(&Options { anim_scale: 8.0, position: position.into(), tiles, blocks, ..Options::default() });
    sim.hold_open();
    script::run(&mut sim, "open panel\ntick 4000\nedit on\ntick 4000\n", &std::env::temp_dir()).expect("the editor opens");
    assert_eq!(sim.model.shown_tiles().len(), n, "{n} quick actions on the grid");
    let spare = sim.model.hidden_tiles();
    let (first, second) = (spare[0], spare[1]);
    let mut frames = vec![grid_frame(&sim)];
    let middle = |sim: &Sim| {
        let g = sim.model.geom();
        let c = g.cells[g.cells.len() / 2];
        (g.grid.0 + c.x + c.w / 2.0, g.grid.1 + c.y + c.h / 2.0)
    };

    let home = sim.model.rect_of(Item::Tile(first)).center();
    sim.dispatch(Msg::EditGrab(home.0, home.1));
    assert_eq!(sim.model.held(), Some(Item::Tile(first)), "the press picks {first:?} up from the palette");
    wait(&mut sim, &mut frames, 90);
    let over = middle(&sim);
    carry(&mut sim, &mut frames, home, over);
    wait(&mut sim, &mut frames, 90);
    sim.dispatch(Msg::EditDrop);
    wait(&mut sim, &mut frames, 6);
    assert_eq!(sim.model.settling(), Some(Item::Tile(first)), "{first:?} is still on its way into its cell");

    let home = sim.model.rect_of(Item::Tile(second)).center();
    sim.dispatch(Msg::EditGrab(home.0, home.1));
    assert_eq!(sim.model.held(), Some(Item::Tile(second)), "the press picks {second:?} up from the palette while {first:?} lands");
    let grabbed = frames.len();
    wait(&mut sim, &mut frames, 90);
    let over = middle(&sim);
    carry(&mut sim, &mut frames, home, over);
    wait(&mut sim, &mut frames, 90);
    carry(&mut sim, &mut frames, over, home);
    for _ in 0..600 {
        if sim.model.settling().is_none() {
            break;
        }
        wait(&mut sim, &mut frames, 1);
    }
    assert_eq!(sim.model.settling(), None, "{first:?} lands while {second:?} is still in hand");
    wait(&mut sim, &mut frames, 30);
    let held: Vec<(usize, usize)> = frames[grabbed..].iter().map(|f| (f.cols, f.lands)).collect();
    assert!(
        held.iter().all(|(shown, lands)| shown == lands),
        "docked at the {position} with {n} quick actions the grid in hand was not the grid a drop lands on while {second:?} was carried (shown, lands): {held:?}"
    );
    let_go(&mut sim, &mut frames);
    assert!(sim.model.tiles.is_on(first), "{first:?} was dropped into the grid");
    assert!(!sim.model.tiles.is_on(second), "{second:?} went back to the palette");

    wait(&mut sim, &mut frames, 2);
    let home = sim.model.rect_of(Item::Tile(second)).center();
    sim.dispatch(Msg::EditGrab(home.0, home.1));
    assert_eq!(sim.model.held(), Some(Item::Tile(second)), "{second:?} is picked up again while the grid is still closing up after it");
    wait(&mut sim, &mut frames, 90);
    let_go(&mut sim, &mut frames);
    wait(&mut sim, &mut frames, 90);
    frames
}

fn nothing_in_the_grid_jumps(position: &str) {
    for n in 5..=10 {
        let frames = reflow_frames(position, n);
        let mut worst = (0.0f32, String::new());
        for (i, pair) in frames.windows(2).enumerate() {
            let (was, now) = (&pair[0], &pair[1]);
            let grow = (now.h - was.h).abs();
            if grow > worst.0 {
                worst = (grow, format!("the grid's height went {} -> {} at frame {i}", was.h, now.h));
            }
            for (t, busy, e) in &now.tiles {
                let Some((_, was_busy, le)) = was.tiles.iter().find(|(x, _, _)| x == t) else { continue };
                if *busy || *was_busy {
                    continue;
                }
                for (axis, name) in ["left", "top", "width"].into_iter().enumerate() {
                    let d = (e[axis] - le[axis]).abs();
                    if d > worst.0 {
                        worst = (d, format!("{t:?}'s {name} went {} -> {} at frame {i}", le[axis], e[axis]));
                    }
                }
            }
        }
        assert!(worst.0 <= REFLOW_STEP, "docked at the {position} with {n} quick actions something in the grid moved {:.1} px in one frame: {}", worst.0, worst.1);
    }
}

#[test]
fn nothing_in_the_grid_jumps_while_a_quick_action_is_carried_in_dropped_or_taken_back_at_the_top() {
    nothing_in_the_grid_jumps("top");
}

#[test]
fn nothing_in_the_grid_jumps_while_a_quick_action_is_carried_in_dropped_or_taken_back_at_the_bottom() {
    nothing_in_the_grid_jumps("bottom");
}

fn stack_edges(sim: &Sim) -> Vec<(String, f32)> {
    use uxivil_model::model::Item;
    let m = &sim.model;
    let g = m.geom();
    let mut out = vec![("card top".to_string(), g.card.y), ("card bottom".to_string(), g.card.y + g.card.h)];
    for (b, r) in &g.blocks {
        let top = r.y + m.offset(Item::Block(*b)).1;
        out.push((format!("{b:?} top"), top));
        out.push((format!("{b:?} bottom"), top + r.h));
    }
    out
}

fn a_widget_growing_a_line_in_the_editor(position: &str) {
    use uxivil_model::scripts::saved;
    let blocks = ["script:disk-free", "tiles", "volume"].map(String::from).to_vec();
    let mut sim = Sim::new(&Options { position: position.into(), blocks, ..Options::default() });
    sim.hold_open();
    sim.dispatch(Msg::Scripts(stubs::scripts()));
    sim.tick(900);
    script::run(&mut sim, "open panel\ntick 1500\nedit on\ntick 1500\n", &std::env::temp_dir()).expect("the editor opens");
    sim.dispatch(Msg::Media(uxivil_core::media::Media::default()));
    sim.settle();
    let changes: [(&str, fn(&mut uxivil_core::scripts::Script)); 4] = [
        ("a second line", |s| s.detail = "412 GB of 1 TB".into()),
        ("its line gone", |_| {}),
        ("a grid of days", |s| {
            s.days = vec![3; 60];
            s.day = Some(uxivil_core::calendar::Ymd { year: 2026, month: 10, day: 4 });
        }),
        ("its days gone", |_| {}),
    ];
    for (what, change) in changes {
        let mut list = stubs::scripts();
        list.items.iter_mut().filter(|s| s.id == "disk-free").for_each(change);
        let before = stack_edges(&sim);
        sim.dispatch(Msg::Scripts(list));
        let mut frames = vec![before];
        for _ in 0..400 {
            sim.tick(FRAME_MS);
            frames.push(stack_edges(&sim));
            if !sim.model.animating() {
                break;
            }
        }
        let script_block = format!("{:?}", uxivil_model::blocks::Block::Script(saved("disk-free")));
        let edge = |f: &Vec<(String, f32)>, name: &str| f.iter().find(|(n, _)| n == name).map(|(_, v)| *v).expect("the edge is drawn");
        let tall = |f: &Vec<(String, f32)>| edge(f, &format!("{script_block} bottom")) - edge(f, &format!("{script_block} top"));
        let whole = (tall(frames.last().unwrap()) - tall(&frames[0])).abs();
        assert!(whole >= 8.0, "docked at the {position}, the widget getting {what} changes its height: {whole} px");
        for pair in frames.windows(2) {
            for (name, now) in &pair[1] {
                let Some((_, was)) = pair[0].iter().find(|(n, _)| n == name) else { continue };
                assert!(
                    (now - was).abs() <= whole / 2.0,
                    "docked at the {position}, the {name} moved {:.1} px of a {whole} px change in one frame when the widget got {what}",
                    (now - was).abs()
                );
            }
        }
    }
}

#[test]
fn a_block_that_changes_height_in_the_editor_glides_and_everything_under_it_follows_at_the_top() {
    a_widget_growing_a_line_in_the_editor("top");
}

#[test]
fn a_block_that_changes_height_in_the_editor_glides_and_everything_under_it_follows_at_the_bottom() {
    a_widget_growing_a_line_in_the_editor("bottom");
}

fn lit_px(p: &tiny_skia::Pixmap, x: f32, y: f32, w: f32, h: f32) -> usize {
    let (x0, y0, x1, y1) = ((x + 4.0).max(0.0) as u32, (y + 4.0).max(0.0) as u32, (x + w - 4.0).max(0.0) as u32, (y + h - 4.0).max(0.0) as u32);
    (y0..y1).flat_map(|yy| (x0..x1).map(move |xx| (xx, yy))).filter(|&(xx, yy)| p.pixel(xx, yy).is_some_and(|c| c.red().max(c.green()).max(c.blue()) > 190)).count()
}

fn unlit_tiles(sim: &mut Sim) -> Vec<String> {
    use uxivil_model::blocks::Block;
    use uxivil_model::model::{tile_key, Item};
    let pixmap = sim.shot();
    let m = &sim.model;
    let g = m.geom();
    let Some(block) = g.blocks.iter().find(|(b, _)| *b == Block::Tiles).map(|(_, r)| *r) else { return Vec::new() };
    let top = block.y + m.offset(Item::Block(Block::Tiles)).1;
    let ghost = m.ghost().map(|(_, x, y)| { let (w, h) = m.held_size(); (x - 24.0, y - 24.0, x + w + 24.0, y + h + 24.0) });
    m.shown_tiles()
        .into_iter()
        .filter(|t| !m.busy(Item::Tile(*t)) && m.presences.k(tile_key(*t)) >= 0.99)
        .filter_map(|t| {
            let r = m.tile_drawn(t, g.slot(Item::Tile(t))?);
            let (x, y) = (g.grid.0 + r.x, top + r.y);
            if ghost.is_some_and(|(gx0, gy0, gx1, gy1)| x < gx1 && x + r.w > gx0 && y < gy1 && y + r.h > gy0) {
                return None;
            }
            (lit_px(&pixmap, x, y, r.w, r.h) < 12).then(|| format!("{t:?} at ({x:.0}, {y:.0}) {:.0}x{:.0}", r.w, r.h))
        })
        .collect()
}

#[test]
fn every_quick_action_resting_on_the_grid_keeps_its_icon_on_every_frame_of_a_carry_in_and_out() {
    use uxivil_model::model::{Item, Msg};
    use uxivil_model::tiles::Tile;
    for n in 5..=9 {
        let available: Vec<Tile> = {
            let probe = Sim::new(&Options::default());
            Tile::NATIVE.into_iter().filter(|t| probe.model.tile_available(*t)).collect()
        };
        let tiles = available.iter().enumerate().map(|(i, t)| if i < n { t.name().to_string() } else { format!("-{}", t.name()) }).collect();
        let blocks = ["volume", "tiles", "media"].map(String::from).to_vec();
        let mut sim = Sim::new(&Options { tiles, blocks, ..Options::default() });
        sim.hold_open();
        script::run(&mut sim, "open panel\ntick 1500\nedit on\ntick 1500\n", &std::env::temp_dir()).expect("the editor opens");
        let spare = sim.model.hidden_tiles()[0];
        let home = sim.model.rect_of(Item::Tile(spare)).center();
        let g = sim.model.geom();
        let c = g.cells[g.cells.len() / 2];
        let over = (g.grid.0 + c.x + c.w / 2.0, g.grid.1 + c.y + c.h / 2.0);
        let mut blank = Vec::new();
        let mut frame = 0;
        let mut look = |sim: &mut Sim, frame: &mut usize| {
            *frame += 1;
            for t in unlit_tiles(sim) {
                blank.push(format!("frame {frame}: {t}"));
            }
        };
        sim.dispatch(Msg::EditGrab(home.0, home.1));
        for (from, to) in [(home, over), (over, home), (home, over)] {
            for step in 1..=20 {
                let k = step as f32 / 20.0;
                sim.dispatch(Msg::EditMove(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
                sim.tick(FRAME_MS);
                look(&mut sim, &mut frame);
            }
        }
        sim.dispatch(Msg::EditDrop);
        for _ in 0..40 {
            sim.tick(FRAME_MS);
            look(&mut sim, &mut frame);
        }
        assert!(blank.is_empty(), "with {n} quick actions a tile resting on the grid was drawn without its icon: {blank:#?}");
    }
}

#[test]
fn a_carried_item_stays_whole_on_the_surface_however_far_the_pointer_goes_either_way() {
    use uxivil_model::model::{Item, Msg, SURFACE_H, SURFACE_W};
    use uxivil_model::pill_items::PillItem;
    let (w, h) = (SURFACE_W as f32, SURFACE_H as f32);
    let beyond = [(-200.0, None), (0.0, None), (w - 1.0, None), (w + 200.0, None), (f32::NAN, Some(-200.0)), (f32::NAN, Some(h + 200.0))];
    for position in ["top", "bottom"] {
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
        let g = sim.model.geom().clone();
        let block = g.blocks.first().map(|(b, _)| Item::Block(*b)).expect("the dashboard holds a widget");
        let tile = g.tiles.first().map(|(t, _)| Item::Tile(*t)).expect("the grid holds a quick action");
        let spare = sim.model.palette_items().first().copied().expect("the palette offers something");
        for item in [block, tile, Item::Pill(PillItem::Clock), spare] {
            for (to_x, to_y) in beyond {
                let from = sim.model.rect_of(item).center();
                sim.dispatch(Msg::EditGrab(from.0, from.1));
                assert_eq!(sim.model.held(), Some(item), "on the {position} dock, the press picks {item:?} up");
                let (x, y) = (if to_x.is_nan() { from.0 } else { to_x }, to_y.unwrap_or(from.1));
                for step in 1..=8 {
                    let k = step as f32 / 8.0;
                    sim.dispatch(Msg::EditMove(from.0 + (x - from.0) * k, from.1 + (y - from.1) * k));
                    sim.tick(16);
                    let (_, gx, gy) = sim.model.ghost().expect("something is carried");
                    let (gw, gh) = sim.model.held_size();
                    assert!(
                        gx >= 0.0 && gy >= 0.0 && gx + gw <= w && gy + gh <= h,
                        "on the {position} dock, {item:?} carried toward ({x}, {y}) is cut by the surface edge: drawn at ({gx}, {gy}) {gw}x{gh} on a {w}x{h} surface"
                    );
                }
                sim.dispatch(Msg::EditMove(from.0, from.1));
                sim.dispatch(Msg::EditDrop);
                sim.tick(1500);
            }
        }
    }
}
