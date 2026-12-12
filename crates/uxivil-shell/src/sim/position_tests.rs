use super::*;
use super::island_tests::ink_box_in;
use uxivil_model::model::Msg;
use uxivil_model::nav::Page;

const SLACK: i64 = 8;

fn docked(position: &str) -> Sim {
    Sim::new(&Options { position: position.into(), ..Options::default() })
}

fn out_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uxivil-sim-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("out dir");
    dir
}

fn drawn(sim: &mut Sim) -> (u32, u32, u32, u32) {
    let shot = sim.shot();
    let plain = render::backdrop(SURFACE_W, SURFACE_H);
    ink_box_in(&shot, &plain, 0..=SURFACE_W - 1, 0..=SURFACE_H - 1).expect("the shell paints something")
}

fn states() -> Vec<(&'static str, Vec<Msg>)> {
    vec![
        ("idle", vec![]),
        ("root", vec![Msg::Ipc(uxivil_model::ipc::Command::OpenPanel)]),
        ("calendar", vec![Msg::Ipc(uxivil_model::ipc::Command::OpenPage(Page::Cal))]),
        ("settings", vec![Msg::Ipc(uxivil_model::ipc::Command::OpenPage(Page::Settings))]),
        ("edit", vec![Msg::Ipc(uxivil_model::ipc::Command::OpenPanel), Msg::GridEdit(true)]),
        (
            "popups",
            vec![Msg::Notif(uxivil_core::notify::Notifications {
                available: true,
                paused: false,
                waiting: 0,
                items: vec![stubs::popup_with_actions(9), stubs::popup_with_actions(10)],
            })],
        ),
    ]
}

#[test]
fn everything_the_shell_draws_hangs_from_the_edge_it_is_docked_to() {
    let out = out_dir("position");
    for (name, msgs) in states() {
        let mut boxes = Vec::new();
        for position in ["top", "bottom"] {
            let mut sim = docked(position);
            sim.tick(4000);
            for msg in msgs.clone() {
                sim.dispatch(msg);
            }
            sim.tick(2000);
            sim.write_shot(&out.join(format!("{name}-{position}.png"))).expect("shot");
            boxes.push(drawn(&mut sim));
        }
        let (top, bottom) = (boxes[0], boxes[1]);
        let far = SURFACE_H as i64 - 1;
        assert!(((far - bottom.3 as i64) - top.1 as i64).abs() < SLACK, "{name}: the bottom edge keeps {} clear where the top edge keeps {}", far - bottom.3 as i64, top.1);
        assert!(((far - bottom.1 as i64) - top.3 as i64).abs() < SLACK, "{name}: the far end of the docked shell is not mirrored: {} against {}", far - bottom.1 as i64, top.3);
        assert!((top.0 as i64 - bottom.0 as i64).abs() <= 2 && (top.2 as i64 - bottom.2 as i64).abs() <= 2, "{name}: docking moves the shell up and down, never sideways: {:?} against {:?}", (top.0, top.2), (bottom.0, bottom.2));
    }
}

#[test]
fn a_card_at_the_bottom_hangs_one_gap_above_the_bar_the_way_it_hangs_below_it_at_the_top() {
    for (name, msgs) in states() {
        let mut sim = docked("bottom");
        sim.tick(4000);
        for msg in msgs.clone() {
            sim.dispatch(msg);
        }
        sim.tick(2000);
        let g = crate::views::root::geometry(&sim.model);
        if !sim.model.nav.is_open() {
            continue;
        }
        let gap = SURFACE_H as f32 - crate::layout::BAR - (g.card.y + g.card.h);
        assert!((gap - crate::layout::CARD_GAP).abs() < 0.51, "{name}: the card sits {gap} above the bar, not one card gap");
    }
}

#[test]
fn an_island_tab_is_hit_where_it_is_drawn_at_either_edge() {
    for position in ["top", "bottom"] {
        let mut sim = docked(position);
        sim.tick(4000);
        let g = sim.model.geom();
        let (_, r) = g.pill.iter().find(|(i, _)| *i == uxivil_model::pill_items::PillItem::Bell).copied().expect("the island lists the bell");
        let (x, y) = r.center();
        sim.click(x, y);
        sim.tick(1200);
        assert!(sim.model.nav.showing(Page::Notif), "{position}: a tap where the bell is drawn opens notifications");
    }
}

#[test]
fn every_page_reaches_rest_and_only_a_running_clock_keeps_the_shell_ticking() {
    for position in ["top", "bottom"] {
        for page in Page::ALL {
            let mut sim = docked(position);
            sim.tick(4000);
            sim.dispatch(Msg::Ipc(uxivil_model::ipc::Command::OpenPage(page)));
            sim.tick(4000);
            assert_eq!(sim.model.in_motion(), None, "{position}: the {} page never settles", page.label());
        }
        let mut sim = docked(position);
        sim.tick(4000);
        sim.dispatch(Msg::Ipc(uxivil_model::ipc::Command::OpenPanel));
        sim.dispatch(Msg::GridEdit(true));
        sim.tick(4000);
        assert_eq!(sim.model.in_motion(), Some("media"), "{position}: at root only the playing track keeps time");
    }
}

#[test]
fn every_editor_target_lies_inside_the_surface_it_is_drawn_on_at_either_edge() {
    use crate::layout as l;
    let plain = render::backdrop(SURFACE_W, SURFACE_H);
    let layouts = [(Vec::new(), Vec::new()), (vec!["wifi".to_string(), "-screenshot".into(), "-files".into()], vec!["volume".to_string(), "tiles".into()])];
    for (tiles, blocks) in layouts {
    for position in ["top", "bottom"] {
        let mut sim = Sim::new(&Options { position: position.into(), tiles: tiles.clone(), blocks: blocks.clone(), ..Options::default() });
        sim.tick(4000);
        sim.dispatch(Msg::Ipc(uxivil_model::ipc::Command::OpenPanel));
        sim.dispatch(Msg::GridEdit(true));
        sim.tick(4000);
        let g = crate::views::root::geometry(&sim.model);
        let shot = sim.shot();
        let column = |r: &uxivil_model::geom::Rect| {
            let (x0, x1) = ((r.x + l::PAD) as u32, (r.x + r.w - l::PAD) as u32);
            let off_bar = if position == "bottom" { 0..=SURFACE_H - l::BAR as u32 - 1 } else { l::BAR as u32..=SURFACE_H - 1 };
            ink_box_in(&shot, &plain, x0..=x1, off_bar).expect("the column paints something")
        };
        let inside = |what: &str, r: &uxivil_model::geom::Rect, (_, y0, _, y1): (u32, u32, u32, u32)| {
            assert!(
                r.y + SLACK as f32 >= y0 as f32 && r.y + r.h <= y1 as f32 + SLACK as f32,
                "{position}: {what} is hit at y {}..{} but its surface is drawn at y {y0}..{y1}",
                r.y,
                r.y + r.h
            );
        };
        let card = column(&g.card);
        inside("the card", &g.card, card);
        for (t, r) in &g.tiles {
            inside(&format!("tile {t:?}"), r, card);
        }
        for (b, r) in &g.blocks {
            inside(&format!("block {b:?}"), r, card);
        }
        let palette = column(&g.palette);
        inside("the palette", &g.palette, palette);
        for (item, r) in &g.pal {
            inside(&format!("palette item {item:?}"), r, palette);
        }
    }
    }
}
