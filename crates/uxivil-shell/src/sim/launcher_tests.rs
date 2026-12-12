use super::*;
use super::tests::{assert_monotonic, card_height};
use uxivil_core::hyprland;
use uxivil_model::ipc::Command;
use uxivil_model::nav::Page;
use crate::layout as l;

fn sim() -> Sim {
    Sim::new(&Options::default())
}

const ROW: f32 = crate::layout::APP_CELL + crate::layout::APP_GRID_GAP;
const EXTRA_ROW: f32 = crate::layout::APPS_ROW_H + crate::layout::APPS_ROW_GAP;
const SEARCH_ROW: f32 = crate::layout::HEADER_H + crate::layout::HEADER_GAP;

fn frames_until_settled(sim: &mut Sim) -> Vec<f32> {
    let mut frames = vec![card_height(&sim.shot())];
    while sim.model.animating() {
        sim.tick(FRAME_MS);
        frames.push(card_height(&sim.shot()));
        assert!(frames.len() < 400, "the launcher never settled: {frames:?}");
    }
    frames
}

fn assert_moves_a_row_at_a_time(frames: &[f32], row: f32, label: &str) {
    assert_monotonic(frames, label);
    for pair in frames.windows(2) {
        let step = (pair[0] - pair[1]).abs();
        assert!(step < row, "{label}: the card moved {step}px in one frame, a whole row is {row}px: {frames:?}");
    }
}

fn win(address: &str, title: &str) -> hyprland::Window {
    hyprland::Window { address: address.into(), class: "app".into(), title: title.into(), workspace_id: 1, focused: false, pid: 0 }
}

fn three_windows() -> hyprland::State {
    let mut state = stubs::workspaces();
    state.windows = vec![win("0x11", "Alpha Quokka"), win("0x12", "Alpha Wombat"), win("0x13", "Alpha Zebra")];
    state
}

#[test]
fn every_keystroke_moves_the_card_monotonically_to_its_new_rest_height_never_a_row_in_one_frame() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Apps)));
    sim.settle();
    let full = card_height(&sim.shot());

    let mut typed = String::new();
    for ch in "music".chars() {
        typed.push(ch);
        sim.dispatch(Msg::Ipc(Command::AppsQuery(typed.clone())));
        let frames = frames_until_settled(&mut sim);
        assert_moves_a_row_at_a_time(&frames, ROW, &format!("card height after typing {typed:?}"));
    }

    let narrowed = card_height(&sim.shot());
    assert_eq!(full - narrowed, ROW - SEARCH_ROW, "one app left is one row less and the search row more: {full} -> {narrowed}");
}

#[test]
fn a_leaving_row_and_the_arriving_search_row_move_the_card_in_lockstep() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Apps)));
    sim.settle();
    let full = card_height(&sim.shot());

    sim.dispatch(Msg::Ipc(Command::AppsQuery("m".into())));
    let frames = frames_until_settled(&mut sim);
    assert_moves_a_row_at_a_time(&frames, ROW, "card height while a row leaves under the arriving search row");
    assert!(frames.len() > 4, "the hand-over takes several frames, not a cut: {frames:?}");
    assert_eq!(full - frames[frames.len() - 1], ROW - SEARCH_ROW, "{frames:?}");
}

#[test]
fn clearing_the_search_grows_the_grid_back_a_row_at_a_time_never_a_jump() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Apps)));
    sim.dispatch(Msg::Ipc(Command::AppsQuery("music".into())));
    sim.settle();
    let narrowed = card_height(&sim.shot());

    sim.dispatch(Msg::Ipc(Command::AppsQuery(String::new())));
    let frames = frames_until_settled(&mut sim);
    assert_moves_a_row_at_a_time(&frames, ROW, "card height while clearing the search back to all apps");

    let full = card_height(&sim.shot());
    assert_eq!(full - narrowed, ROW - SEARCH_ROW, "all six apps come back as one row more and the search row less: {narrowed} -> {full}");
}

#[test]
fn window_rows_narrow_from_three_to_one_and_widen_back_a_row_at_a_time() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Apps)));
    sim.dispatch(Msg::Ws(three_windows()));
    sim.dispatch(Msg::Ipc(Command::AppsQuery("alpha".into())));
    sim.settle();
    assert_eq!(sim.model.launcher.windows.len(), 3, "the query matches all three stub windows");
    let full = card_height(&sim.shot());

    sim.dispatch(Msg::Ipc(Command::AppsQuery("alpha q".into())));
    let frames = frames_until_settled(&mut sim);
    assert_eq!(sim.model.launcher.windows.len(), 1, "only Alpha Quokka still matches");
    assert_moves_a_row_at_a_time(&frames, EXTRA_ROW, "window rows narrowing from three to one");
    let narrowed = card_height(&sim.shot());
    assert!(narrowed < full, "the card is shorter with one window row instead of three: {full} -> {narrowed}");

    sim.dispatch(Msg::Ipc(Command::AppsQuery("alpha ".into())));
    let frames = frames_until_settled(&mut sim);
    assert_eq!(sim.model.launcher.windows.len(), 3, "deleting the last character brings all three back");
    assert_moves_a_row_at_a_time(&frames, EXTRA_ROW, "window rows widening from one back to three");
    assert_eq!(card_height(&sim.shot()), full, "the card returns to its three-row height");
}

fn same(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> bool {
    a.data() == b.data()
}

#[test]
fn resting_the_cursor_on_a_grid_cell_settles_instead_of_flickering_every_frame() {
    let hovered = |m: &Model, page: Page| match page {
        Page::Files => m.files.hover.is_some(),
        _ => m.hover.slot.is_some(),
    };
    for page in [Page::Apps, Page::Files] {
        let mut sim = sim();
        let out = std::env::temp_dir();
        script::run(&mut sim, &format!("open {}\ntick 1500\n", page.label().to_lowercase()), &out).unwrap_or_else(|e| panic!("{page:?}: {e}"));
        let mut found = None;
        for step in 0..40 {
            let y = crate::layout::CARD_TOP + 20.0 + step as f32 * 6.0;
            sim.move_to(crate::layout::SOLO_X + 45.0, y);
            sim.tick(FRAME_MS);
            sim.tick(FRAME_MS);
            if hovered(&sim.model, page) {
                found = Some(y);
                break;
            }
        }
        let y = found.unwrap_or_else(|| panic!("{page:?}: no cell was found to hover, so this would prove nothing"));
        let mut ticks = 0;
        while sim.model.animating() && ticks < 400 {
            sim.tick(FRAME_MS);
            ticks += 1;
        }
        assert!(ticks < 400, "{page:?}: hovering the cell at {y} never settled");
        assert!(hovered(&sim.model, page), "{page:?}: the cursor left the cell while settling");
        let held = sim.shot();
        for n in 0..40 {
            sim.tick(FRAME_MS);
            assert!(same(&held, &sim.shot()), "{page:?}: the cursor has not moved, yet frame {n} after settling is drawn differently");
            assert!(!sim.model.animating(), "{page:?}: the cursor has not moved, yet frame {n} asks for another");
        }
    }
}

fn dots_strip(shot: &tiny_skia::Pixmap, card_bottom: u32) -> Vec<u8> {
    let rows = card_bottom.saturating_sub(48)..card_bottom;
    rows.flat_map(|y| (0..shot.width()).map(move |x| (x, y))).flat_map(|(x, y)| diff::pixel(shot, x, y)).collect()
}

#[test]
fn the_page_indicator_moves_with_the_pages_instead_of_jumping_when_they_land() {
    let mut sim = sim();
    let out = std::env::temp_dir();
    script::run(&mut sim, "open apps\ntick 1500\n", &out).expect("the launcher opens");
    sim.dispatch(Msg::AppsLoaded(stubs::many_apps(60)));
    sim.tick(1500);
    while sim.model.animating() {
        sim.tick(FRAME_MS);
    }
    assert!(sim.model.app_pages() > 1, "sixty apps fill more than one page");

    let bottom = (crate::layout::CARD_TOP + card_height(&sim.shot())) as u32;
    let before = dots_strip(&sim.shot(), bottom);
    sim.dispatch(Msg::AppsPage(1));
    let mut between = 0;
    for _ in 0..200 {
        sim.tick(FRAME_MS);
        let now = dots_strip(&sim.shot(), bottom);
        if now != before {
            between += 1;
        }
        if !sim.model.animating() {
            break;
        }
    }
    let after = dots_strip(&sim.shot(), bottom);
    assert!(after != before, "the indicator ended up somewhere else");
    assert!(between > 3, "the indicator changed on only {between} frames, so it jumped when the page landed rather than travelling with it");
}

const SORTS_LAST_AND_WRAPS: &str = "zz a extremely long application name that certainly wraps across several lines";
const EDGE_SLACK: u32 = 2;

fn apps_whose_last_name_wraps(n: usize) -> Vec<uxivil_core::apps::App> {
    let mut apps = stubs::many_apps(n);
    apps.last_mut().expect("a listing to name").name = SORTS_LAST_AND_WRAPS.into();
    apps
}

fn ink_outside_the_card(shot: &tiny_skia::Pixmap) -> Vec<(u32, u32)> {
    let plain = render::backdrop(shot.width(), shot.height());
    let left = crate::layout::SOLO_X as u32;
    let right = left + crate::layout::PANEL_W as u32;
    let top = crate::layout::CARD_TOP as u32;
    let bottom = top + card_height(shot) as u32;
    let past = |x: u32, y: u32| x + EDGE_SLACK < left || x > right + EDGE_SLACK || y > bottom + EDGE_SLACK;
    ((top + EDGE_SLACK)..shot.height())
        .flat_map(|y| (0..shot.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| past(x, y))
        .filter(|&(x, y)| diff::diff(diff::pixel(shot, x, y), diff::pixel(&plain, x, y)) > 8)
        .collect()
}

#[test]
fn a_name_that_grows_when_pointed_at_is_cut_off_by_the_card_like_everything_else_on_it() {
    let mut sim = sim();
    let out = std::env::temp_dir();
    script::run(&mut sim, "open apps\ntick 1500\n", &out).expect("the launcher opens");
    sim.dispatch(Msg::AppsLoaded(apps_whose_last_name_wraps(l::APPS_PER_PAGE)));
    sim.tick(1500);
    while sim.model.animating() {
        sim.tick(FRAME_MS);
    }
    let resting = ink_outside_the_card(&sim.shot()).len();

    sim.dispatch(Msg::HoverApp(l::APPS_PER_PAGE - 1, true));
    sim.tick(FRAME_MS);
    sim.tick(FRAME_MS);
    sim.tick(300);
    assert_eq!(sim.model.hover.slot, Some(l::APPS_PER_PAGE - 1), "the long name in the bottom row is the one being pointed at");
    let grown = ink_outside_the_card(&sim.shot());
    assert!(
        grown.len() <= resting,
        "a name that grows out of its cell is still the card's to cut off, not the desktop's to wear: {} pixels past the card against {resting} at rest, from {:?}",
        grown.len(),
        grown.first()
    );
}

#[test]
fn narrowing_the_query_fades_the_cells_it_drops_rather_than_blinking_the_whole_grid() {
    let mut sim = Sim::new(&Options { anim_scale: 8.0, ..Options::default() });
    sim.dispatch(Msg::Ws(uxivil_core::hyprland::State { windows: Vec::new(), ..stubs::workspaces() }));
    sim.dispatch(Msg::Ipc(Command::TogglePage(Page::Apps)));
    sim.tick(900);
    let grid_ink = |sim: &mut Sim| {
        let shot = sim.shot();
        let card = diff::pixel(&shot, 140, 168);
        (110u32..166).flat_map(|y| (140u32..420).map(move |x| (x, y))).filter(|&(x, y)| diff::diff(diff::pixel(&shot, x, y), card) > 18).count()
    };

    sim.dispatch(Msg::Ipc(Command::AppsQuery("f".into())));
    sim.tick(1600);
    let wide = sim.model.app_hits().len();
    let full = grid_ink(&mut sim);

    sim.dispatch(Msg::Ipc(Command::AppsQuery("fir".into())));
    sim.tick(80);
    let mid = grid_ink(&mut sim);
    sim.tick(1600);
    let narrow = sim.model.app_hits().len();
    let few = grid_ink(&mut sim);

    assert!(narrow < wide, "the narrower query really drops cells: {wide} -> {narrow}");
    assert!(few < full, "and the grid ends up carrying less: {full}px -> {few}px");
    assert!(mid > few, "a moment in, the cells it dropped are still there fading: {mid}px against {few}px settled");
    assert!(mid < full, "and already on their way out: {mid}px against {full}px before");
}

fn launcher_at(position: &str, page: usize) -> Sim {
    let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
    script::run(&mut sim, "open apps\ntick 1500\n", &std::env::temp_dir()).expect("the launcher opens");
    sim.dispatch(Msg::AppsLoaded(stubs::many_apps(l::APPS_PER_PAGE + l::APPS_COLS + 1)));
    sim.settle();
    sim.dispatch(Msg::AppsGoto(page));
    sim.settle();
    assert_eq!(sim.model.launcher.page.get(), page, "{position}: the launcher rests on page {page}");
    sim
}

fn lit_by_arriving(position: &str, page: usize, x: f32, y: f32) -> Option<usize> {
    let mut sim = launcher_at(position, page);
    sim.move_to(x, y);
    sim.tick(FRAME_MS);
    sim.tick(FRAME_MS);
    sim.model.hover.slot
}

#[test]
fn a_page_turned_under_a_resting_pointer_lights_what_a_pointer_arriving_there_would_light_on_either_dock() {
    let x = l::SOLO_X + 45.0;
    let mut wrong = Vec::new();
    for position in ["top", "bottom"] {
        for (from, to, dy) in [(0usize, 1usize, -120.0f32), (1, 0, 120.0)] {
            let mut probe = launcher_at(position, from);
            let mut spans: Vec<(usize, f32, f32)> = Vec::new();
            let mut y = 0.0;
            while y < SURFACE_H as f32 {
                probe.move_to(x, y);
                probe.tick(FRAME_MS);
                if let Some(slot) = probe.model.hover.slot {
                    match spans.iter_mut().find(|(s, _, _)| *s == slot) {
                        Some(span) => span.2 = y,
                        None => spans.push((slot, y, y)),
                    }
                }
                y += 4.0;
            }
            assert!(spans.len() >= 2, "{position}, page {from}: the probe found {} cells to rest on, so this would prove little", spans.len());
            for (slot, top, bottom) in spans {
                let y = (top + bottom) / 2.0;
                let mut sim = launcher_at(position, from);
                sim.move_to(x, y);
                sim.tick(FRAME_MS);
                sim.tick(FRAME_MS);
                assert_eq!(sim.model.hover.slot, Some(slot), "{position}: the pointer rests on slot {slot} before the page turns");
                sim.wheel(x, y, dy);
                sim.settle();
                assert_eq!(sim.model.launcher.page.get(), to, "{position}: the wheel turned the page");
                let truth = lit_by_arriving(position, to, x, y);
                if sim.model.hover.slot != truth {
                    wrong.push(format!("{position}, page {from} to {to}, resting at y {y} on slot {slot}: lit {:?}, under the pointer {truth:?}", sim.model.hover.slot));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "the card changed height under a pointer that never moved, and what is lit must be what is under it: {wrong:#?}");
}

fn launcher_docked(position: &str, page: usize) -> Sim {
    let mut sim = launcher_at(position, page);
    sim.move_to(1.0, 1.0);
    sim.tick(FRAME_MS);
    sim
}

#[test]
fn while_a_page_turns_under_a_still_pointer_the_wash_stays_under_the_pointer_or_is_gone() {
    let x = l::SOLO_X + 45.0;
    let mut wrong = Vec::new();
    let mut checked = 0;
    for position in ["top", "bottom"] {
        for (from, to, dy) in [(0usize, 1usize, -120.0f32), (1, 0, 120.0)] {
            let mut probe = launcher_at(position, from);
            let mut first_cell = |ys: Vec<f32>, inward: f32| {
                ys.into_iter().find_map(|y| {
                    probe.move_to(x, y);
                    probe.tick(FRAME_MS);
                    probe.model.hover.slot.map(|slot| (slot, y + inward))
                })
            };
            let top = first_cell((0..SURFACE_H / 8).map(|i| i as f32 * 8.0).collect(), 12.0);
            let bottom = first_cell((0..SURFACE_H / 8).rev().map(|i| i as f32 * 8.0).collect(), -12.0);
            let ends = [top, bottom];
            for (slot, y) in ends.into_iter().flatten() {
                let mut lit = launcher_docked(position, from);
                let mut bare = launcher_docked(position, from);
                lit.move_to(x, y);
                lit.tick(FRAME_MS);
                lit.tick(FRAME_MS);
                if lit.model.hover.slot != Some(slot) {
                    continue;
                }
                checked += 1;
                bare.tick(FRAME_MS);
                bare.tick(FRAME_MS);
                lit.wheel(x, y, dy);
                bare.dispatch(Msg::Wheel(dy, 0.0));
                for frame in 0..60 {
                    let (a, b) = (lit.shot(), bare.shot());
                    if let Some((x0, y0, x1, y1)) = diff::bbox_of_ink(&a, &b) {
                        let inside = (x0 as f32) <= x && x <= (x1 as f32) && (y0 as f32) <= y && y <= (y1 as f32);
                        if !inside {
                            wrong.push(format!("{position}, page {from} to {to}, pointer at y {y} on slot {slot}, frame {frame}: the wash is at {x0},{y0}..{x1},{y1}"));
                            break;
                        }
                    }
                    if !lit.model.launcher.page.active() && !bare.model.launcher.page.active() {
                        break;
                    }
                    lit.tick(FRAME_MS);
                    bare.tick(FRAME_MS);
                }
            }
        }
    }
    assert!(checked >= 6, "the pointer rested on a cell in every case, so the sweep proved something: {checked}");
    assert!(wrong.is_empty(), "a page turned under a pointer that never moved, and the wash left it for another app: {wrong:#?}");
}

fn launcher_holding(position: &str, n: usize) -> Sim {
    let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
    script::run(&mut sim, "open apps\ntick 1500\n", &std::env::temp_dir()).expect("the launcher opens");
    sim.dispatch(Msg::AppsLoaded(apps_whose_last_name_wraps(n)));
    sim.settle();
    sim
}

fn name_drawn_span(position: &str, n: usize) -> f32 {
    let mut still = launcher_holding(position, n);
    let plain = still.shot();
    let mut lit = launcher_holding(position, n);
    lit.dispatch(Msg::HoverApp(n - 1, true));
    lit.tick(FRAME_MS);
    lit.tick(FRAME_MS);
    lit.tick(400);
    assert_eq!(lit.model.hover.slot, Some(n - 1), "{position}, {n} apps: the long name is the one pointed at");
    let shot = lit.shot();
    let col = ((n - 1) % l::APPS_COLS) as f32;
    let left = (l::SOLO_X + l::PAD + col * l::APP_PITCH + l::APP_NAME_PAD + 4.0) as u32;
    let right = (l::SOLO_X + l::PAD + col * l::APP_PITCH + l::APP_CELL - l::APP_NAME_PAD - 4.0) as u32;
    let rows: Vec<u32> = (0..shot.height()).filter(|&y| (left..right).any(|x| diff::diff(diff::pixel(&shot, x, y), diff::pixel(&plain, x, y)) > 100)).collect();
    match (rows.first(), rows.last()) {
        (Some(top), Some(bottom)) => (bottom - top) as f32,
        _ => 0.0,
    }
}

#[test]
fn a_name_on_the_last_row_grows_where_its_grid_has_room_and_shows_every_line_on_either_dock() {
    let lines = crate::widgets::kit::wrap_px(SORTS_LAST_AND_WRAPS, l::APP_CELL - 2.0 * l::APP_NAME_PAD, l::TEXT_S, l::APP_NAME_LINES as usize).len();
    assert!(lines >= 3, "the name must need more than its cell for this to prove anything: {lines} lines");
    let whole = (lines - 1) as f32 * l::APP_LINE;
    let mut cut = Vec::new();
    for position in ["top", "bottom"] {
        for n in [l::APPS_COLS + 1, l::APPS_COLS + 2, l::APPS_COLS + 3, 2 * l::APPS_COLS, 2 * l::APPS_COLS + 1, l::APPS_PER_PAGE] {
            let span = name_drawn_span(position, n);
            if span < whole {
                cut.push(format!("{position}, {n} apps, slot {}: {span}px of name drawn, {whole}px needed", n - 1));
            }
        }
    }
    assert!(cut.is_empty(), "a hovered name on the last row is cut by its own grid instead of growing into the row above: {cut:#?}");
}

fn swiped_with_a_long_name(position: &str, pointed: bool) -> tiny_skia::Pixmap {
    let mut apps = stubs::many_apps(l::APPS_PER_PAGE + l::APPS_COLS);
    apps[1].name = format!("App 1 {SORTS_LAST_AND_WRAPS}");
    let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
    script::run(&mut sim, "open apps\ntick 1500\n", &std::env::temp_dir()).expect("the launcher opens");
    sim.dispatch(Msg::AppsLoaded(apps));
    sim.settle();
    if pointed {
        sim.dispatch(Msg::HoverApp(1, true));
        sim.tick(FRAME_MS);
        sim.tick(400);
    }
    let x = l::SOLO_X + l::PANEL_W / 2.0;
    sim.dispatch(Msg::PageDragStart(x));
    sim.dispatch(Msg::PageDragMove(x - 40.0));
    sim.tick(FRAME_MS);
    sim.tick(400);
    assert!(sim.model.dragging_pages(), "{position}: the pages are in hand");
    sim.shot()
}

#[test]
fn while_the_pages_are_dragged_nothing_is_drawn_for_the_pointer_not_even_the_neighbour_a_long_name_would_cover() {
    for position in ["top", "bottom"] {
        let pointed = swiped_with_a_long_name(position, true);
        let bare = swiped_with_a_long_name(position, false);
        let differ = (0..pointed.height()).flat_map(|y| (0..pointed.width()).map(move |x| (x, y))).filter(|&(x, y)| diff::diff(diff::pixel(&pointed, x, y), diff::pixel(&bare, x, y)) > 8).count();
        assert_eq!(differ, 0, "{position}: with the pages in hand the pointer shows no wash, no grown name and no dimmed neighbour, yet {differ} pixels differ from the same drag with nothing pointed at");
    }
}

fn lines_of(name: &str) -> usize {
    crate::widgets::kit::wrap_px(name, l::APP_CELL - 2.0 * l::APP_NAME_PAD, l::TEXT_S, l::APP_NAME_LINES as usize).len()
}

fn cell_top_under(sim: &mut Sim, x: f32, height: u32, pointed: impl Fn(&uxivil_model::model::Model) -> bool) -> u32 {
    let mut y = (0..height).step_by(8).find(|&y| {
        sim.move_to(x, y as f32);
        pointed(&sim.model)
    }).expect("the pointer finds the cell");
    while y > 0 {
        sim.move_to(x, (y - 1) as f32);
        if !pointed(&sim.model) {
            break;
        }
        y -= 1;
    }
    sim.move_to(x, y as f32);
    sim.tick(FRAME_MS);
    sim.tick(400);
    y
}

fn grown_face_missing(plain: &tiny_skia::Pixmap, lit: &tiny_skia::Pixmap, left: u32, top: u32, lines: usize, rises: bool) -> Vec<String> {
    let inner = left + l::APP_NAME_PAD as u32..=left + (l::APP_CELL - l::APP_NAME_PAD) as u32;
    let name_top = top + (l::APP_CELL_PAD + l::APP_ICON + l::APP_NAME_GAP) as u32;
    let line = name_top..name_top + l::APP_LINE as u32;
    let card = diff::luminance(plain, left - (l::APP_GRID_GAP / 2.0) as u32, top + (l::APP_CELL / 2.0) as u32);
    let peak = line.clone().flat_map(|y| inner.clone().map(move |x| (x, y))).map(|(x, y)| diff::luminance(plain, x, y)).max().unwrap_or(card);
    let ink = card + peak.saturating_sub(card) / 2;
    let count = |shot: &tiny_skia::Pixmap, y: u32| diff::lit_pixels(shot, inner.clone(), y..=y, ink);
    let busiest = line.clone().map(|y| count(plain, y)).max().unwrap_or(0);
    let baseline = line.clone().filter(|&y| 4 * count(plain, y) >= busiest).last().expect("the resting name has ink") - top;
    let icon_rows = top + l::APP_CELL_PAD as u32..name_top;
    let icon_busiest = icon_rows.clone().map(|y| count(plain, y)).max().unwrap_or(0);
    let icon: Vec<u32> = icon_rows.filter(|&y| 4 * count(plain, y) >= icon_busiest && count(plain, y) > 0).map(|y| y - top).collect();
    let (icon_top, icon_bottom) = (*icon.first().expect("the resting icon has ink"), *icon.last().expect("the resting icon has ink"));
    let face_h = 2.0 * l::APP_CELL_PAD + l::APP_ICON + l::APP_NAME_GAP + lines as f32 * l::APP_LINE;
    let face_top = top - if rises { (face_h - l::APP_CELL) as u32 } else { 0 };
    let drawn = |y: u32| (y - 1..=y + 1).any(|y| count(lit, y) > 0);
    let mut missing = Vec::new();
    for (what, y) in [("icon top", icon_top), ("icon bottom", icon_bottom)] {
        if !drawn(face_top + y) {
            missing.push(format!("{what} at y {}", face_top + y));
        }
    }
    for k in 0..lines {
        let y = face_top + baseline + k as u32 * l::APP_LINE as u32;
        if !drawn(y) {
            missing.push(format!("line {} of {lines} at y {y}", k + 1));
        }
    }
    missing
}

#[test]
fn a_grown_name_shows_its_whole_face_on_every_row_of_the_launcher_on_either_dock() {
    let mut cut = Vec::new();
    for position in ["top", "bottom"] {
        for tail in ["Launcher", SORTS_LAST_AND_WRAPS] {
            for slot in [1, l::APPS_PER_PAGE / 2 - 1, l::APPS_PER_PAGE - 3] {
                let mut apps = stubs::many_apps(l::APPS_PER_PAGE);
                let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
                script::run(&mut sim, "open apps\ntick 1500\n", &std::env::temp_dir()).expect("the launcher opens");
                sim.dispatch(Msg::AppsLoaded(apps.clone()));
                sim.settle();
                let there = sim.model.app_cells()[slot].name.clone();
                let name = format!("{there} {tail}");
                apps.iter_mut().find(|a| a.name == there).expect("the app in that slot").name = name.clone();
                sim.dispatch(Msg::AppsLoaded(apps));
                sim.settle();
                assert_eq!(sim.model.app_cells()[slot].name, name, "{position}: the long name keeps its slot");
                let lines = lines_of(&name);
                assert!(lines >= 2, "{name}: the name must need more than its cell");
                let plain = sim.shot();
                let left = l::SOLO_X + l::PAD + (slot % l::APPS_COLS) as f32 * l::APP_PITCH;
                let top = cell_top_under(&mut sim, left + l::APP_CELL / 2.0, plain.height(), |m| m.hover.slot == Some(slot));
                let lit = sim.shot();
                let rises = slot / l::APPS_COLS == l::APPS_PER_PAGE / l::APPS_COLS - 1;
                let missing = grown_face_missing(&plain, &lit, left as u32, top, lines, rises);
                if !missing.is_empty() {
                    cut.push(format!("{position}, slot {slot}, {lines} lines: {missing:?}"));
                }
            }
        }
    }
    assert!(cut.is_empty(), "a hovered name grows past its cell and something cuts the face before its grid's edge: {cut:#?}");
}

#[test]
fn a_pointer_that_leaves_a_long_name_on_its_next_move_leaves_nothing_lit_on_either_dock() {
    let mut stuck = Vec::new();
    for position in ["top", "bottom"] {
        let mut apps = stubs::many_apps(l::APPS_PER_PAGE);
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        script::run(&mut sim, "open apps\ntick 1500\n", &std::env::temp_dir()).expect("the launcher opens");
        sim.dispatch(Msg::AppsLoaded(apps.clone()));
        sim.settle();
        let slot = l::APPS_COLS + 1;
        let there = sim.model.app_cells()[slot].name.clone();
        apps.iter_mut().find(|a| a.name == there).expect("the app in that slot").name = format!("{there} {SORTS_LAST_AND_WRAPS}");
        sim.dispatch(Msg::AppsLoaded(apps));
        sim.settle();
        let height = sim.shot().height();
        let x = l::SOLO_X + l::PAD + (slot % l::APPS_COLS) as f32 * l::APP_PITCH + l::APP_CELL / 2.0;
        let mut y = 0;
        while sim.model.hover.slot != Some(slot) {
            y += 1;
            assert!(y < height, "{position}: the pointer finds the cell");
            sim.move_to(x, y as f32);
        }
        sim.tick(FRAME_MS);
        sim.move_to(x, (y - 1) as f32);
        sim.tick(FRAME_MS);
        if sim.model.hover.slot.is_some() {
            stuck.push(format!("{position}: the pointer went back one pixel above the cell and {:?} stayed lit", sim.model.hover.slot));
        }
    }
    assert!(stuck.is_empty(), "a cell whose name grows on hover lost its hover state when it grew: {stuck:#?}");
}

#[test]
fn a_grown_name_shows_its_whole_face_on_every_row_of_the_files_grid_on_either_dock() {
    let rows = 3;
    let mut cut = Vec::new();
    for position in ["top", "bottom"] {
        for tail in ["Launcher", SORTS_LAST_AND_WRAPS] {
            for slot in (0..rows).map(|r| r * l::APPS_COLS + 1) {
                let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
                let dir = sim.scratch().join("names");
                std::fs::create_dir_all(&dir).expect("a folder to list");
                let named = |i: usize| if i == slot { format!("file-{i:02} {tail}") } else { format!("file-{i:02}") };
                for i in 0..rows * l::APPS_COLS {
                    std::fs::write(dir.join(named(i)), "").expect("a file to list");
                }
                script::run(&mut sim, "open files\ntick 600\n", &std::env::temp_dir()).expect("the files page opens");
                sim.dispatch(Msg::Ipc(Command::FilesCd(dir)));
                sim.tick(900);
                sim.settle();
                let name = named(slot);
                assert_eq!(sim.model.files_rows().iter().position(|e| e.name == name), Some(slot), "{position}: the long name is listed in its slot");
                let lines = lines_of(&name);
                assert!(lines >= 2, "{name}: the name must need more than its cell");
                let plain = sim.shot();
                let left = l::SOLO_X + l::PAD + (slot % l::APPS_COLS) as f32 * l::APP_PITCH;
                let top = cell_top_under(&mut sim, left + l::APP_CELL / 2.0, plain.height(), |m| m.files.hover == Some(slot));
                let lit = sim.shot();
                let missing = grown_face_missing(&plain, &lit, left as u32, top, lines, slot / l::APPS_COLS == rows - 1);
                if !missing.is_empty() {
                    cut.push(format!("{position}, slot {slot}, {lines} lines: {missing:?}"));
                }
            }
        }
    }
    assert!(cut.is_empty(), "a hovered file name grows past its cell and something cuts the face before its grid's edge: {cut:#?}");
}
