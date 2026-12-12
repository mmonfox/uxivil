use super::*;
use uxivil_model::blocks::Block;
use uxivil_model::model::{Item, Msg, Zone};
use uxivil_model::pill_items::PillItem;

fn slot(sim: &Sim, i: PillItem) -> uxivil_model::model::Rect {
    sim.model.geom().pill.iter().find(|(x, _)| *x == i).map(|(_, r)| *r).expect("the island lists the tab")
}

#[test]
fn the_dashboard_tab_wears_the_status_chips_and_without_any_is_its_own_glyph() {
    let mut sim = Sim::new(&Options::default());
    sim.tick(900);
    let chips = sim.model.chips_on(0);
    assert!(!chips.is_empty(), "this machine has chips to show");
    let worn = slot(&sim, PillItem::Dash(0));
    for c in &chips {
        let r = sim.model.geom().rect(Item::Pill(*c));
        assert!(r.x >= worn.x && r.x + r.w <= worn.x + worn.w, "{c:?} rides inside the dashboard's tab");
    }

    let island = PillItem::ALL.iter().map(|i| if i.chip() { format!("-{}", i.name()) } else { i.name().to_string() }).collect();
    let mut bare = Sim::new(&Options { island, ..Options::default() });
    bare.tick(900);
    assert!(bare.model.chips_on(0).is_empty(), "every chip is switched off");
    let alone = slot(&bare, PillItem::Dash(0));
    assert!(alone.w > 0.0 && alone.w < worn.w, "a dashboard tab with no chips is a tab the width of its own glyph, not an empty capsule: {alone:?} against {worn:?}");
}

#[test]
fn a_widget_with_nothing_to_show_says_what_it_is_while_you_are_arranging_instead_of_leaving_a_gap() {
    let mut sim = Sim::new(&Options::default());
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
    sim.dispatch(Msg::Media(uxivil_core::media::Media::default()));
    sim.tick(900);
    assert!(sim.model.drag.live, "the editor is open");
    assert!(sim.model.player().is_none(), "nothing is playing");
    assert!(!sim.model.item_available(Item::Block(Block::Media)), "so the media widget has nothing of its own to draw");

    let shot = sim.shot();
    let r = sim.model.rect_of(Item::Block(Block::Media));
    assert!(r.w > 0.0 && r.h > 0.0, "the widget still takes up room on the dashboard: {r:?}");
    let card = diff::pixel(&shot, (r.x + r.w - 4.0) as u32, (r.y + r.h / 2.0) as u32);
    let ink = ((r.y as u32)..((r.y + r.h) as u32).min(shot.height()))
        .flat_map(|y| ((r.x as u32)..((r.x + r.w / 2.0) as u32)).map(move |x| (x, y)))
        .filter(|&(x, y)| diff::diff(diff::pixel(&shot, x, y), card) > 10)
        .count();
    assert!(ink > 100, "the room it takes says what it is rather than standing empty card: {ink} pixels of ink in {r:?}");
}

fn empty_board() -> Sim {
    let blocks = Block::NATIVE.iter().map(|b| format!("-{}", b.name())).collect();
    let mut sim = Sim::new(&Options { blocks, ..Options::default() });
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
    sim
}

#[test]
fn an_empty_dashboard_is_as_tall_to_the_pointer_as_it_is_drawn() {
    for position in ["top", "bottom"] {
        let blocks = Block::NATIVE.iter().map(|b| format!("-{}", b.name())).collect();
        let mut sim = Sim::new(&Options { blocks, position: position.into(), ..Options::default() });
        script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
        let card = sim.model.geom().card;
        assert_eq!(card.h, 2.0 * crate::layout::PAD + crate::layout::EMPTY_H.round(), "docked at the {position}, the card the pointer meets is the card with its empty line");
        let (x, y) = (card.x + card.w / 2.0, card.y + card.h - crate::layout::PAD - 4.0);
        sim.dispatch(Msg::EditGrab(x, y));
        sim.dispatch(Msg::EditDrop);
        sim.tick(300);
        assert!(sim.model.drag.live, "docked at the {position}, a press on the drawn empty card is on the card, so editing goes on");
    }
}

#[test]
fn a_dashboard_without_the_grid_offers_no_quick_actions_until_the_grid_is_carried_in() {
    let mut sim = empty_board();
    let tiles = |sim: &Sim| sim.model.palette_items().into_iter().filter(|i| matches!(i, Item::Tile(_))).count();
    assert_eq!(tiles(&sim), 0, "a quick action has nowhere to land, so none is offered: {:?}", sim.model.palette_items());
    let grid = sim.model.geom().pal_rect(Item::Block(Block::Tiles)).center();
    let card = sim.model.geom().card;
    sim.dispatch(Msg::EditGrab(grid.0, grid.1));
    sim.tick(200);
    sim.dispatch(Msg::EditMove(card.center().0, card.center().1));
    sim.tick(400);
    sim.dispatch(Msg::EditDrop);
    sim.tick(1500);
    assert!(sim.model.shown_blocks().contains(&Block::Tiles), "the grid is on the dashboard");
    assert!(tiles(&sim) > 0, "and the quick actions it can hold are offered");
}

#[test]
fn a_press_on_any_dashboard_picks_up_what_is_drawn_under_it() {
    let alone = Block::NATIVE.iter().map(|b| vec![*b]);
    let without_grid = Block::NATIVE.iter().copied().filter(|b| *b != Block::Tiles).collect::<Vec<_>>();
    for shown in alone.chain([Block::NATIVE.to_vec(), without_grid]) {
        let blocks = Block::NATIVE.iter().map(|b| if shown.contains(b) { b.name().to_string() } else { format!("-{}", b.name()) }).collect();
        let mut sim = Sim::new(&Options { blocks, ..Options::default() });
        script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
        let g = sim.model.geom().clone();
        let grid = g.blocks.iter().find(|(b, _)| *b == Block::Tiles).map(|(_, r)| *r);
        for (t, r) in &g.tiles {
            let inside = grid.is_some_and(|grid| r.x >= grid.x && r.y >= grid.y && r.right() <= grid.right() && r.bottom() <= grid.bottom());
            assert!(inside, "with {shown:?} on the dashboard, {t:?} is pressed only where the grid is drawn: {r:?} against {grid:?}");
        }
        let items = g.zone(Zone::Stack).into_iter().filter(|(i, _)| *i != Item::Block(Block::Tiles)).chain(g.zone(Zone::Grid));
        for (item, r) in items.collect::<Vec<_>>() {
            let (x, y) = r.center();
            sim.dispatch(Msg::EditGrab(x, y));
            sim.tick(100);
            assert_eq!(sim.model.held(), Some(item), "with {shown:?} on the dashboard, a press on {item:?} at {r:?} picks it up");
            sim.dispatch(Msg::EditDrop);
            sim.tick(900);
        }
    }
}

fn make_dashboard(sim: &mut Sim) -> u8 {
    let offer = sim.model.unmade_board().expect("the editor offers a new dashboard");
    let cell = sim.model.geom().pal_rect(Item::Pill(PillItem::Dash(offer))).center();
    let apps = sim.model.geom().rect(Item::Pill(PillItem::Apps)).center();
    sim.dispatch(Msg::EditGrab(cell.0, cell.1));
    sim.tick(200);
    sim.dispatch(Msg::EditMove(apps.0, apps.1));
    sim.tick(300);
    sim.dispatch(Msg::EditDrop);
    sim.tick(1500);
    assert!(sim.model.drag.boards.has(offer), "dropped on the island, the dashboard is made");
    offer
}

#[test]
fn a_made_dashboard_holding_what_the_first_one_holds_wears_the_same_tab_pixel_for_pixel() {
    for position in ["top", "bottom"] {
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
        let made = make_dashboard(&mut sim);
        let first = sim.model.drag.boards.get(0).clone();
        *sim.model.drag.boards.get_mut(made) = first;
        script::run(&mut sim, "edit off\ntick 900\nclose\ntick 1500\n", &std::env::temp_dir()).expect("the panel closes");
        assert!(!sim.model.chips_on(0).is_empty(), "the first dashboard's tab wears icons");
        assert_eq!(sim.model.chips_on(made), sim.model.chips_on(0), "docked at the {position}, the made one wears the same icons in the same order (\"3rd ... does not show icons\", 2026-10-04)");
        let tab = |n: u8| sim.model.geom().rect(Item::Pill(PillItem::Dash(n)));
        let (one, other) = (tab(0), tab(made));
        assert_eq!((one.w, one.h), (other.w, other.h), "docked at the {position}, both tabs take the same room");
        let shot = sim.shot();
        let worn = |n: u8| sim.model.geom().chips.iter().filter(|(x, _, _)| *x == n).map(|(_, c, r)| (*c, *r)).collect::<Vec<_>>();
        let differing: usize = worn(0)
            .into_iter()
            .zip(worn(made))
            .map(|((c, a), (_, b))| {
                assert_eq!((a.w, a.h), (b.w, b.h), "docked at the {position}, {c:?} takes the same room on both tabs");
                (0..a.h as u32).flat_map(|y| (0..a.w as u32).map(move |x| (x, y))).filter(|&(x, y)| diff::diff(diff::pixel(&shot, a.x as u32 + x, a.y as u32 + y), diff::pixel(&shot, b.x as u32 + x, b.y as u32 + y)) > 12).count()
            })
            .sum();
        assert_eq!(differing, 0, "docked at the {position}, the two tabs draw alike: no number, no other glyph (\"there should be 0 technical difference\", 2026-10-04)");
    }
}

#[test]
fn an_icon_rides_every_tab_whose_dashboard_holds_its_thing() {
    let mut sim = Sim::new(&Options::default());
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
    let made = make_dashboard(&mut sim);
    assert!(sim.model.chips_on(made).is_empty(), "an empty dashboard's tab wears nothing yet");
    sim.model.drag.boards.get_mut(made).set_on(Block::Volume, true);
    sim.tick(900);
    assert_eq!(sim.model.chips_on(made), vec![PillItem::Volume], "carrying the volume widget in puts the volume icon on its tab");
    assert!(sim.model.chips_on(0).contains(&PillItem::Volume), "and the first dashboard, which holds one too, keeps its own");
    sim.model.drag.boards.get_mut(made).set_on(Block::Volume, false);
    sim.tick(900);
    assert!(sim.model.chips_on(made).is_empty(), "taking it out takes the icon with it");
}

#[test]
fn any_dashboard_tab_can_be_put_away_while_another_is_left() {
    let mut sim = Sim::new(&Options::default());
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
    let made = make_dashboard(&mut sim);
    sim.model.drag.boards.get_mut(made).set_on(Block::Volume, true);
    sim.tick(900);
    assert!(!sim.model.drag.pills.locked(PillItem::Dash(0)), "with two dashboards neither is the last way back");
    assert!(!sim.model.drag.pills.locked(PillItem::Dash(made)));
    assert!(sim.model.drag.pills.set_on(PillItem::Dash(0), false), "so the first one can be put away like the made one");
    assert!(sim.model.drag.pills.locked(PillItem::Dash(made)), "and the one left is locked on, since without it nothing opens the panel");
    assert!(!sim.model.drag.pills.set_on(PillItem::Dash(made), false));
}

#[test]
fn a_click_on_a_dashboard_tab_shows_that_dashboard_while_arranging_as_it_does_outside() {
    for position in ["top", "bottom"] {
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
        let made = make_dashboard(&mut sim);
        for n in [made, 0, made] {
            let (x, y) = slot(&sim, PillItem::Dash(n)).center();
            sim.click(x, y);
            sim.tick(1500);
            assert_eq!(sim.model.board(), n, "on the {position} dock, a click on dashboard {n}'s tab shows it");
            assert!(sim.model.drag.live && sim.model.nav.is_open(), "on the {position} dock, the editor stays open on dashboard {n}");
            assert_eq!(sim.model.held(), None, "on the {position} dock, a click carries nothing away");
        }
    }
}

fn dashboard_cells(sim: &Sim) -> Vec<Item> {
    sim.model.palette_items().into_iter().filter(|i| matches!(i, Item::Pill(PillItem::Dash(_)))).collect()
}

fn every_dashboard_has_its_tab_out(sim: &Sim, how: &str) {
    for n in sim.model.drag.boards.ids() {
        assert!(sim.model.drag.pills.is_on(PillItem::Dash(n)), "{how}: dashboard {n} exists while its tab is put away");
    }
}

#[test]
fn a_dashboard_exists_exactly_while_its_tab_is_out_whichever_way_it_was_put_away() {
    use uxivil_model::model::LayoutRow;
    let mut sim = Sim::new(&Options::default());
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
    let made = make_dashboard(&mut sim);
    let media = sim.model.geom().pal_rect(Item::Block(Block::Media)).center();
    let card = sim.model.geom().card;
    sim.dispatch(Msg::EditGrab(media.0, media.1));
    sim.tick(200);
    sim.dispatch(Msg::EditMove(card.center().0, card.y + 40.0));
    sim.tick(400);
    sim.dispatch(Msg::EditDrop);
    sim.tick(1500);
    assert_eq!(sim.model.drag.boards.get(made).shown(), vec![Block::Media], "the made dashboard holds a widget");
    sim.dispatch(Msg::LayoutToggle(LayoutRow::Pill(PillItem::Dash(made))));
    sim.tick(1500);
    assert!(!sim.model.drag.boards.has(made), "switched off on the Layout page, the dashboard goes as it does dropped on the palette");
    every_dashboard_has_its_tab_out(&sim, "after the Layout page switch");
    assert_eq!(dashboard_cells(&sim).len(), 1, "the palette offers one new dashboard and nothing beside it: {:?}", dashboard_cells(&sim));

    let mut island: Vec<String> = PillItem::ALL.iter().map(|i| uxivil_model::ordered::Named::name(*i).to_string()).collect();
    island.push("-board3".into());
    let mut sim = Sim::new(&Options { island, boards: vec![(2, vec!["volume".into()])], ..Options::default() });
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &std::env::temp_dir()).expect("the editor opens");
    every_dashboard_has_its_tab_out(&sim, "loaded from a file that put one away");
    assert_eq!(dashboard_cells(&sim).len(), 1, "a dashboard saved with its tab put away is not kept beside the offer: {:?}", dashboard_cells(&sim));
    assert_eq!(sim.model.item_label(dashboard_cells(&sim)[0]), "New dashboard");
}
