use super::*;
use crate::layout as l;
use uxivil_model::nav::Page;
use uxivil_model::pill_items::PillItem;
use diff::{diff, pixel};
use uxivil_model::geom::Rect;

fn out_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uxivil-sim-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("out dir");
    dir
}

fn settle(sim: &mut Sim) {
    let mut frames = 0;
    while sim.model.animating() {
        sim.tick(FRAME_MS);
        frames += 1;
        assert!(frames < 2000, "never settled: {:?}", sim.model.in_motion());
    }
}

fn tray_rect(sim: &Sim) -> Option<Rect> {
    sim.model.geom().pill.iter().find(|(i, _)| *i == PillItem::Tray).map(|(_, r)| *r)
}

fn with_tray(feed: uxivil_core::tray::Tray) -> Sim {
    let mut sim = Sim::new(&Options::default());
    sim.dispatch(Msg::Tray(feed));
    settle(&mut sim);
    sim
}

fn ink_columns(shot: &tiny_skia::Pixmap, r: Rect) -> Vec<(u32, u32)> {
    let bg = pixel(shot, (r.x + 1.0) as u32, (r.y + r.h / 2.0) as u32);
    let inked = |x: u32| ((r.y as u32)..=((r.y + r.h) as u32)).any(|y| diff(pixel(shot, x, y), bg) > 40);
    let mut runs = Vec::new();
    let mut open: Option<u32> = None;
    for x in (r.x as u32)..=((r.x + r.w) as u32) {
        match (inked(x), open) {
            (true, None) => open = Some(x),
            (false, Some(start)) => {
                runs.push((start, x - 1));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(start) = open {
        runs.push((start, (r.x + r.w) as u32));
    }
    runs
}

#[test]
fn the_tray_tab_draws_one_face_per_item_centred_on_the_slot_it_measured_for_it() {
    let out = out_dir("tray");
    let mut sim = with_tray(stubs::tray());
    let r = tray_rect(&sim).expect("two live items put the tray in the island");
    assert_eq!(r.w, crate::views::pill::item_px(&sim.model, PillItem::Tray), "the island rect is the measured width");
    let shot = sim.shot();
    render::save_png(&shot, &out.join("island.png")).expect("png");
    let runs = ink_columns(&shot, r);
    assert_eq!(runs.len(), 2, "one ink run per item inside the tab: {runs:?}");
    for (i, (x0, x1)) in runs.iter().enumerate() {
        let slot = r.x + l::PILL_BTN_PAD + i as f32 * (l::STATUS_ICON + l::STATUS_GAP);
        let centre = slot + l::STATUS_ICON / 2.0;
        let mid = (*x0 as f32 + *x1 as f32 + 1.0) / 2.0;
        assert!((mid - centre).abs() <= 1.0, "item {i} inks around {mid}, its slot is centred on {centre}");
        assert!((*x1 - *x0 + 1) as f32 <= l::STATUS_ICON, "item {i} stays inside its icon box: {x0}..={x1}");
    }
    assert!(runs[0].0 as f32 >= r.x + l::PILL_BTN_PAD - 0.5, "the first face sits one button pad in from the tab edge, like the status chips");
}

#[test]
fn the_tray_tab_takes_no_room_with_nothing_to_show_and_exactly_one_slot_per_item() {
    let empty = uxivil_core::tray::Tray { available: true, items: Vec::new() };
    let sim = with_tray(empty);
    assert!(tray_rect(&sim).is_none(), "an empty tray is not drawn");
    let mut one = stubs::tray();
    one.items.truncate(1);
    let sim = with_tray(one);
    let single = tray_rect(&sim).expect("one item").w;
    let sim = with_tray(stubs::tray());
    let double = tray_rect(&sim).expect("two items").w;
    assert_eq!(double - single, l::STATUS_ICON + l::STATUS_GAP, "each item adds one icon and one gap");
    assert_eq!(single, l::STATUS_ICON + 2.0 * l::PILL_BTN_PAD, "one item is one icon inside the tab pads");
}

#[test]
fn a_tray_item_arriving_or_leaving_moves_the_tab_edge_one_way_without_a_snap() {
    let mut sim = Sim::new(&Options { anim_scale: 6.0, ..Options::default() });
    let mut one = stubs::tray();
    one.items.truncate(1);
    sim.dispatch(Msg::Tray(one.clone()));
    settle(&mut sim);
    let single = tray_rect(&sim).expect("one item").w;
    sim.dispatch(Msg::Tray(stubs::tray()));
    let mut last = single;
    let mut frames = 0;
    while sim.model.animating() {
        sim.tick(FRAME_MS);
        frames += 1;
        assert!(frames < 2000, "never settled");
        let w = tray_rect(&sim).expect("the tab stays while an item grows").w;
        assert!(w >= last - 0.01, "the tab never shrinks while an item arrives: {last} -> {w}");
        assert!(w - last <= 4.0, "the tab grows a few pixels a frame, never in one jump: {last} -> {w}");
        last = w;
    }
    assert_eq!(last, single + l::STATUS_ICON + l::STATUS_GAP, "it rests on exactly one more slot");
    sim.dispatch(Msg::Tray(one));
    let mut frames = 0;
    while sim.model.animating() {
        sim.tick(FRAME_MS);
        frames += 1;
        assert!(frames < 2000, "never settled");
        let w = tray_rect(&sim).expect("the tab stays while an item leaves").w;
        assert!(w <= last + 0.01, "the tab never grows while an item leaves: {last} -> {w}");
        last = w;
    }
    assert_eq!(last, single, "and rests back on one slot");
}

#[test]
fn a_right_press_on_a_tray_icon_opens_its_menu_as_a_page_and_a_left_press_activates_it() {
    let out = out_dir("tray-menu");
    let mut sim = with_tray(stubs::tray());
    let r = tray_rect(&sim).expect("tray");
    let dot = (r.x + l::PILL_BTN_PAD + l::STATUS_ICON / 2.0, r.y + r.h / 2.0);
    sim.move_to(dot.0, dot.1);
    sim.tick(600);
    sim.click(dot.0, dot.1);
    sim.tick(300);
    assert!(sim.log.iter().any(|l| l.contains("TrayActivate") && l.contains(stubs::TRAY_DOT)), "a left press asks the item to activate: {:?}", sim.log);
    assert!(sim.model.nav.page().is_none(), "and opens no page");
    sim.right_click(dot.0, dot.1);
    sim.tick(1500);
    assert!(sim.model.nav.showing(Page::Tray), "a right press opens the item's menu page");
    assert_eq!(sim.model.tray_menu_title(), "Dot", "titled after the item");
    assert_eq!(sim.model.tray_menu_entries().len(), stubs::tray_menu().len(), "with every row the item offered");
    sim.write_shot(&out.join("menu.png")).expect("png");
    let letter = (r.x + l::PILL_BTN_PAD + l::STATUS_ICON + l::STATUS_GAP + l::STATUS_ICON / 2.0, dot.1);
    sim.dispatch(Msg::Back);
    sim.tick(1500);
    sim.right_click(letter.0, letter.1);
    sim.tick(300);
    assert!(sim.model.nav.page().is_none(), "an item without a menu opens nothing on a right press");
}

fn island_strip(shot: &tiny_skia::Pixmap) -> Vec<u8> {
    let rows = 0..(crate::layout::BAR as u32);
    rows.flat_map(|y| (0..shot.width()).map(move |x| (x, y))).flat_map(|(x, y)| diff::pixel(shot, x, y)).collect()
}

#[test]
fn a_two_digit_notification_count_is_drawn_at_its_full_width_on_the_first_frame() {
    let mut sim = Sim::new(&Options::default());
    sim.tick(1500);
    for n in [9u32, 10, 99] {
        sim.dispatch(Msg::Notif(stubs::many_notifications(n)));
        let first = island_strip(&sim.shot());
        for _ in 0..40 {
            sim.tick(16);
        }
        let settled = island_strip(&sim.shot());
        assert!(first == settled, "the count {n} is drawn differently on the frame it arrives than once everything has settled");
    }

    sim.dispatch(Msg::Notif(stubs::many_notifications(9)));
    sim.tick(600);
    let nine = sim.shot();
    sim.dispatch(Msg::Notif(stubs::many_notifications(10)));
    sim.tick(600);
    let ten = sim.shot();
    assert!(island_strip(&nine) != island_strip(&ten), "ten does not draw the same as nine, so the second digit really is there");
}
