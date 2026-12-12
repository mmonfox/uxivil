use super::*;
use uxivil_model::ipc::Command;
use uxivil_model::nav::Page;

use diff::{card_bottom, diff, pixel};

fn sim() -> Sim {
    Sim::new(&Options::default())
}

fn card_left(shot: &tiny_skia::Pixmap) -> f32 {
    diff::card_edges(shot, (crate::layout::CARD_TOP + crate::layout::CARD_RADIUS + 5.0) as u32).0
}

fn content_left(shot: &tiny_skia::Pixmap, y: u32, frame_left: f32) -> f32 {
    let bg = pixel(shot, (frame_left + 3.0) as u32, y);
    let w = shot.width();
    let right_frame = ((frame_left + crate::layout::PANEL_W) as u32).min(w - 1);
    let left_frame = frame_left as u32;
    (left_frame..=right_frame).find(|&x| diff(pixel(shot, x, y), bg) > 20).unwrap_or(left_frame) as f32
}

fn assert_row_inset(shot: &tiny_skia::Pixmap, y: u32, frame_left: f32) {
    let row_left = content_left(shot, y, frame_left);
    assert!(row_left >= frame_left + crate::layout::PAD - 1.0, "row content starts at {row_left}, closer than PAD to the card's left edge at {frame_left}");
}

#[test]
fn a_window_row_content_sits_pad_inside_the_card_frame() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::TogglePage(Page::Apps)));
    sim.tick(500);
    sim.dispatch(Msg::Ipc(Command::AppsQuery("down".into())));
    sim.tick(300);
    let shot = sim.shot();
    let frame_left = card_left(&shot);
    assert_row_inset(&shot, 128, frame_left);
}

#[test]
fn a_files_row_content_sits_pad_inside_the_card_frame() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Files)));
    sim.tick(400);
    let shot = sim.shot();
    let frame_left = card_left(&shot);
    assert_row_inset(&shot, 148, frame_left);
}

#[test]
fn a_layout_row_content_sits_pad_inside_the_card_frame_with_no_lead_glyph() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Tiles)));
    sim.tick(500);
    let shot = sim.shot();
    let frame_left = card_left(&shot);
    assert_row_inset(&shot, 137, frame_left);
}

#[test]
fn a_calendar_row_content_sits_pad_inside_the_card_frame_with_no_lead_glyph() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::CalSources)));
    sim.tick(500);
    let shot = sim.shot();
    let frame_left = card_left(&shot);
    assert_row_inset(&shot, 173, frame_left);
}

#[test]
fn a_calendar_row_press_wash_is_inset_by_pad_like_its_resting_content() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::CalSources)));
    sim.tick(500);
    let frame_left = card_left(&sim.shot());
    let y = 173u32;
    let rest = sim.shot();
    sim.move_to(frame_left + 150.0, y as f32);
    sim.tick(50);
    let hovered = sim.shot();
    let right = ((frame_left + crate::layout::PANEL_W) as u32).min(hovered.width() - 1);
    let wash_left = (frame_left as u32..=right).find(|&x| diff(pixel(&hovered, x, y), pixel(&rest, x, y)) > 8);
    let wash_left = wash_left.expect("the hover wash paints somewhere in the row") as f32;
    assert!(wash_left >= frame_left + crate::layout::PAD - 1.0, "the hover wash starts at {wash_left}, closer than PAD to the card's left edge at {frame_left}");
}

#[test]
fn a_clipboard_row_content_sits_pad_inside_the_card_frame() {
    let mut sim = sim();
    sim.dispatch(Msg::Clip(uxivil_core::clipboard::Clipboard { available: true, entries: vec!["hello there".into(), "second entry".into()], ..Default::default() }));
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Clipboard)));
    sim.tick(400);
    let shot = sim.shot();
    let frame_left = card_left(&shot);
    assert_row_inset(&shot, 122, frame_left);
}

#[test]
fn removing_a_clipboard_entry_glides_the_rows_below_it_up_instead_of_snapping() {
    let mut sim = sim();
    sim.dispatch(Msg::Clip(stubs::clipboard_with_picture()));
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Clipboard)));
    sim.tick(400);
    let frame_left = card_left(&sim.shot());
    let before = card_bottom(&sim.shot(), frame_left);
    let id = uxivil_model::presence::id_of(&sim.model.board.entries[1]);
    sim.dispatch(Msg::ClipRemove(id));
    let mut heights = vec![card_bottom(&sim.shot(), frame_left)];
    for _ in 0..40 {
        if !sim.model.animating() {
            break;
        }
        sim.tick(FRAME_MS);
        heights.push(card_bottom(&sim.shot(), frame_left));
    }
    let after = *heights.last().unwrap();
    assert!(after < before - 1.0, "the card must end up shorter once the row is gone: {before} -> {after}");
    for pair in heights.windows(2) {
        assert!(pair[1] <= pair[0] + 1.5, "the card bottom rose from {} to {} while a row was leaving, it must only come up", pair[0], pair[1]);
    }
    assert!(
        heights.iter().any(|h| *h < before - 1.0 && *h > after + 1.0),
        "at least one frame must sit strictly between the before ({before}) and after ({after}) heights, or the row snapped out in a single frame instead of fading: {heights:?}"
    );
}

#[test]
fn the_files_grid_lays_out_its_entries_on_the_launchers_pitch() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::FilesCd(sim.scratch().to_path_buf())));
    sim.tick(700);
    let shot = sim.shot();
    let frame_left = card_left(&shot);
    let col0_x = (frame_left + crate::layout::PAD + crate::layout::APP_CELL / 2.0) as u32;
    let col1_x = (frame_left + crate::layout::PAD + crate::layout::APP_PITCH + crate::layout::APP_CELL / 2.0) as u32;
    let bg = pixel(&shot, col0_x, 100);
    let ink_from = |x: u32, from: u32| (from..from + 300).find(|&y| diff(pixel(&shot, x, y), bg) > 20).expect("ink below the header");
    let row0_top = ink_from(col0_x, 100);
    let cell = crate::layout::APP_CELL.round() as u32;
    let pitch = crate::layout::APP_PITCH.round() as u32;
    let name_top = |x: u32, row_top: u32| ink_from(x, row_top + cell / 2);
    let (row0_name, row1_name) = (name_top(col0_x, row0_top), name_top(col0_x, row0_top + pitch));
    assert!((row1_name - row0_name).abs_diff(pitch) <= 1, "a second row's name sits one launcher pitch ({pitch}px) below the first's, not {}", row1_name - row0_name);
    assert!(name_top(col1_x, row0_top).abs_diff(row0_name) <= 1, "the second column's name shares the first's row, matching the launcher grid");
}

#[test]
fn hovering_a_files_row_never_changes_its_content_height() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Files)));
    sim.tick(400);
    let frame_left = card_left(&sim.shot());
    let lead_x = (frame_left + crate::layout::PAD + 2.0) as u32;
    let scan = |shot: &tiny_skia::Pixmap| -> (f32, f32) {
        let bg = pixel(shot, lead_x, 132);
        let top = (133..170).find(|&y| diff(pixel(shot, lead_x, y), bg) > 20).unwrap_or(133) as f32;
        let bottom = (133..170).rev().find(|&y| diff(pixel(shot, lead_x, y), bg) > 20).unwrap_or(170) as f32;
        (top, bottom)
    };
    let before = scan(&sim.shot());
    sim.move_to(280.0, 148.0);
    sim.tick(50);
    let after = scan(&sim.shot());
    assert_eq!(before, after, "hovering the row must never shift or resize its content");
}

#[test]
fn a_files_choice_row_fades_out_and_hands_over_to_another_file_without_a_snap() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::FilesCd(sim.scratch().to_path_buf())));
    sim.tick(700);
    let files: Vec<std::path::PathBuf> = sim.model.files_rows().into_iter().filter(|e| !e.dir).map(|e| e.path.clone()).collect();
    assert!(files.len() >= 2, "the scratch listing holds at least two files");
    let key = |p: &std::path::Path| uxivil_model::presence::Key::FilesChoices(uxivil_model::presence::id_of(&p.to_string_lossy()));
    let (first, second) = (files[0].clone(), files[1].clone());
    sim.dispatch(Msg::FilesSelect(first.clone()));
    let mut seen = Vec::new();
    for _ in 0..30 {
        sim.tick(16);
        seen.push(sim.model.presences.k(key(&first)));
    }
    assert!(seen.iter().filter(|k| **k > 0.0 && **k < 1.0).count() >= 3, "the choices arrive over several frames, never in one: {seen:?}");
    assert_eq!(*seen.last().unwrap(), 1.0);

    sim.dispatch(Msg::FilesSelect(second.clone()));
    let mut sums = Vec::new();
    let mut leaving = Vec::new();
    for _ in 0..30 {
        sim.tick(16);
        let (a, b) = (sim.model.presences.k(key(&first)), sim.model.presences.k(key(&second)));
        leaving.push(a);
        sums.push(a + b);
    }
    assert!(leaving.windows(2).all(|w| w[1] <= w[0] + 1e-6), "the old row only leaves: {leaving:?}");
    assert!(leaving.iter().filter(|k| **k > 0.0 && **k < 1.0).count() >= 3, "and leaves over several frames, never in one: {leaving:?}");
    assert!(sums.iter().all(|s| (*s - 1.0).abs() < 0.05), "one row's worth of choices is on screen throughout the hand-over: {sums:?}");

    sim.dispatch(Msg::FilesSelect(second.clone()));
    let mut gone = Vec::new();
    for _ in 0..30 {
        sim.tick(16);
        gone.push(sim.model.presences.k(key(&second)));
    }
    assert!(gone.iter().filter(|k| **k > 0.0 && **k < 1.0).count() >= 3, "a second tap fades the choices out over several frames: {gone:?}");
    assert_eq!(*gone.last().unwrap(), 0.0);
}

#[test]
fn a_collapsed_files_search_field_takes_no_room_and_an_open_one_takes_exactly_its_own() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::FilesCd(sim.scratch().to_path_buf())));
    sim.tick(900);
    let frame_left = card_left(&sim.shot());
    let col0_x = (frame_left + crate::layout::PAD + crate::layout::APP_CELL / 2.0) as u32;
    let first_ink = |shot: &tiny_skia::Pixmap| {
        let bg = pixel(shot, col0_x, (crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H + 2.0) as u32);
        ((crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H) as u32..400).find(|&y| diff(pixel(shot, col0_x, y), bg) > 20).expect("the grid inks below the header") as f32
    };
    let closed = first_ink(&sim.shot());
    sim.type_text("extrem");
    sim.tick(1500);
    let open = first_ink(&sim.shot());
    assert!((open - closed - (crate::layout::HEADER_H + crate::layout::HEADER_GAP)).abs() <= 1.5, "the field pushes the grid down by exactly its own row and gap, so a collapsed field costs nothing: {closed} -> {open}");
    sim.dispatch(Msg::Escape);
    sim.tick(1500);
    assert_eq!(first_ink(&sim.shot()), closed, "and escape hands the room back exactly");
}

#[test]
fn resting_the_cursor_anywhere_down_a_list_never_changes_the_card_height() {
    for page in [Page::Wifi, Page::CalSources, Page::Defaults, Page::Tiles] {
        let mut sim = sim();
        sim.dispatch(Msg::Ipc(Command::OpenPage(page)));
        sim.tick(1500);
        while sim.model.animating() {
            sim.tick(crate::sim::FRAME_MS);
        }
        let left = card_left(&sim.shot());
        let rest = card_bottom(&sim.shot(), left);
        let plain = sim.shot();
        let mut lit = false;
        for step in 0..24 {
            let y = crate::layout::CARD_TOP + 8.0 + step as f32 * 10.0;
            if y >= rest {
                break;
            }
            sim.move_to(left + crate::layout::PANEL_W / 2.0, y);
            sim.tick(crate::sim::FRAME_MS);
            sim.tick(crate::sim::FRAME_MS);
            let mut ticks = 0;
            while sim.model.animating() && ticks < 120 {
                sim.tick(crate::sim::FRAME_MS);
                ticks += 1;
            }
            let shot = sim.shot();
            lit |= shot.data() != plain.data();
            let now = card_bottom(&shot, left);
            assert_eq!(now, rest, "{page:?}: the cursor at y={y} moved the card's bottom from {rest} to {now}");
        }
        assert!(lit, "{page:?}: no position down the card drew anything at all, so nothing was really hovered");
    }
}

#[test]
fn a_scrollbar_drag_keeps_following_the_pointer_after_it_leaves_the_card() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Tiles)));
    sim.tick(1500);
    while sim.model.animating() {
        sim.tick(crate::sim::FRAME_MS);
    }
    let left = card_left(&sim.shot());
    let bottom = card_bottom(&sim.shot(), left);
    let rail_x = left + crate::layout::PANEL_W - 4.0;
    let top = crate::layout::CARD_TOP + crate::layout::HEADER_H + 20.0;

    sim.move_to(rail_x, top);
    sim.press();
    sim.tick(crate::sim::FRAME_MS);
    let grabbed = sim.model.paging.list.settling_at();

    sim.move_to(rail_x, top + 40.0);
    sim.tick(crate::sim::FRAME_MS);
    let inside = sim.model.paging.list.settling_at();
    assert!(inside > grabbed, "dragging the thumb down inside the card scrolls: {grabbed} then {inside}");

    sim.move_to(rail_x + 200.0, bottom + 120.0);
    sim.tick(crate::sim::FRAME_MS);
    let outside = sim.model.paging.list.settling_at();
    assert!(outside > inside, "the pointer left the card and the drag stopped following it: {inside} then {outside}");

    sim.release();
    sim.move_to(rail_x + 200.0, crate::layout::CARD_TOP + 10.0);
    sim.tick(crate::sim::FRAME_MS);
    assert_eq!(sim.model.paging.list.settling_at(), outside, "letting go ends the drag, wherever the pointer then goes");
}

fn ink_row(shot: &tiny_skia::Pixmap, plain: &tiny_skia::Pixmap, y: u32) -> Option<(u32, u32)> {
    let lit = |x: u32| diff(pixel(shot, x, y), pixel(plain, x, y)) > 12;
    let first = (0..shot.width()).find(|x| lit(*x))?;
    let last = (0..shot.width()).rev().find(|x| lit(*x))?;
    Some((first, last))
}

fn card_top(shot: &tiny_skia::Pixmap, plain: &tiny_skia::Pixmap) -> Option<u32> {
    ((crate::layout::BAR as u32)..shot.height()).find(|y| ink_row(shot, plain, *y).is_some())
}

#[test]
fn the_card_keeps_its_gap_and_its_rounded_top_through_the_whole_reveal() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Tiles)));
    let mut seen = 0;
    let plain = render::backdrop(SURFACE_W, SURFACE_H);
    for _ in 0..200 {
        sim.tick(crate::sim::FRAME_MS);
        let shot = sim.shot();
        let Some(top) = card_top(&shot, &plain) else { continue };
        let Some((first, last)) = ink_row(&shot, &plain, top) else { continue };
        let Some((wide_first, wide_last)) = ink_row(&shot, &plain, top + crate::layout::CARD_RADIUS as u32) else { continue };
        assert!(
            top as f32 >= crate::layout::CARD_TOP - 1.0,
            "frame {seen}: the card reaches up to {top}, above its own top at {}, so the gap under the bar is gone",
            crate::layout::CARD_TOP
        );
        let narrow = last - first;
        let wide = wide_last - wide_first;
        assert!(narrow < wide, "frame {seen}: the card's first row is {narrow}px against {wide}px a radius below it, so its top is flat");
        seen += 1;
        if !sim.model.animating() {
            break;
        }
    }
    assert!(seen > 5, "the reveal was watched on only {seen} frames");
}

#[test]
fn an_arrow_key_lights_a_files_cell_and_the_next_row_down_is_one_grid_width_along() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::FilesCd(sim.scratch().to_path_buf())));
    sim.tick(900);
    let rows = sim.model.files_rows().len();
    assert!(rows > crate::layout::APPS_COLS, "the scratch listing fills more than one grid row");
    let frame_left = card_left(&sim.shot());
    let cell = |col: usize, row: usize| {
        let x = frame_left + crate::layout::PAD + (col as f32 + 0.5) * (crate::layout::APP_CELL + crate::layout::APP_GRID_GAP);
        let y = crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H + (row as f32 + 0.5) * (crate::layout::APP_CELL + crate::layout::APP_GRID_GAP);
        (x as u32, y as u32)
    };
    let washed = |a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap, at: (u32, u32)| {
        let r = 10;
        (at.0 - r..at.0 + r).flat_map(|x| (at.1 - r..at.1 + r).map(move |y| (x, y))).filter(|&(x, y)| diff(pixel(a, x, y), pixel(b, x, y)) > 4).count()
    };

    let plain = sim.shot();
    assert_eq!(sim.model.files.hover, None);
    sim.key(iced::keyboard::key::Named::ArrowRight);
    sim.tick(200);
    assert_eq!(sim.model.files.hover, Some(0), "the first arrow picks out the first cell");
    let first = sim.shot();
    assert!(washed(&plain, &first, cell(0, 0)) > 30, "and the cell it picked is drawn differently");
    assert_eq!(washed(&plain, &first, cell(1, 0)), 0, "its neighbour is left alone");

    sim.key(iced::keyboard::key::Named::ArrowDown);
    sim.tick(200);
    assert_eq!(sim.model.files.hover, Some(crate::layout::APPS_COLS), "down is one grid width along the listing");
    let second = sim.shot();
    assert_eq!(washed(&plain, &second, cell(0, 0)), 0, "the cell it left goes back to how it was");
    assert!(washed(&plain, &second, cell(0, 1)) > 30, "and the one straight below it lights instead");
}

#[test]
fn the_listing_a_directory_is_left_for_keeps_the_headings_it_was_drawn_with() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Files)));
    sim.tick(900);
    assert!(sim.model.files.at_root(), "the page opens at the root, where the listing has headings");
    let headings = sim.model.files_sections().iter().filter(|(label, _)| !label.is_empty()).count();
    assert!(headings > 1, "the root really does group its entries: {headings} headings");

    sim.dispatch(Msg::FilesEnter(sim.scratch().join("Pictures")));
    sim.tick(16);
    let kept: Vec<&str> = sim.model.files.prev.iter().map(|(label, _)| *label).filter(|l| !l.is_empty()).collect();
    assert_eq!(kept.len(), headings, "the listing being travelled away from is remembered with its headings, not flattened: {kept:?}");
}

#[test]
fn the_files_page_shows_its_entries_as_a_list_when_asked_and_as_a_grid_again_after() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Files)));
    sim.tick(900);
    assert!(!sim.model.listed(Page::Files), "the page starts as a grid");
    let entries = sim.model.files_rows().len();
    assert!(entries > 2, "the root listing holds a few entries");

    let names_ink = |sim: &mut Sim| {
        let shot = sim.shot();
        let plain = render::backdrop(shot.width(), shot.height());
        let left = card_left(&shot) as u32;
        ((crate::layout::CARD_TOP as u32)..(crate::layout::CARD_TOP as u32 + 320))
            .flat_map(move |y| (left..left + crate::layout::PANEL_W as u32).map(move |x| (x, y)))
            .filter(|&(x, y)| diff(pixel(&shot, x, y), pixel(&plain, x, y)) > 10)
            .count()
    };
    let as_grid = names_ink(&mut sim);

    sim.dispatch(Msg::SetView(Page::Files, usize::from(!sim.model.listed(Page::Files))));
    sim.tick(900);
    assert!(sim.model.listed(Page::Files), "the page is a list now");
    let as_list = names_ink(&mut sim);
    assert!(as_list > 0 && as_grid > 0, "both shapes draw the listing");
    assert_ne!(as_grid, as_list, "and they are not the same picture");

    sim.dispatch(Msg::SetView(Page::Files, usize::from(!sim.model.listed(Page::Files))));
    sim.tick(900);
    assert!(!sim.model.listed(Page::Files), "asking again puts the grid back");
}

#[test]
fn the_listing_a_directory_is_left_for_is_drawn_in_the_shape_the_page_wears() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::FilesCd(sim.scratch().to_path_buf())));
    sim.tick(900);
    sim.dispatch(Msg::SetView(Page::Files, 1));
    sim.tick(900);
    assert!(sim.model.listed(Page::Files), "the page is a list");
    let before = sim.shot();

    let dirs: Vec<_> = sim.model.files_rows().iter().filter(|e| e.dir).map(|e| e.path.clone()).collect();
    sim.dispatch(Msg::FilesEnter(dirs[1].clone()));
    sim.tick(1);
    assert!(sim.model.animating(), "a millisecond in, the walk into the directory is still under way");
    let leaving = sim.shot();

    let left = card_left(&before) as u32;
    let top = (crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H) as u32;
    let listing = (top..top + 300).flat_map(move |y| (left..left + crate::layout::PANEL_W as u32).map(move |x| (x, y)));
    let moved = listing.filter(|&(x, y)| diff(pixel(&before, x, y), pixel(&leaving, x, y)) > 10).count();
    assert!(moved < 200, "the listing being left redraws itself as something else the moment it is left: {moved}px changed in the first millisecond");

    sim.tick(900);
    assert!(!sim.model.files.at_root(), "the walk arrived");
}

#[test]
fn a_canvas_widget_is_drawn_where_it_belongs_on_a_screen_that_is_not_one_to_one() {
    let track_ink = |scale: f32| {
        let mut sim = Sim::new(&Options { scale, ..Options::default() });
        sim.dispatch(Msg::Ipc(Command::OpenPanel));
        sim.tick(900);
        let shot = sim.shot();
        let card = pixel(&shot, ((crate::layout::SOLO_X + 3.0) * scale) as u32, ((crate::layout::CARD_TOP + crate::layout::CARD_RADIUS + 5.0) * scale) as u32);
        let at = |v: f32| (v * scale) as u32;
        let (x0, x1) = (at(crate::layout::SOLO_X + 60.0), at(crate::layout::SOLO_X + crate::layout::PANEL_W - 50.0));
        (at(crate::layout::CARD_TOP + 10.0)..at(crate::layout::CARD_TOP + 26.0))
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| diff(pixel(&shot, x, y), card) > 25)
            .count()
    };
    let one = track_ink(1.0);
    let two = track_ink(2.0);
    assert!(one > 300, "the volume slider is drawn at all on a one-to-one screen: {one}px of track");
    assert!(
        two > 3 * one,
        "twice the pixels per point should ink about four times the track, not {:.1} times ({one} -> {two}): a canvas is drawn at the wrong scale, so the clip its own group set cuts it away",
        two as f32 / one.max(1) as f32
    );
}

#[test]
fn every_calendar_row_draws_its_switch_at_full_width() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::CalSources)));
    sim.tick(900);
    let rows = sim.model.calendar_rows();
    assert!(rows.len() > 1, "the page needs rows to compare: {}", rows.len());

    let shot = sim.shot();
    let left = card_left(&shot) as u32;
    let card = pixel(&shot, left + 3, (crate::layout::CARD_TOP + crate::layout::CARD_RADIUS + 5.0) as u32);
    let run_at = |y: u32| {
        let mut x = left + crate::layout::PANEL_W as u32 - 1;
        while x > left && diff(pixel(&shot, x, y), card) <= 25 {
            x -= 1;
        }
        let right = x;
        while x > left && diff(pixel(&shot, x, y), card) > 25 {
            x -= 1;
        }
        right - x
    };
    let switch_w = |row: usize| {
        let top = crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H + crate::layout::SECTION_H + row as f32 * crate::layout::CAL_SOURCE_PITCH;
        ((top as u32)..((top + crate::layout::CAL_SOURCE_PITCH) as u32)).map(run_at).max().unwrap_or(0)
    };
    let widths: Vec<u32> = (0..rows.len()).map(switch_w).collect();
    assert!(widths.iter().all(|w| *w == crate::layout::TOGGLE_W as u32), "every switch is drawn its own width, whatever else the row carries: {widths:?} against {}", crate::layout::TOGGLE_W);
}

#[test]
fn each_of_the_three_peek_steppers_says_which_one_it_is() {
    let names: Vec<&str> = uxivil_model::model::Knob::PEEKS.iter().map(|k| k.label()).collect();
    assert_eq!(names.len(), 3);
    assert!(names.iter().all(|n| !n.is_empty()) && names[0] != names[1] && names[1] != names[2], "the three look alike, so each needs a name of its own: {names:?}");

    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Settings)));
    sim.tick(900);
    let plain = sim.shot();
    let peeks_row = 9;
    let row_top = crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H + crate::layout::HEADER_GAP + peeks_row as f32 * crate::layout::SETTINGS_ROW_H;
    sim.move_to(300.0, row_top + 10.0);
    sim.tick(500);
    let hovered = sim.shot();
    let under: usize = ((row_top as u32 + 24)..(row_top as u32 + 60))
        .flat_map(|y| (200u32..400).map(move |x| (x, y)))
        .filter(|&(x, y)| diff(pixel(&plain, x, y), pixel(&hovered, x, y)) > 10)
        .count();
    assert!(under > 150, "resting on a peek stepper names it: only {under}px changed under the row");
}

#[test]
fn the_tallest_page_stops_short_of_the_far_edge_of_the_surface_whichever_way_the_shell_is_docked() {
    for position in ["top", "bottom"] {
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Settings)));
        sim.tick(900);
        let shot = sim.shot();
        let plain = render::backdrop(shot.width(), shot.height());
        let far = match position {
            "bottom" => 0,
            _ => shot.height() - 1,
        };
        let card = (crate::layout::SOLO_X as u32..(crate::layout::SOLO_X + crate::layout::PANEL_W) as u32)
            .filter(|&x| diff(pixel(&shot, x, far), pixel(&plain, x, far)) > 10)
            .count();
        assert_eq!(card, 0, "docked {position}, the Settings card reaches the surface edge at y={far} and is cut there: {card}px of it");

        sim.wheel(280.0, 300.0, -200.0);
        sim.tick(500);
        let scrolled = sim.shot();
        let moved = (0..shot.height()).flat_map(|y| (0..shot.width()).map(move |x| (x, y))).filter(|&(x, y)| diff(pixel(&shot, x, y), pixel(&scrolled, x, y)) > 10).count();
        assert!(moved > 500, "docked {position}, what does not fit can be scrolled to: only {moved}px moved on a wheel");
    }
}

#[test]
fn files_keeps_one_height_whatever_the_folder_holds_and_while_its_search_field_comes_and_goes() {
    let mut sim = sim();
    let root = sim.scratch().join("heights");
    let (none, one, many) = (root.join("none"), root.join("one"), root.join("many"));
    for dir in [&none, &one, &many] {
        std::fs::create_dir_all(dir).expect("a folder to list");
    }
    std::fs::write(one.join("only.txt"), b"x").expect("one file");
    for i in 0..40 {
        std::fs::write(many.join(format!("file {i:02}.txt")), b"x").expect("many files");
    }
    let height = |sim: &mut Sim| {
        let shot = sim.shot();
        card_bottom(&shot, card_left(&shot)) - crate::layout::CARD_TOP
    };
    let mut seen = Vec::new();
    for dir in [&many, &none, &one, &many] {
        sim.dispatch(Msg::Ipc(Command::FilesCd(dir.to_path_buf())));
        sim.settle();
        seen.push((dir.file_name().unwrap().to_string_lossy().to_string(), height(&mut sim)));
    }
    let rest = seen[0].1;
    assert!(seen.iter().all(|(_, h)| *h == rest), "Files is one height in every folder: {seen:?}");
    for query in ["file", ""] {
        sim.dispatch(Msg::FilesQuery(query.into()));
        for frame in 0..30 {
            sim.tick(16);
            let h = height(&mut sim);
            assert_eq!(h, rest, "query {query:?}, frame {frame}: the search field takes its room from the list, never from the card");
        }
    }
}

#[test]
fn a_long_name_in_a_files_folder_of_one_row_shows_every_line_in_the_room_below_it() {
    const LONG: &str = "a extremely long file name that certainly wraps across several lines of text.txt";
    let lines = crate::widgets::kit::wrap_px(LONG, crate::layout::APP_CELL - 2.0 * crate::layout::APP_NAME_PAD, crate::layout::TEXT_S, crate::layout::APP_NAME_LINES as usize).len();
    assert!(lines >= 3, "the name must need more than its cell for this to prove anything: {lines} lines");
    let shot = |hovered: bool| {
        let mut sim = sim();
        let dir = sim.scratch().join("one row");
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join(LONG), b"x").expect("a long name");
        std::fs::write(dir.join("b.txt"), b"x").expect("a short name");
        sim.dispatch(Msg::Ipc(Command::FilesCd(dir)));
        sim.settle();
        if hovered {
            sim.dispatch(Msg::FilesHover(0, true));
            sim.tick(16);
            sim.tick(400);
        }
        sim.shot()
    };
    let (plain, lit) = (shot(false), shot(true));
    let left = card_left(&plain) + crate::layout::PAD + crate::layout::APP_NAME_PAD + 4.0;
    let right = card_left(&plain) + crate::layout::PAD + crate::layout::APP_CELL - crate::layout::APP_NAME_PAD - 4.0;
    let rows: Vec<u32> = (0..lit.height()).filter(|&y| (left as u32..right as u32).any(|x| diff(pixel(&lit, x, y), pixel(&plain, x, y)) > 100)).collect();
    let span = match (rows.first(), rows.last()) {
        (Some(top), Some(bottom)) => (bottom - top) as f32,
        _ => 0.0,
    };
    let whole = (lines - 1) as f32 * crate::layout::APP_LINE;
    assert!(span >= whole, "the name is cut by its one row: {span}px of name drawn, {whole}px needed");
}
