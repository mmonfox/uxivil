use super::*;
use uxivil_model::model::Item;
use uxivil_model::nav::Page;
use uxivil_model::pill_items::PillItem;

fn editing() -> Sim {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &out).expect("editor opened");
    sim
}

fn centre(sim: &Sim, item: PillItem) -> (f32, f32) {
    let r = sim.model.geom().rect(Item::Pill(item));
    assert!(r.w > 0.0, "the island lists {item:?}");
    r.center()
}

#[test]
fn pressing_an_island_item_in_the_editor_picks_it_up_instead_of_opening_its_page() {
    let mut sim = editing();
    let (x, y) = centre(&sim, PillItem::Clock);
    sim.move_to(x, y);
    sim.press();
    sim.tick(120);
    assert_eq!(sim.model.held(), Some(Item::Pill(PillItem::Clock)), "the press under the editor is a grab");
    assert!(sim.model.nav.at_root(), "the calendar did not open");
    assert!(sim.model.drag.live, "the editor is still open");
    let (bx, by) = centre(&sim, PillItem::Battery);
    sim.move_to(bx, by);
    sim.tick(300);
    sim.release();
    sim.tick(1200);
    assert!(sim.model.drag.live);
    let after: Vec<PillItem> = sim.model.shown_pill_items();
    let clock = after.iter().position(|i| *i == PillItem::Clock).expect("clock still shown");
    let battery = after.iter().position(|i| *i == PillItem::Battery).expect("battery still shown");
    assert!(clock > battery, "the clock now sits after the battery: {after:?}");
}

#[test]
fn tapping_an_island_tab_outside_the_editor_opens_its_page_and_closes_the_editor_if_one_was_open() {
    let mut sim = editing();
    let (x, y) = centre(&sim, PillItem::Bell);
    sim.dispatch(uxivil_model::model::Msg::GridEdit(false));
    sim.tick(1200);
    sim.click(x, y);
    sim.tick(1200);
    assert!(sim.model.nav.showing(Page::Notif), "a tap on the bell opens notifications");
    sim.dispatch(uxivil_model::model::Msg::GridEdit(true));
    sim.tick(1200);
    assert!(sim.model.drag.live);
    let (ax, ay) = centre(&sim, PillItem::Apps);
    sim.click(ax, ay);
    sim.tick(16);
    assert!(sim.model.drag.live, "under the editor a tap on a pinned tab is inert: it neither opens nor closes anything");
}

#[test]
fn a_tap_anywhere_on_the_joined_time_and_date_opens_the_calendar() {
    let mut sim = Sim::new(&Options::default());
    sim.tick(1200);
    assert_eq!(crate::views::pill::joined(&sim.model), Some([PillItem::Clock, PillItem::Cal]), "they sit side by side");
    for item in [PillItem::Clock, PillItem::Cal] {
        let (x, y) = centre(&sim, item);
        sim.move_to(x, y);
        sim.tick(600);
        sim.click(x, y);
        sim.tick(1200);
        assert!(sim.model.nav.showing(Page::Cal), "a tap on the {item:?} half of the joined tab opens the calendar");
        sim.dispatch(uxivil_model::model::Msg::Back);
        sim.tick(1200);
    }
}

pub(super) fn ink_box_in(shot: &tiny_skia::Pixmap, plain: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for y in yr {
        for x in xr.clone() {
            if x >= shot.width() || y >= shot.height() {
                continue;
            }
            let i = (y * shot.width() + x) as usize;
            let (a, b) = (shot.pixels()[i], plain.pixels()[i]);
            let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
            if d(a.red(), b.red()) + d(a.green(), b.green()) + d(a.blue(), b.blue()) > 24 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (x0 != u32::MAX).then_some((x0, y0, x1, y1))
}

#[test]
fn a_widget_carried_toward_the_palette_is_clipped_to_the_shrinking_box_never_reflowed_into_it() {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\nedit grab 150 158\ntick 200\n", &out).expect("a block is held");
    let held = sim.model.held().expect("something is held");
    let (fw, fh) = sim.model.geom().form(held);
    let first = sim.shot();
    let plain = render::backdrop(first.width(), first.height());
    script::run(&mut sim, "edit move 430 200\ntick 16\n", &out).expect("carried toward the palette");
    let mut widths = Vec::new();
    for _ in 0..24 {
        script::run(&mut sim, "tick 16\n", &out).expect("one frame");
        let (w, h) = sim.model.held_size();
        let (_, gx, gy) = sim.model.ghost().expect("a ghost is drawn");
        assert_eq!(sim.model.geom().form(held), (fw, fh), "the carried widget keeps its resting form while its row leaves the card");
        let shot = sim.shot();
        let inside = ink_box_in(&shot, &plain, gx as u32..=(gx + w) as u32, gy as u32..=(gy + h) as u32).expect("the carried widget paints");
        let painted = (inside.2 - inside.0 + 1) as f32;
        assert!(painted <= w + 2.0, "the carried widget is clipped to its box, not reflowed: painted {painted} in a box of {w}");
        widths.push(w);
    }
    for pair in widths.windows(2) {
        assert!(pair[1] <= pair[0] + 0.01, "the carried box only narrows: {:?}", widths);
    }
    let last = *widths.last().expect("frames");
    let (cw, _) = sim.model.geom().pal_cell;
    assert!(last <= fw && last >= cw - 1.0, "it lands between its own size and the palette cell: {last}");
}

#[test]
fn with_everything_on_the_palette_still_offers_a_new_dashboard_and_the_first_tile_dropped_joins_it_without_a_jump() {
    let mut sim = Sim::new(&Options {
        tiles: uxivil_model::tiles::Tile::NATIVE.iter().map(|t| t.name().to_string()).collect(),
        island: PillItem::ALL.iter().map(|i| i.name().to_string()).collect(),
        ..Options::default()
    });
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &out).expect("editor opened");
    let offer = Item::Pill(PillItem::Dash(1));
    assert_eq!(sim.model.palette_items(), vec![offer], "with everything on, the palette holds the new dashboard the user chose (\"New dashboard ofc.\", 2026-10-03) and nothing else");
    assert_eq!(sim.model.presences.k(uxivil_model::presence::Key::PalEmpty), 0.0, "so it is never empty");
    let at = sim.model.geom().pal_rect(offer);
    script::run(&mut sim, "edit grab 70 250\ntick 200\nedit move 430 190\ntick 200\nedit drop\n", &out).expect("a tile is dropped on the palette");
    let mut seen_section = 0.0f32;
    for _ in 0..60 {
        script::run(&mut sim, "tick 16\n", &out).expect("one frame");
        let s = sim.model.palette_items().into_iter().filter(|i| *i != offer).map(|i| sim.model.presences.k(uxivil_model::model::pal_key(i))).fold(0.0f32, f32::max);
        assert!(s >= seen_section - 0.001, "the arriving section only arrives: {s} after {seen_section}");
        assert_eq!(sim.model.presences.k(uxivil_model::model::pal_key(offer)), 1.0, "the offer stays while the tile arrives");
        assert_eq!(sim.model.geom().pal_rect(offer), at, "and stays where it is");
        seen_section = s;
    }
    assert_eq!(seen_section, 1.0);
}

#[test]
fn a_full_width_title_keeps_the_media_row_one_line_tall() {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 1200\n", &out).expect("panel settled");
    let plain = crate::layout::media_block_h();
    let mut media = stubs::media();
    media.players[0].title = "ダイダイダイダイダイダイダイダイ".into();
    media.players[0].artist = "雨良 Amala".into();
    sim.dispatch(uxivil_model::model::Msg::Media(media));
    script::run(&mut sim, "tick 1200\n", &out).expect("the new title settled");
    let wide = crate::layout::media_block_h();
    assert_eq!(wide, plain, "a title in full width glyphs never grows the media row");
    let title_px = crate::widgets::kit::text_px("ダイ", crate::layout::TEXT);
    let latin_px = crate::widgets::kit::text_px("Da", crate::layout::TEXT);
    assert!(title_px > latin_px, "full width glyphs are measured wider than latin ones: {title_px} vs {latin_px}");
}

#[test]
fn a_tile_dropped_on_the_palette_lands_exactly_on_the_cell_that_is_painted_for_it() {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &out).expect("editor opened");
    let before = sim.shot();
    let spare = sim.model.palette_items();
    script::run(&mut sim, "edit grab 70 208\ntick 200\nedit move 430 190\ntick 200\nedit drop\ntick 1500\n", &out).expect("dropped on the palette");
    let item = sim.model.palette_items().into_iter().find(|i| !spare.contains(i)).expect("the palette holds the dropped item");
    let cell = sim.model.geom().pal_rect(item);
    let after = sim.shot();
    let x0 = (cell.x - 6.0).max(0.0) as u32;
    let y0 = (cell.y - 6.0).max(0.0) as u32;
    let painted = ink_box_in(&after, &before, x0..=(cell.x + cell.w + 6.0) as u32, y0..=(cell.y + cell.h + 6.0) as u32).expect("the cell is painted");
    let (px, py) = (painted.0 as f32, painted.1 as f32);
    assert!((py - cell.y).abs() <= 1.0, "the painted cell starts on the row the drop landed on: painted {py} vs cell {}", cell.y);
    assert!((px - cell.x).abs() <= 1.0, "and on the same column: painted {px} vs cell {}", cell.x);
}

#[test]
fn pressing_a_chip_carries_the_whole_status_tab_and_any_tab_can_take_the_right_end() {
    let mut sim = editing();
    let tab = sim.model.geom().rect(Item::Pill(PillItem::Dash(0)));
    let (x, y) = centre(&sim, PillItem::Wifi);
    sim.move_to(x, y);
    sim.press();
    sim.tick(200);
    assert_eq!(sim.model.held(), Some(Item::Pill(PillItem::Dash(0))), "a press on a chip lifts the tab it lives in");
    let worn = sim.model.chips_on(0);
    assert!(!worn.is_empty() && worn.iter().all(|c| !sim.model.busy(Item::Pill(*c))), "every chip travels inside it, none lifted on its own");
    let (w, h) = sim.model.held_size();
    assert_eq!((w, h), (tab.w, tab.h), "the thing in hand is the whole tab, padding and all");
    let bell = sim.model.geom().rect(Item::Pill(PillItem::Bell));
    sim.move_to(bell.x + bell.w + 2.0, y);
    sim.tick(400);
    sim.release();
    sim.tick(1500);
    let tabs = sim.model.shown_items(uxivil_model::model::Zone::Island);
    assert_eq!(tabs.last(), Some(&Item::Pill(PillItem::Dash(0))), "the tab sits at the right end: {tabs:?}");
    assert_eq!(sim.model.chips_on(0), worn, "and it still wears them in their order");
    let g = sim.model.geom();
    for c in &worn {
        let r = g.rect(Item::Pill(*c));
        let t = g.rect(Item::Pill(PillItem::Dash(0)));
        assert!(r.x >= t.x && r.x + r.w <= t.x + t.w, "{c:?} is drawn inside the tab that moved");
    }
    let (ax, ay) = centre(&sim, PillItem::Apps);
    sim.move_to(ax, ay);
    sim.press();
    sim.tick(200);
    assert_eq!(sim.model.held(), Some(Item::Pill(PillItem::Apps)), "apps is no longer nailed to the left");
    let tab = sim.model.geom().rect(Item::Pill(PillItem::Dash(0)));
    sim.move_to(tab.x + tab.w + 2.0, ay);
    sim.tick(400);
    sim.release();
    sim.tick(1500);
    let tabs = sim.model.shown_items(uxivil_model::model::Zone::Island);
    assert_eq!(tabs.last(), Some(&Item::Pill(PillItem::Apps)), "apps can be the rightmost tab: {tabs:?}");
}

#[test]
fn carrying_a_widget_over_the_palette_opens_a_cell_there_and_the_palette_grows_without_a_jump() {
    let island = PillItem::ALL.iter().map(|i| if *i == PillItem::Clock { format!("-{}", i.name()) } else { i.name().to_string() }).collect();
    let mut sim = Sim::new(&Options { island, ..Options::default() });
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &out).expect("editor opened");
    let rest = crate::views::root::pair_h(&sim.model);
    let card = sim.model.geom().card.h;
    assert!(rest > card, "the palette, not the card, is the taller of the pair, so a section arriving in it has height to add: {rest} against a card of {card}");
    let first = sim.model.palette_sections().into_iter().find(|(_, items)| !items.is_empty()).map(|(name, _)| name);
    assert_eq!(first, Some("Island"), "a spare tab heads the palette, so the widgets section arrives below a section rather than as the first one");
    sim.move_to(150.0, 158.0);
    sim.press();
    sim.move_to(160.0, 170.0);
    sim.tick(200);
    let held = sim.model.held().expect("a block is held once the press has moved past the slop");
    assert!(sim.model.is_on(held));
    sim.move_to(430.0, 300.0);
    let mut heights = vec![rest];
    for _ in 0..40 {
        sim.tick(16);
        heights.push(crate::views::root::pair_h(&sim.model));
    }
    assert!(!sim.model.is_on(held), "over the palette the widget already lives there");
    assert!(sim.model.palette_items().contains(&held), "so the palette shows a cell for it");
    for pair in heights.windows(2) {
        assert!(pair[1] >= pair[0] - 0.01, "the palette only grows while the cell arrives: {heights:?}");
    }
    let grown = *heights.last().unwrap();
    assert!(grown > rest, "a new section made the palette taller");
    sim.move_to(150.0, 200.0);
    let mut back = vec![grown];
    for _ in 0..40 {
        sim.tick(16);
        back.push(crate::views::root::pair_h(&sim.model));
    }
    assert!(sim.model.is_on(held), "back over the card the widget is home again");
    for pair in back.windows(2) {
        assert!(pair[1] <= pair[0] + 0.01, "and the palette only shrinks on the way back: {back:?}");
    }
    assert_eq!(*back.last().unwrap(), rest, "it rests exactly where it started");
    sim.release();
    sim.tick(1500);
    assert!(sim.model.is_on(held));
}

#[test]
fn a_tile_carried_into_the_wide_slot_grows_its_label_in_hand_and_lands_as_the_picture_it_showed() {
    let tiles = ["wifi", "settings", "keyboard", "dnd", "files", "power", "screenshot"].map(str::to_string).to_vec();
    let mut sim = Sim::new(&Options { tiles, ..Options::default() });
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 900\nedit on\ntick 900\n", &out).expect("editor opened");
    let g = sim.model.geom();
    let wide = g.tiles[0].1;
    let narrow = g.tiles[1].1;
    assert!(wide.w > narrow.w + 20.0, "the first slot is the wide one");
    let plain = render::backdrop(sim.shot().width(), sim.shot().height());
    sim.move_to(narrow.center().0, narrow.center().1);
    sim.press();
    sim.tick(200);
    sim.move_to(wide.x + 12.0, wide.center().1);
    let mut widths = Vec::new();
    for _ in 0..50 {
        sim.tick(16);
        widths.push(sim.model.held_size().0);
    }
    for pair in widths.windows(2) {
        assert!(pair[1] >= pair[0] - 0.01, "the tile in hand only widens toward the slot: {widths:?}");
    }
    assert!((widths.last().unwrap() - wide.w).abs() < 0.5, "and ends at the wide slot's width: {widths:?}");
    let (_, gx, gy) = sim.model.ghost().expect("still in hand");
    let held = sim.shot();
    let label_held = ink_box_in(&held, &plain, (gx + wide.h) as u32..=(gx + wide.w) as u32, gy as u32..=(gy + wide.h) as u32).expect("the label is painted in the hand");
    sim.release();
    sim.tick(1500);
    assert!(sim.model.settling().is_none());
    let landed = sim.shot();
    let r = sim.model.geom().tiles[0].1;
    let label_landed = ink_box_in(&landed, &plain, (r.x + r.h) as u32..=(r.x + r.w) as u32, r.y as u32..=(r.y + r.h) as u32).expect("the label is painted at rest");
    let dx = (label_held.0 as i32 - gx as i32) - (label_landed.0 as i32 - r.x as i32);
    assert!(dx.abs() <= 1, "the label sits where the hand showed it: {dx} px off");
    let held_w = label_held.2 - label_held.0;
    let landed_w = label_landed.2 - label_landed.0;
    assert!((held_w as i32 - landed_w as i32).abs() <= 1, "with the same width: {held_w} in hand, {landed_w} at rest");
}

fn busy(sim: &mut Sim) {
    let mut desk = stubs::workspaces();
    desk.workspaces = (1..=6).map(|id| uxivil_core::hyprland::Workspace { id, name: id.to_string(), windows: 1 }).collect();
    sim.dispatch(Msg::Ws(desk));
    let mut tray = stubs::tray();
    let icon = tray.items[0].clone();
    tray.items = (0..3).map(|n| uxivil_core::tray::Item { id: format!(":1.{n}/StatusNotifierItem"), ..icon.clone() }).collect();
    sim.dispatch(Msg::Tray(tray));
    sim.dispatch(Msg::Notif(stubs::notifications()));
    sim.dispatch(Msg::Media(stubs::media()));
}

#[test]
fn an_island_with_every_tab_switched_on_squeezes_rather_than_dropping_one_off_the_end() {
    let every = PillItem::ALL.iter().map(|i| i.name().to_string()).collect();
    let mut sim = Sim::new(&Options { island: every, ..Options::default() });
    busy(&mut sim);
    sim.tick(600);
    let shown = sim.model.shown_pill_items();
    assert!(sim.island_seats().len() > 12, "the island really is loaded: {} items", sim.island_seats().len());
    let (wide, tight) = (crate::views::pill::span(&sim.model, 1.0), crate::views::pill::span(&sim.model, 0.0));
    assert!(wide > crate::layout::SURFACE_W, "the row at its full spacing really is wider than the surface it sits on: {wide} against {}", crate::layout::SURFACE_W);
    assert!(tight <= crate::layout::SURFACE_W, "and fits once it gives up its air, which is the overflow a squeeze is for: {tight}");

    assert_eq!(crate::views::pill::geometry(&sim.model).0.len(), shown.len(), "every tab the island shows has a seat");
    let seats = sim.island_seats();
    for (item, r) in &seats {
        assert!(r.x >= 0.0, "{item:?} starts at {} , off the left edge of the surface", r.x);
        assert!(r.x + r.w <= crate::layout::SURFACE_W, "{item:?} ends at {}, past the right edge at {}", r.x + r.w, crate::layout::SURFACE_W);
        assert!(r.w > 0.0, "{item:?} is drawn with no width at all");
    }
    assert!(crate::views::pill::air(&sim.model) < 1.0, "a row that would not have fitted is the one being squeezed");

    let plain = Sim::new(&Options::default());
    assert_eq!(crate::views::pill::air(&plain.model), 1.0, "an island with room to spare keeps its full spacing");
}

fn ink_band(shot: &tiny_skia::Pixmap, r: uxivil_model::geom::Rect) -> Option<(f32, f32)> {
    let bg = diff::luminance(shot, (r.x + 1.0) as u32, (r.y + 1.0) as u32);
    let (x0, x1) = ((r.x + 1.0) as u32, (r.x + r.w - 1.0) as u32);
    let (y0, y1) = (r.y as u32, (r.y + r.h) as u32);
    diff::ink_rows(shot, x0..=x1, y0..=y1, bg).map(|(top, bottom)| (top as f32, bottom as f32))
}

#[test]
fn every_tab_in_the_island_inks_on_the_same_line() {
    let every = PillItem::ALL.iter().map(|i| i.name().to_string()).collect();
    let mut sim = Sim::new(&Options { island: every, ..Options::default() });
    sim.dispatch(Msg::Tray(stubs::tray()));
    sim.dispatch(Msg::Notif(stubs::notifications()));
    sim.tick(1200);
    let shot = sim.shot();
    let seats = sim.island_seats();
    let mut inked = 0;
    for (item, r) in &seats {
        let Some((top, bottom)) = ink_band(&shot, *r) else { continue };
        inked += 1;
        let mid = (top + bottom) / 2.0;
        let line = r.y + r.h / 2.0;
        assert!((mid - line).abs() <= 1.0, "{} inks between {top} and {bottom}, around {mid}, and the row's line is {line}", item.name());
    }
    assert!(inked > 8, "most tabs ink something: {inked} of {}", seats.len());
}

#[test]
fn a_new_dashboard_is_made_by_carrying_its_cell_onto_the_island_and_putting_it_back_makes_nothing() {
    let mut sim = editing();
    let new = Item::Pill(PillItem::Dash(1));
    assert!(sim.model.palette_items().contains(&new), "the palette offers a new dashboard: {:?}", sim.model.palette_items());
    assert_eq!(sim.model.item_label(new), "New dashboard");
    let carry = |sim: &mut Sim, to: (f32, f32)| {
        let cell = sim.model.geom().pal_rect(new).center();
        sim.dispatch(Msg::EditGrab(cell.0, cell.1));
        sim.tick(200);
        let (ax, ay) = centre(sim, PillItem::Apps);
        sim.dispatch(Msg::EditMove(ax, ay));
        sim.tick(300);
        sim.dispatch(Msg::EditMove(to.0, to.1));
        sim.tick(300);
        sim.dispatch(Msg::EditDrop);
        sim.tick(1500);
    };
    let home = sim.model.geom().pal_rect(new).center();
    carry(&mut sim, home);
    assert!(!sim.model.drag.boards.has(1), "carried back to the palette, nothing is made");
    assert!(sim.model.palette_items().contains(&new), "and the offer is still there");
    assert!(sim.model.nav.showing_board(0));

    let island = centre(&sim, PillItem::Apps);
    carry(&mut sim, island);
    assert!(sim.model.drag.boards.has(1), "dropped on the island, the dashboard is made");
    assert!(sim.model.shown_pill_items().contains(&PillItem::Dash(1)), "with its tab where it was dropped");
    assert!(sim.model.nav.showing_board(1), "and it is the page shown");
    assert!(sim.model.drag.live, "still in the editor, so widgets can be carried straight in");
    assert!(sim.model.drag.boards.get(1).shown().is_empty(), "a new dashboard starts empty");
    assert!(sim.model.palette_items().contains(&Item::Block(uxivil_model::blocks::Block::Tiles)), "every widget waits in the palette for it");
    assert!(sim.model.palette_items().contains(&Item::Pill(PillItem::Dash(2))), "the palette offers the next one: {:?}", sim.model.palette_items());
    assert!(sim.log.iter().any(|l| l.starts_with("run SaveLayout(Dashboard, \"board2\"")), "the new board has its own file");

    sim.dispatch(Msg::GridEdit(false));
    sim.tick(900);
    assert!(!sim.model.drag.pills.all().any(|(i, _)| i == PillItem::Dash(2)), "an offer not taken leaves with the editor");
    let island_saves: Vec<&String> = sim.log.iter().filter(|l| l.starts_with("run SaveLayout(Island")).collect();
    assert!(island_saves.last().is_some_and(|l| l.contains("\"board2\"")), "the made tab is saved: {island_saves:?}");
    assert!(island_saves.iter().all(|l| !l.contains("board3")), "an offer never reaches the island file: {island_saves:?}");
}

fn carry_tab(sim: &mut Sim, from: (f32, f32), to: (f32, f32)) {
    sim.dispatch(Msg::EditGrab(from.0, from.1));
    sim.tick(200);
    let (ax, ay) = centre(sim, PillItem::Apps);
    sim.dispatch(Msg::EditMove(ax, ay));
    sim.tick(300);
    sim.dispatch(Msg::EditMove(to.0, to.1));
    sim.tick(300);
    sim.dispatch(Msg::EditDrop);
    sim.tick(1500);
}

#[test]
fn a_dashboard_put_back_is_unmade_whatever_it_holds() {
    let mut sim = editing();
    let offer = sim.model.geom().pal_rect(Item::Pill(PillItem::Dash(1))).center();
    let island = centre(&sim, PillItem::Apps);
    carry_tab(&mut sim, offer, island);
    assert!(sim.model.nav.showing_board(1));
    let palette = sim.model.geom().palette.center();
    let tab = centre(&sim, PillItem::Dash(1));
    carry_tab(&mut sim, tab, palette);
    assert!(!sim.model.drag.boards.has(1), "an empty dashboard put back is unmade");
    assert!(sim.log.iter().any(|l| l.starts_with("run ResetLayout([\"board2\"])")), "and its file goes with it");
    assert!(sim.model.nav.showing_board(0), "the page it showed falls back to the dashboard");
    let tabs: Vec<Item> = sim.model.palette_items().into_iter().filter(|i| matches!(i, Item::Pill(PillItem::Dash(_)))).collect();
    assert_eq!(tabs.len(), 1, "the palette offers one new dashboard, never two of the same cell: {tabs:?}");

    let offer = sim.model.geom().pal_rect(tabs[0]).center();
    carry_tab(&mut sim, offer, island);
    let PillItem::Dash(n) = tabs[0].pill().unwrap() else { unreachable!() };
    let media = sim.model.geom().pal_rect(Item::Block(uxivil_model::blocks::Block::Media)).center();
    let card = sim.model.geom().card;
    sim.dispatch(Msg::EditGrab(media.0, media.1));
    sim.tick(200);
    sim.dispatch(Msg::EditMove(card.center().0, card.y + 40.0));
    sim.tick(400);
    sim.dispatch(Msg::EditDrop);
    sim.tick(1500);
    assert_eq!(sim.model.drag.boards.get(n).shown(), vec![uxivil_model::blocks::Block::Media], "the widget is on the new dashboard");
    let tab = centre(&sim, PillItem::Dash(n));
    carry_tab(&mut sim, tab, palette);
    assert!(!sim.model.drag.boards.has(n), "a dashboard holding a widget is unmade like an empty one");
    assert!(sim.log.iter().any(|l| l == &format!("run ResetLayout([\"board{}\"])", n + 1)), "and its file goes with it");
    let tabs: Vec<Item> = sim.model.palette_items().into_iter().filter(|i| matches!(i, Item::Pill(PillItem::Dash(_)))).collect();
    assert_eq!(tabs.len(), 1, "the palette still offers one new dashboard and nothing beside it: {tabs:?}");
}

fn drawn_island(sim: &Sim) -> (Vec<(PillItem, f32, f32)>, Vec<(u8, PillItem, f32, f32)>) {
    let m = &sim.model;
    let g = m.geom();
    let tabs = g.pill.iter().map(|(i, r)| (*i, r.x + m.offset(Item::Pill(*i)).0, r.x + m.offset(Item::Pill(*i)).0 + r.w)).collect();
    let chips = g
        .chips
        .iter()
        .map(|(n, c, r)| {
            let x = r.x + m.offset(Item::Pill(PillItem::Dash(*n))).0 + m.chip_offset(*n, *c);
            (*n, *c, x, x + r.w)
        })
        .collect();
    (tabs, chips)
}

#[test]
fn entering_and_leaving_the_editor_never_draws_one_island_item_over_another() {
    for position in ["top", "bottom"] {
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        let out = std::env::temp_dir();
        script::run(&mut sim, "media paused\nopen panel\ntick 900\n", &out).expect("the panel opens with the player paused");
        assert!(!sim.model.shown_pill_items().contains(&PillItem::Music), "a paused player's chip waits outside the editor");
        for step in ["edit on", "edit off"] {
            script::run(&mut sim, step, &out).expect("the editor toggles");
            for frame in 0..60 {
                sim.tick(16);
                let (tabs, chips) = drawn_island(&sim);
                for w in tabs.windows(2) {
                    assert!(w[1].1 >= w[0].2 - 0.5, "docked at the {position}, frame {frame} after `{step}`: {:?} is drawn over {:?}", w[1], w[0]);
                }
                for w in chips.windows(2).filter(|w| w[0].0 == w[1].0) {
                    assert!(w[1].2 >= w[0].3 - 0.5, "docked at the {position}, frame {frame} after `{step}`: {:?} is drawn over {:?}", w[1], w[0]);
                }
                for c in &chips {
                    let head = tabs.iter().find(|(i, _, _)| *i == PillItem::Dash(c.0)).expect("the tab that wears it");
                    assert!(c.2 >= head.1 - 0.5 && c.3 <= head.2 + 0.5, "docked at the {position}, frame {frame} after `{step}`: {c:?} is drawn outside its tab {head:?}");
                }
            }
        }
        assert!(sim.model.shown_pill_items().iter().all(|i| *i != PillItem::Music), "and the idle chip is gone again once the editor closed");
    }
}

fn desk(list: &[(i32, u32)], active: i32) -> uxivil_core::hyprland::State {
    let workspaces = list.iter().map(|(id, windows)| uxivil_core::hyprland::Workspace { id: *id, name: id.to_string(), windows: *windows }).collect();
    uxivil_core::hyprland::State { workspaces, active, ..stubs::workspaces() }
}

fn seat(sim: &Sim, item: PillItem) -> uxivil_model::geom::Rect {
    sim.island_seats().into_iter().find(|(i, _)| *i == item).map(|(_, r)| r).unwrap_or_else(|| panic!("the island seats {item:?}"))
}

fn margin_right(sim: &mut Sim, r: uxivil_model::geom::Rect) -> f32 {
    let shot = sim.shot();
    let bg = diff::luminance(&shot, (r.x + 1.0) as u32, (r.y + 1.0) as u32);
    let (_, right) = diff::ink_width(&shot, r.x as u32..=(r.x + r.w) as u32, r.y as u32..=(r.y + r.h) as u32, |_, _| bg).expect("the seat draws something");
    r.x + r.w - right
}

#[test]
fn the_workspace_dots_seat_glides_with_a_dot_that_comes_or_goes_instead_of_snapping() {
    let cases = [
        ("leaving an empty workspace for a busy one", desk(&[(1, 0), (2, 4), (3, 2)], 1), desk(&[(2, 4), (3, 2)], 2)),
        ("opening a new workspace", desk(&[(2, 4), (3, 2)], 2), desk(&[(1, 0), (2, 4), (3, 2)], 1)),
    ];
    let item = PillItem::Workspaces;
    for (what, before, after) in cases {
        let island = ["apps", "workspaces", "clock"].map(String::from).to_vec();
        let mut sim = Sim::new(&Options { island, ..Options::default() });
        sim.dispatch(Msg::Ws(before));
        sim.tick(1500);
        let from = seat(&sim, item);
        let hug = margin_right(&mut sim, from);
        sim.dispatch(Msg::Ws(after));
        let mut widths = Vec::new();
        for frame in 0..40 {
            sim.tick(16);
            let r = seat(&sim, item);
            let gap = margin_right(&mut sim, r);
            assert!((gap - hug).abs() <= 1.0, "{what}, frame {frame}: the seat ends {gap:.1} px after what it draws, not {hug:.1} px as at rest");
            widths.push(r.w);
        }
        assert!(!sim.model.animating(), "{what}: settles within the frames watched");
        let to = *widths.last().unwrap();
        let total = (to - from.w).abs();
        assert!(total > 0.0, "{what}: the seat changes width at all: {} then {widths:?}", from.w);
        let mut last = from.w;
        for w in &widths {
            assert!((w - last) * (to - from.w) >= 0.0, "{what}: the seat only ever moves toward its new width: {} then {widths:?}", from.w);
            assert!((w - last).abs() <= total / 2.0, "{what}: no single frame carries most of the change: {} then {widths:?}", from.w);
            last = *w;
        }
    }
}

