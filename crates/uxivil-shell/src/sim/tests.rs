use super::*;
use super::island_tests::ink_box_in;
use crate::icons;
use crate::theme as t;
use iced::Element;
use uxivil_model::model::Msg;
use uxivil_model::tiles;
use uxivil_model::tiles::Tile;

fn sim() -> Sim {
    Sim::new(&Options::default())
}

fn sim_slow() -> Sim {
    Sim::new(&Options { anim_scale: 8.0, ..Options::default() })
}

fn out_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uxivil-sim-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("out dir");
    dir
}

const CELL_CANVAS: u32 = 64;

fn drawn_glyph(glyph: &str, size: f32) -> tiny_skia::Pixmap {
    let mut canvas = Canvas::new(CELL_CANVAS, CELL_CANVAS, 1.0);
    let face: iced::Element<'_, Msg> = iced::widget::container(crate::widgets::kit::icon(glyph, size, iced::Color::WHITE))
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .align_x(iced::Alignment::Center)
        .align_y(iced::Alignment::Center)
        .into();
    let side = CELL_CANVAS as f32;
    let mut ui = Ui::build(face, Size::new(side, side), Cache::default(), canvas.renderer());
    canvas.present(&mut ui, mouse::Cursor::Unavailable)
}

fn island_glyphs() -> Vec<&'static str> {
    let mut all = vec![icons::APPS, icons::CALENDARS, icons::TRAY, icons::KEYBOARD, icons::MUSIC, icons::BLUETOOTH, icons::BLUETOOTH_OFF, icons::BLUETOOTH_CONNECTED, icons::ETHERNET, icons::WIFI_OFF, icons::VPN, icons::BELL, icons::BELL_OFF, icons::BELL_RING];
    all.extend([0u8, 20, 50, 80, 100].map(|v| icons::volume(v, false)));
    all.push(icons::volume(50, true));
    all.extend([10u8, 30, 50, 70, 100].map(icons::wifi));
    all.extend([5u8, 20, 40, 60, 80, 100].map(|p| icons::battery(p, false)));
    all.push(icons::battery(50, true));
    all
}

fn ink_span(glyph: &str, size: f32) -> (f32, f32) {
    let shot = drawn_glyph(glyph, size);
    let plain = render::backdrop(CELL_CANVAS, CELL_CANVAS);
    diff::ink_span(&shot, 0..=CELL_CANVAS - 1, 0..=CELL_CANVAS - 1, |x, y| diff::luminance(&plain, x, y)).expect("the glyph paints something")
}

#[test]
fn every_tile_glyph_sits_on_the_centre_of_its_cell_at_every_column_count() {
    let out = out_dir("tile-centre");
    let names = ["wifi", "screenshot", "emoji", "files", "power", "keyboard", "wallpaper", "settings", "dnd", "timer", "night", "color"];
    for cols in tiles::MIN_COLS..=tiles::MAX_COLS {
        let tiles = names[..2 * cols].iter().map(|s| s.to_string()).collect();
        let mut sim = Sim::new(&Options { tiles, blocks: vec!["tiles".into()], ..Options::default() });
        sim.model.settings.cfg.tile_columns = cols;
        script::run(&mut sim, "open panel\ntick 3000\nassert open\n", &out).expect("panel settled");
        assert_eq!(sim.model.shown_tiles().len(), 2 * cols, "{cols} columns: two full rows of tiles are available in the simulator");
        let shot = sim.shot();
        for (t, r) in crate::views::root::geometry(&sim.model).tiles {
            let (x0, x1) = (r.x.round() as u32 + 2, (r.x + r.w).round() as u32 - 3);
            let (y0, y1) = (r.y.round() as u32 + 2, (r.y + r.h).round() as u32 - 3);
            let plate = diff::luminance(&shot, (x0 + x1) / 2, y0);
            let (left, right) = diff::ink_width(&shot, x0..=x1, y0..=y1, |_, _| plate).unwrap_or_else(|| panic!("{cols} columns: {t:?} paints a glyph"));
            let centre = (left + right) / 2.0;
            let want = r.x + r.w / 2.0;
            assert!((centre - want).abs() <= 1.5, "{cols} columns: {t:?} inks its glyph at {centre:.1} in a cell centred on {want:.1}");
        }
    }
}

#[test]
fn every_island_glyph_renders_its_ink_centred_on_its_cell() {
    let centre = CELL_CANVAS as f32 / 2.0;
    for size in [crate::layout::STATUS_ICON, crate::layout::BELL_ICON] {
        let cell = icons::cell(icons::BELL, size);
        for glyph in island_glyphs() {
            let (top, bottom) = ink_span(glyph, size);
            let name = format!("{:x}", glyph.chars().next().unwrap() as u32);
            let off = (top + bottom) / 2.0 - centre;
            assert!(off.abs() <= 0.6, "{name} at {size} inks {off:+.2}px off the centre of its cell (rows {top}..{bottom})");
            assert!((bottom - top - cell.ink).abs() <= 1.0, "{name} at {size} inks {} rows where the cell asks for {}", bottom - top, cell.ink);
        }
    }
}

#[test]
fn the_volume_glyph_never_moves_when_the_sound_changes() {
    let quiet = ink_span(icons::volume(0, false), crate::layout::STATUS_ICON);
    for volume in [0u8, 1, 20, 33, 34, 50, 66, 67, 80, 100] {
        for muted in [false, true] {
            let glyph = icons::volume(volume, muted);
            let loud = ink_span(glyph, crate::layout::STATUS_ICON);
            assert!((loud.0 + loud.1 - quiet.0 - quiet.1).abs() <= 1.0, "volume {volume} muted {muted} draws {:x} at {loud:?} where the quiet glyph inks {quiet:?}", glyph.chars().next().unwrap() as u32);
        }
    }
}

#[test]
fn a_bell_that_starts_ringing_leaves_the_island_row_alone() {
    let mut sim = sim();
    sim.dispatch(Msg::Notif(uxivil_core::notify::Notifications { available: true, ..Default::default() }));
    sim.tick(400);
    let quiet = sim.island_seats();
    sim.dispatch(Msg::Notif(stubs::notifications()));
    sim.tick(400);
    let ringing = sim.island_seats();
    assert_eq!(quiet.len(), ringing.len(), "the same items stay in the island");
    for ((item, before), (_, after)) in quiet.iter().zip(&ringing) {
        assert_eq!(before.y, after.y, "{item:?} changed row when the bell rang");
        assert_eq!(before.h, after.h, "{item:?} changed height when the bell rang");
        if !matches!(item, uxivil_model::pill_items::PillItem::Bell) {
            assert_eq!(before.w, after.w, "{item:?} changed width for a notification that is not its own");
        }
    }
}

#[test]
fn the_closed_island_draws_centred_ink() {
    let mut sim = sim();
    sim.tick(400);
    let shot = sim.shot();
    let plain = render::backdrop(shot.width(), shot.height());
    let (x0, y0, x1, y1) = diff::bbox_of_ink(&shot, &plain).expect("the island paints something");
    assert!(y0 < SURFACE_H / 2, "the island sits at the top, got y0 {y0} y1 {y1}");
    let left = x0 as i64;
    let right = (shot.width() - 1 - x1) as i64;
    assert!((left - right).abs() <= 2, "island bbox {x0}..{x1} is off centre by {}", (left - right).abs());
}

#[test]
fn a_script_shoots_two_different_frames() {
    let out = out_dir("frames");
    let mut sim = sim();
    let run = script::run(&mut sim, "open panel\ntick 400\nshot a\nedit on\ntick 400\nshot b\n", &out).expect("script");
    assert_eq!(run.shots.len(), 2);
    let a = diff::load(&run.shots[0]).expect("a");
    let b = diff::load(&run.shots[1]).expect("b");
    let d = diff::compare(&a, &b).expect("compare");
    assert!(d.bbox.is_some(), "edit mode must change the picture");
    assert!(d.fraction() > 0.001, "only {} of the frame changed", d.fraction());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn holding_a_tile_enters_edit_mode() {
    let out = out_dir("hold");
    let mut sim = sim();
    script::run(&mut sim, "open panel\ntick 600\nassert open\nassert edit=off\n", &out).expect("open");
    let geom = crate::views::root::geometry(&sim.model);
    let (_, r) = *geom.tiles.first().expect("a tile to hold");
    let source = format!("hold {} {} 900\ntick 400\nassert edit=on\n", r.x + r.w / 2.0, r.y + r.h / 2.0);
    script::run(&mut sim, &source, &out).expect("hold");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_long_hold_keeps_the_card_still_under_the_press_and_its_release_lands_the_item_where_it_was() {
    use uxivil_model::model::Item;
    let open = |position: &str| {
        let mut sim = Sim::new(&Options { position: position.into(), ..Options::default() });
        sim.hold_open();
        sim.dispatch(Msg::TogglePanel);
        sim.tick(700);
        sim
    };
    for position in ["bottom", "top"] {
        let rest = crate::views::root::geometry(&open(position).model);
        let tiles = rest.tiles.iter().map(|(t, r)| (Item::Tile(*t), (r.x + r.w / 2.0, r.y + r.h / 2.0)));
        let blocks = rest.blocks.iter().filter(|(b, _)| *b != uxivil_model::blocks::Block::Tiles).map(|(b, r)| (Item::Block(*b), (r.x + r.w * 0.8, r.y + r.h / 2.0)));
        let targets: Vec<(Item, (f32, f32))> = tiles.chain(blocks).collect();
        assert!(targets.iter().any(|(_, (x, _))| *x > crate::layout::palette_x(1.0)), "some item sits where the palette rests, or this proves nothing");
        for wiggle in [false, true] {
            for (item, (x, y)) in &targets {
                let mut sim = open(position);
                let order = (sim.model.shown_tiles(), sim.model.shown_blocks());
                let pressed = |sim: &Sim, what: &str| {
                    let now = crate::views::root::geometry(&sim.model);
                    assert_eq!(sim.model.palette_k(), 0.0, "{position}, {item:?}, {what}: nothing arrives under the press");
                    assert_eq!(now.card.x, rest.card.x, "{position}, {item:?}, {what}: the card stays under the press");
                };
                sim.move_to(*x, *y);
                sim.press();
                for _ in 0..40 {
                    sim.tick(16);
                    pressed(&sim, "holding");
                }
                assert!(sim.model.drag.live, "{position}, {item:?}: the hold enters edit mode");
                assert_eq!(sim.model.held(), Some(*item), "{position}: the hold carries what was under it");
                if wiggle {
                    sim.move_to(x + 12.0, *y);
                    sim.tick(100);
                    pressed(&sim, "carried");
                    sim.move_to(*x, *y);
                    sim.tick(100);
                    pressed(&sim, "carried back");
                    assert_eq!(sim.model.held(), Some(*item), "{position}: the carry is still the item the hold took");
                }
                sim.release();
                assert_eq!(sim.model.held(), None, "{position}, {item:?}, wiggle {wiggle}: the release lets go of what the hold took");
                assert!(sim.model.is_on(*item), "{position}, {item:?}, wiggle {wiggle}: the item stays on the dashboard");
                assert_eq!((sim.model.shown_tiles(), sim.model.shown_blocks()), order, "{position}, {item:?}, wiggle {wiggle}: it lands where it was");
                sim.tick(900);
                assert_eq!(sim.model.palette_k(), 1.0, "{position}, {item:?}: the palette arrives once the press is over");
                assert!(sim.model.drag.live);
            }
        }
    }
}

#[test]
fn an_assert_failure_stops_the_run() {
    let out = out_dir("assert");
    let mut sim = sim();
    let err = script::run(&mut sim, "assert open\n", &out).expect_err("closed panel fails the check");
    assert!(err.contains("assert open failed"), "{err}");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn typing_into_the_launcher_reaches_the_text_input() {
    let out = out_dir("typing");
    let mut sim = sim();
    script::run(&mut sim, "open launcher\ntick 700\ntype fi\ntick 400\n", &out).expect("launcher");
    assert_eq!(sim.model.launcher.query, "fi");
    assert!(sim.model.launcher_rows() > 0, "a query with hits must list them");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn socket_commands_drive_the_same_pages() {
    let out = out_dir("pages");
    let mut sim = sim();
    script::run(&mut sim, "open files\ntick 600\nassert page=files\nclose\ntick 600\nassert closed\n", &out).expect("pages");
    let _ = std::fs::remove_dir_all(&out);
}

fn strong_at(shot: &tiny_skia::Pixmap, plain: &tiny_skia::Pixmap, x: u32, y: u32) -> bool {
    let w = shot.width() as usize;
    let i = y as usize * w + x as usize;
    let a = shot.pixels()[i];
    let b = plain.pixels()[i];
    let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
    d(a.red(), b.red()).max(d(a.green(), b.green())).max(d(a.blue(), b.blue())) > 25
}

fn card_bottom(shot: &tiny_skia::Pixmap) -> f32 {
    card_bottom_at(shot, crate::layout::SOLO_X + crate::layout::PANEL_W / 2.0)
}

fn card_bottom_at(shot: &tiny_skia::Pixmap, x: f32) -> f32 {
    let plain = render::backdrop(shot.width(), shot.height());
    let x = x as u32;
    let mut last = 0.0;
    for y in crate::layout::CARD_TOP as u32..shot.height() {
        if strong_at(shot, &plain, x, y) {
            last = y as f32;
        }
    }
    last + 1.0
}

pub fn card_height(shot: &tiny_skia::Pixmap) -> f32 {
    card_bottom(shot) - crate::layout::CARD_TOP
}

pub fn card_left(shot: &tiny_skia::Pixmap) -> f32 {
    let plain = render::backdrop(shot.width(), shot.height());
    let y = (crate::layout::CARD_TOP + 4.0) as u32;
    let w = shot.width();
    for x in 0..w {
        if strong_at(shot, &plain, x, y) {
            return x as f32;
        }
    }
    0.0
}

pub fn assert_monotonic(frames: &[f32], label: &str) {
    let rising = frames.last().copied().unwrap_or(0.0) >= frames.first().copied().unwrap_or(0.0);
    for pair in frames.windows(2) {
        let ok = if rising { pair[1] >= pair[0] - 0.5 } else { pair[1] <= pair[0] + 0.5 };
        assert!(ok, "{label}: non-monotonic sequence {frames:?}");
    }
}

pub fn frames_during(sim: &mut Sim, steps: &[&str], out: &std::path::Path, measure: impl Fn(&mut Sim) -> f32) -> Vec<f32> {
    let mut frames = Vec::new();
    for step in steps {
        script::run(sim, step, out).expect("script step");
        frames.push(measure(sim));
    }
    frames
}

fn calendar_card(events: usize) -> f32 {
    let mut sim = sim();
    let out = out_dir("cal-height");
    script::run(&mut sim, "open cal\ntick 900\nassert page=cal\n", &out).expect("calendar");
    let today = stubs::today();
    let day = uxivil_core::calendar::Ymd { year: today.year, month: today.month, day: 20 };
    let mut list = stubs::calendar_events(today).2;
    list.retain(|e| e.day != day);
    for i in 0..events {
        let mut e = stubs::calendar_events(today).2[0].clone();
        e.day = day;
        e.uid = format!("h-{i}");
        e.minute = Some(8 * 60 + i as u32 * 60);
        e.end = Some(9 * 60 + i as u32 * 60);
        list.push(e);
    }
    let (y, mo) = (today.year, today.month);
    sim.dispatch(Msg::EventsLoaded(y, mo, list));
    sim.dispatch(Msg::CalDay(day));
    script::run(&mut sim, "tick 900\n", &out).expect("settle");
    let _ = std::fs::remove_dir_all(&out);
    card_bottom(&sim.shot()) - crate::layout::CARD_TOP
}

#[test]
fn the_calendar_card_is_exactly_as_tall_as_its_content() {
    for rows in [0, 1, 3] {
        let measured = calendar_card(rows);
        let want = crate::layout::cal_h(0.0, rows, (rows > 0) as u32 as f32);
        assert_eq!(measured, want, "{rows} agenda rows: the card is {measured} tall, want {want}");
    }
}

fn fresh_shot(source: &str, out: &std::path::Path) -> tiny_skia::Pixmap {
    let mut sim = sim_slow();
    script::run(&mut sim, source, out).expect("fresh render");
    sim.settle();
    sim.shot()
}

#[test]
fn switching_from_wifi_to_sources_is_a_monotonic_hand_over() {
    let out = out_dir("wifi-to-sources");
    let mut sim = sim_slow();
    script::run(&mut sim, "open wifi\n", &out).expect("open wifi");
    sim.settle();
    script::run(&mut sim, "assert page=wifi\n", &out).expect("wifi settled");

    script::run(&mut sim, "open sources\n", &out).expect("switch");
    let heights = frames_during(&mut sim, &["tick 16\n"; 40], &out, |s| card_height(&s.shot()));
    let lefts = frames_during(&mut sim, &["tick 0\n"], &out, |s| card_left(&s.shot()));
    let _ = lefts;

    assert_monotonic(&heights, "wifi->sources card height");

    sim.settle();
    let end = sim.shot();
    let fresh = fresh_shot("open sources\nassert page=sources\n", &out);
    assert_eq!(diff::compare(&end, &fresh).unwrap().fraction(), 0.0, "final wifi->sources frame drifts from a fresh sources render");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_emoji_search_field_appears_and_disappears_without_drift() {
    let out = out_dir("emoji-search");
    let mut sim = sim_slow();
    script::run(&mut sim, "open emoji\n", &out).expect("open emoji");
    sim.settle();
    script::run(&mut sim, "assert page=emoji\n", &out).expect("emoji settled");
    let before = card_height(&sim.shot());

    script::run(&mut sim, "type fi\n", &out).expect("type query");
    let grow = frames_during(&mut sim, &["tick 16\n"; 30], &out, |s| card_height(&s.shot()));
    assert_monotonic(&grow, "emoji search appearing");

    script::run(&mut sim, "key backspace\nkey backspace\n", &out).expect("clear query");
    let shrink = frames_during(&mut sim, &["tick 16\n"; 30], &out, |s| card_height(&s.shot()));
    assert_monotonic(&shrink, "emoji search disappearing");

    let after = card_height(&sim.shot());
    assert_eq!(before, after, "emoji card height does not return to its pre-search value: {before} vs {after}");
}

fn pixel_at(shot: &tiny_skia::Pixmap, x: u32, y: u32) -> tiny_skia::PremultipliedColorU8 {
    shot.pixels()[y as usize * shot.width() as usize + x as usize]
}

fn rgb(p: tiny_skia::PremultipliedColorU8) -> (u8, u8, u8) {
    (p.blue(), p.green(), p.red())
}

fn rgb_close(a: (u8, u8, u8), b: (u8, u8, u8)) -> bool {
    let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
    d(a.0, b.0) <= 1 && d(a.1, b.1) <= 1 && d(a.2, b.2) <= 1
}

#[test]
fn the_media_row_and_peek_show_round_art_in_place_of_the_music_glyph() {
    let mut sim = sim();
    sim.tick(400);
    let plain_shot = sim.shot();
    sim.dispatch(Msg::Media(stubs::media_with_art()));
    sim.settle();
    let art_shot = sim.shot();
    let (x0, y0, x1, y1) = diff::bbox_of_ink(&art_shot, &plain_shot).expect("swapping in art repaints the icon box");
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    assert_eq!(rgb(pixel_at(&art_shot, cx, cy)), stubs::ART_COLOR, "the centre of the art box shows the album art colour");
    assert!(
        rgb_close(rgb(pixel_at(&art_shot, x0, y0)), rgb(pixel_at(&plain_shot, x0, y0))),
        "the corner of the art box is masked back to the surrounding background, unchanged from the icon frame"
    );
    let r = (x1 - x0) as f32 / 2.0;
    let (dx, dy) = (cx - (r * 0.85).round() as u32, cy - (r * 0.85).round() as u32);
    assert!(
        !rgb_close(rgb(pixel_at(&art_shot, dx, dy)), stubs::ART_COLOR),
        "the art is a full circle: the diagonal inside the square but outside the disc carries no art"
    );
    assert_eq!(rgb(pixel_at(&art_shot, cx - (r * 0.85) as u32, cy)), stubs::ART_COLOR, "the disc reaches the box edge along its midline");

    let out = out_dir("media-peek-art");
    script::run(&mut sim, "peek media\ntick 16\n", &out).expect("peek starts");
    sim.settle();
    let peek_plain = {
        let mut s = self::sim();
        s.tick(400);
        script::run(&mut s, "peek media\ntick 16\n", &out).expect("peek starts");
        s.settle();
        s.shot()
    };
    let peek_art = sim.shot();
    let (px0, py0, px1, py1) = diff::bbox_of_ink(&peek_art, &peek_plain).expect("the peek repaints the icon box with art");
    let (pcx, pcy) = ((px0 + px1) / 2, (py0 + py1) / 2);
    assert_eq!(rgb(pixel_at(&peek_art, pcx, pcy)), stubs::ART_COLOR, "the pill peek centre shows the album art colour");
    assert!(
        rgb_close(rgb(pixel_at(&peek_art, px0, py0)), rgb(pixel_at(&peek_plain, px0, py0))),
        "the pill peek art corner stays on the pill background"
    );
    let pr = (px1 - px0) as f32 / 2.0;
    let (pdx, pdy) = (pcx - (pr * 0.85).round() as u32, pcy - (pr * 0.85).round() as u32);
    assert!(!rgb_close(rgb(pixel_at(&peek_art, pdx, pdy)), stubs::ART_COLOR), "the pill peek art is a full circle too");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_volume_peek_settles_back_to_status_without_drift() {
    let out = out_dir("volume-peek");
    let mut sim = sim_slow();
    script::run(&mut sim, "peek volume\ntick 16\n", &out).expect("peek starts");
    let heights = frames_during(&mut sim, &["tick 16\n"; 200], &out, |s| card_height(&s.shot()));
    assert_monotonic(&heights[..], "volume peek -> status");

    sim.settle_through_timers();
    let end = sim.shot();
    let fresh = fresh_shot("", &out);
    assert_eq!(diff::compare(&end, &fresh).unwrap().fraction(), 0.0, "final pill frame drifts from a fresh status render");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn dnd_toggle_on_the_notifications_page_settles_without_drift() {
    let out = out_dir("dnd-toggle");
    let mut sim = sim_slow();
    script::run(&mut sim, "open notif\n", &out).expect("open notif");
    sim.settle();
    script::run(&mut sim, "assert page=notif\n", &out).expect("notif settled");
    let paused_before = sim.model.notif.paused;

    sim.dispatch(Msg::SetDnd(!paused_before));
    let heights = frames_during(&mut sim, &["tick 16\n"; 30], &out, |s| card_height(&s.shot()));
    assert_monotonic(&heights, "dnd toggle");

    sim.settle();
    let end = sim.shot();
    let mut fresh = sim_slow();
    script::run(&mut fresh, "open notif\n", &out).expect("fresh notif");
    fresh.settle();
    fresh.dispatch(Msg::SetDnd(!paused_before));
    fresh.settle();
    let fresh_shot = fresh.shot();
    assert_eq!(diff::compare(&end, &fresh_shot).unwrap().fraction(), 0.0, "final dnd frame drifts from a fresh render of the toggled state");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn backspace_and_further_typing_reach_the_settled_launcher_field() {
    let out = out_dir("launcher-bs");
    let mut sim = sim();
    script::run(&mut sim, "open launcher\ntick 700\ntype fi\ntick 900\n", &out).expect("settled query");
    assert_eq!(sim.model.launcher.query, "fi");
    script::run(&mut sim, "key backspace\ntick 16\ntype r\ntick 16\n", &out).expect("backspace then retype");
    assert_eq!(sim.model.launcher.query, "fr", "backspace then a further key must land on the settled field");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn backspace_and_further_typing_reach_the_settled_emoji_field() {
    let out = out_dir("emoji-bs");
    let mut sim = sim();
    script::run(&mut sim, "open emoji\ntick 700\ntype fi\ntick 900\n", &out).expect("settled query");
    assert_eq!(sim.model.emoji.query, "fi");
    script::run(&mut sim, "key backspace\ntick 16\ntype r\ntick 16\n", &out).expect("backspace then retype");
    assert_eq!(sim.model.emoji.query, "fr", "backspace then a further key must land on the settled field");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn backspace_to_empty_hides_the_launcher_search_field() {
    let out = out_dir("launcher-bs-empty");
    let mut sim = sim();
    script::run(&mut sim, "open launcher\ntick 700\ntype f\ntick 900\n", &out).expect("settled query");
    assert_eq!(sim.model.launcher.query, "f");
    script::run(&mut sim, "key backspace\ntick 900\n", &out).expect("clear");
    assert_eq!(sim.model.launcher.query, "", "backspace on the last character clears the query");
    assert!(sim.model.presences.k(uxivil_model::presence::Key::Search) <= 0.0, "the field hides once empty");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn ctrl_a_selects_the_settled_field_so_the_next_key_replaces_it() {
    let out = out_dir("launcher-ctrl-a");
    let mut sim = sim();
    script::run(&mut sim, "open launcher\ntick 700\ntype fi\ntick 900\n", &out).expect("settled query");
    assert_eq!(sim.model.launcher.query, "fi");
    sim.select_all();
    sim.type_text("x");
    assert_eq!(sim.model.launcher.query, "x", "ctrl+a then a key replaces the whole query");
    let _ = std::fs::remove_dir_all(&out);
}

fn popup_pill_bottom(shot: &tiny_skia::Pixmap, card_top: u32, card_bottom: u32) -> u32 {
    let x = (crate::layout::SOLO_X + crate::layout::PANEL_W - 40.0) as u32;
    let w = shot.width() as usize;
    let fill = shot.pixels()[(card_bottom - 3) as usize * w + x as usize];
    let mut bottom = card_top;
    for y in card_top..card_bottom - 3 {
        let p = shot.pixels()[y as usize * w + x as usize];
        let d = |a: u8, b: u8| (a as i32 - b as i32).abs();
        if d(p.red(), fill.red()).max(d(p.green(), fill.green())).max(d(p.blue(), fill.blue())) > 10 {
            bottom = y;
        }
    }
    bottom
}

#[test]
fn a_notification_popup_with_actions_pads_the_pill_row_and_centres_its_pills() {
    let mut sim = sim();
    sim.dispatch(Msg::Notif(uxivil_core::notify::Notifications { available: true, paused: false, waiting: 0, items: vec![stubs::popup_with_actions(9)] }));
    sim.tick(500);
    let shot = sim.shot();
    let top = crate::layout::CARD_TOP as u32;
    let bottom = card_bottom(&shot) as u32;
    let pill_bottom = popup_pill_bottom(&shot, top, bottom);
    let gap = bottom as f32 - pill_bottom as f32;
    assert!((gap - crate::layout::POPUP_PAD).abs() <= 1.5, "pill row bottom {pill_bottom} to card bottom {bottom} is {gap}px, want PAD {}", crate::layout::POPUP_PAD);

    let want_h = crate::layout::popup_h(true, true, 0.0);
    let measured_h = bottom as f32 - top as f32;
    assert!((measured_h - want_h).abs() <= 1.5, "measured popup height {measured_h} does not match layout::popup_h {want_h}");
}

fn crop(shot: &tiny_skia::Pixmap, x0: u32, y0: u32, x1: u32, y1: u32) -> tiny_skia::Pixmap {
    let rect = tiny_skia::IntRect::from_ltrb(x0 as i32, y0 as i32, x1 as i32, y1 as i32).expect("valid crop rect");
    shot.clone_rect(rect).expect("crop within the shot")
}

fn strong_fraction(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> f64 {
    let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
    let strong = a.pixels().iter().zip(b.pixels()).filter(|(x, y)| d(x.red(), y.red()).max(d(x.green(), y.green())).max(d(x.blue(), y.blue())) > 12).count();
    strong as f64 / a.pixels().len() as f64
}

fn tiles_row_pixmap(sim: &mut Sim) -> tiny_skia::Pixmap {
    let geom = crate::views::root::geometry(&sim.model);
    let (_, r) = *geom.tiles.first().expect("wifi is the first tile");
    let shot = sim.shot();
    let x0 = (r.x - 2.0).round().max(0.0) as u32;
    let y0 = (r.y - 2.0).round().max(0.0) as u32;
    let x1 = (geom.card.x + geom.card.w - crate::layout::PAD).round().min(shot.width() as f32) as u32;
    let y1 = (r.y + r.h + 2.0).round() as u32;
    crop(&shot, x0, y0, x1, y1)
}

fn wifi_rect(sim: &Sim) -> uxivil_model::model::Rect {
    let geom = crate::views::root::geometry(&sim.model);
    let (_, r) = *geom.tiles.first().expect("wifi is the first tile");
    r
}

fn label_region_pixmap(sim: &mut Sim, narrow: uxivil_model::model::Rect) -> tiny_skia::Pixmap {
    let shot = sim.shot();
    let x0 = (narrow.x + narrow.h + crate::layout::GAP_S).round().max(0.0) as u32;
    let x1 = (x0 as f32 + 24.0).round().min(shot.width() as f32).max(x0 as f32 + 1.0) as u32;
    let y0 = (narrow.y + 2.0).round().max(0.0) as u32;
    let y1 = (narrow.y + narrow.h - 2.0).round().max(y0 as f32 + 1.0) as u32;
    crop(&shot, x0, y0, x1, y1)
}

fn mean_luminance(p: &tiny_skia::Pixmap) -> f32 {
    let px = p.pixels();
    if px.is_empty() {
        return 0.0;
    }
    let sum: f32 = px.iter().map(|c| (c.red() as f32 + c.green() as f32 + c.blue() as f32) / 3.0).sum();
    sum / px.len() as f32
}

#[test]
fn a_tile_widening_into_a_second_column_paints_a_monotonic_edge_that_lands_exactly() {
    let out = out_dir("tile-span");
    let mut sim = sim_slow();
    sim.hold_open();
    sim.model.air.available = true;
    sim.model.tiles.set_on(Tile::Air, true);
    sim.model.tiles.set_on(Tile::Settings, true);
    script::run(&mut sim, "open panel\ntick 3000\nassert open\n", &out).expect("panel settled");
    assert_eq!(sim.model.shown_tiles().len(), 8, "eight tiles fill two even rows of four");
    let narrow_row = tiles_row_pixmap(&mut sim);
    let narrow_rect = wifi_rect(&sim);

    sim.model.tiles.set_on(Tile::Settings, false);
    let mut widening = Vec::new();
    let mut label_alphas = Vec::new();
    for frame in 0..400 {
        script::run(&mut sim, "tick 16\n", &out).expect("script step");
        widening.push(strong_fraction(&tiles_row_pixmap(&mut sim), &narrow_row) as f32);
        label_alphas.push(mean_luminance(&label_region_pixmap(&mut sim, narrow_rect)));
        if (sim.model.tile_span_k(Tile::Wifi) - 1.0).abs() < 0.002 && sim.model.shown_tiles().len() == 7 {
            break;
        }
        assert!(frame < 399, "the widening never settled");
    }
    assert_monotonic(&widening, "wifi tile widening away from its narrow resting picture");
    assert_monotonic(&label_alphas, "wifi tile label ink rising monotonically while widening");
    script::run(&mut sim, "tick 3000\n", &out).expect("fully settle wide");
    assert!(
        (sim.model.tile_span_k(Tile::Wifi) - 1.0).abs() < 0.002,
        "the width chase has settled on the wide span before comparing rest positions: {}",
        sim.model.tile_span_k(Tile::Wifi)
    );
    assert_eq!(sim.model.shown_tiles().len(), 7, "hiding the settings tile spares a cell on the first row");
    let wide_row = tiles_row_pixmap(&mut sim);
    assert!(strong_fraction(&narrow_row, &wide_row) > 0.05, "widening must actually repaint the row");
    let resting_label = mean_luminance(&label_region_pixmap(&mut sim, narrow_rect));
    let last_label = *label_alphas.last().expect("widening produced frames");
    assert!(
        (last_label - resting_label).abs() < 1.0,
        "label ink lands exactly on its resting value: last {last_label} vs resting {resting_label}"
    );

    sim.model.tiles.set_on(Tile::Settings, true);
    let narrowing = frames_during(&mut sim, &["tick 16\n"; 160], &out, |s| strong_fraction(&tiles_row_pixmap(s), &wide_row) as f32);
    assert_monotonic(&narrowing, "wifi tile narrowing away from its wide resting picture");
    script::run(&mut sim, "tick 3000\n", &out).expect("fully settle narrow");
    assert!(
        sim.model.tile_span_k(Tile::Wifi) < 0.002,
        "the width chase has settled back on the narrow span before comparing rest positions: {}",
        sim.model.tile_span_k(Tile::Wifi)
    );
    let final_row = tiles_row_pixmap(&mut sim);
    let d = strong_fraction(&final_row, &narrow_row);
    assert!(d < 0.01, "reversing settles back exactly on the one-cell resting picture: {d} still differs");
    let _ = std::fs::remove_dir_all(&out);
}

fn near(p: tiny_skia::PremultipliedColorU8, c: iced::Color) -> bool {
    let p = p.demultiply();
    let want = |v: f32| (v * 255.0).round() as i32;
    let d = |a: u8, b: i32| (a as i32 - b).abs();
    d(p.blue(), want(c.r)).max(d(p.green(), want(c.g))).max(d(p.red(), want(c.b))) < 12
}

fn run_from(shot: &tiny_skia::Pixmap, y: u32, x0: u32, hit: impl Fn(tiny_skia::PremultipliedColorU8) -> bool) -> u32 {
    let w = shot.width();
    let row = &shot.pixels()[(y * w) as usize..][..w as usize];
    (x0..w).take_while(|&x| hit(row[x as usize])).count() as u32
}

fn timer_fill(shot: &tiny_skia::Pixmap) -> (f32, f32) {
    let fill = t::primary(1.0);
    let card_bg = t::surface_container_highest(1.0);
    let trackish = move |p| !near(p, card_bg);
    let left = (crate::layout::SOLO_X + crate::layout::PAD) as u32;
    let mut rows: Vec<u32> = Vec::new();
    for y in crate::layout::CARD_TOP as u32..shot.height() {
        let span = run_from(shot, y, left, trackish);
        if (span as f32 - crate::layout::CONTENT_W).abs() <= 2.0 {
            rows.push(y);
        }
    }
    assert!(!rows.is_empty(), "no full-width timer track row was painted");
    let y = rows[rows.len() / 2];
    (run_from(shot, y, left, move |p| near(p, fill)) as f32, run_from(shot, y, left, trackish) as f32)
}

#[test]
fn the_timer_fill_is_exactly_its_progress_of_the_track() {
    let out = out_dir("timer-fill");
    let mut sim = sim();
    sim.hold_open();
    script::run(&mut sim, "open timer\ntick 900\nassert page=timer\ntimer 1\ntick 900\n", &out).expect("timer page");
    for elapsed in [0u64, 3, 6] {
        if elapsed > 0 {
            script::run(&mut sim, "tick 3000\n", &out).expect("run the timer");
        }
        let k = sim.model.timer_progress();
        let (fill, track) = timer_fill(&sim.shot());
        assert_eq!(track, crate::layout::CONTENT_W, "the track spans the card's content width");
        assert!((fill - k * track).abs() <= 1.0, "at {elapsed} s progress is {k}: fill {fill} px of a {track} px track, want {}", k * track);
    }
    assert!(sim.model.timer_progress() > 0.0, "the timer actually advanced while ticking");
    let _ = std::fs::remove_dir_all(&out);
}

pub use diff::lit_pixels;

pub const LIT: u32 = 100;

pub fn card_lit(sim: &mut Sim) -> usize {
    let shot = sim.shot();
    let card = sim.model.geom().card;
    let bottom = card_bottom(&shot);
    lit_pixels(&shot, (card.x + 4.0) as u32..=(card.x + card.w - 4.0) as u32, (crate::layout::CARD_TOP + 4.0) as u32..=(bottom - 4.0).max(crate::layout::CARD_TOP + 5.0) as u32, LIT)
}

#[test]
fn every_page_switch_keeps_a_page_worth_of_content_lit_at_its_midpoint() {
    for page in uxivil_model::nav::Page::ALL {
        let mut sim = sim();
        let out = out_dir("midpoints");
        script::run(&mut sim, "open panel\ntick 1200\n", &out).expect("panel opened");
        let root = card_lit(&mut sim);
        sim.dispatch(uxivil_model::model::Msg::Go(page));
        for _ in 0..40 {
            if sim.model.nav.view.progress() >= 0.5 {
                break;
            }
            sim.tick(8);
        }
        let p = sim.model.nav.view.progress();
        assert!((0.4..=0.6).contains(&p), "{page:?}: the midpoint frame is at p = {p}");
        let mid = card_lit(&mut sim);
        sim.settle();
        let rest = card_lit(&mut sim);
        let floor = root.min(rest) as f32 * 0.5;
        assert!(mid as f32 >= floor, "root → {page:?} at p = {p:.2}: {mid} lit pixels against {root} on root and {rest} on the page — a moment with neither page drawn");
        let _ = std::fs::remove_dir_all(&out);
    }
}

#[test]
fn a_finger_held_half_way_across_any_paging_surface_sees_a_page_worth_of_content() {
    use uxivil_model::model::{Msg, SWIPE_PX};
    use uxivil_model::nav::Page;
    let apps: Vec<uxivil_core::apps::App> = (0..40)
        .map(|i| uxivil_core::apps::App { id: format!("a{i}.desktop"), name: format!("App {i}"), comment: String::new(), exec: "/bin/true".into(), terminal: false, icon: String::new(), wm_class: String::new(), icon_path: None, icon_rgba: None, mimes: Vec::new() })
        .collect();
    for page in [Page::Apps, Page::Cal] {
        let mut sim = sim();
        let out = out_dir("held-paging");
        script::run(&mut sim, "open panel\ntick 1200\n", &out).expect("panel opened");
        sim.dispatch(Msg::Go(page));
        sim.tick(1200);
        if page == Page::Apps {
            sim.dispatch(Msg::AppsLoaded(apps.clone()));
            sim.tick(1200);
            assert!(sim.model.app_pages() >= 2, "forty apps make more than one page");
        }
        let rest = card_lit(&mut sim);
        assert!(rest > 300, "{page:?} at rest lights the card: {rest}");
        let card = sim.model.geom().card;
        let (x0, y0) = (card.x + card.w - 30.0, crate::layout::CARD_TOP + card_height(&sim.shot()) * 0.6);
        sim.move_to(x0, y0);
        sim.press();
        for tenths in 1..=9 {
            sim.move_to(x0 - SWIPE_PX * tenths as f32 / 10.0, y0);
            sim.tick(16);
            let p = match page {
                Page::Apps => sim.model.launcher.page.progress(),
                _ => sim.model.cal.page.progress(),
            };
            assert!((p - tenths as f32 / 10.0).abs() < 0.02, "{page:?}: the finger sets the progress: {p}");
            let lit = card_lit(&mut sim);
            assert!(lit as f32 >= rest as f32 * 0.5, "{page:?} held at {p:.1}: {lit} lit pixels against {rest} at rest — the page under the finger went blank");
        }
        sim.release();
        sim.tick(1500);
        let _ = std::fs::remove_dir_all(&out);
    }
}

#[test]
fn hovering_a_row_with_controls_never_moves_or_resizes_what_it_says() {
    let mut sim = sim();
    let out = out_dir("row-hover");
    let broken = uxivil_core::caldav::Status { account: "cal.example".into(), list: Vec::new(), error: Some("Wrong user name or password".into()), writable: true };
    sim.dispatch(uxivil_model::model::Msg::Caldav(uxivil_core::caldav::Remote { accounts: vec![broken], syncing: false }));
    script::run(&mut sim, "open sources\ntick 1200\nshot rest\n", &out).expect("the calendars page opens");
    let rest = sim.shot();
    let card = sim.model.geom().card;
    let rows = sim.model.calendar_rows();
    let account = rows.iter().position(|r| r.account.is_some()).expect("an account row is listed");
    let pitch = crate::layout::CAL_SOURCE_PITCH;
    let bottom = card_bottom(&rest);
    let mid = bottom - (rows.len() - account) as f32 * pitch + pitch / 2.0;
    let text = (card.x + 40.0) as u32..=(card.x + card.w - 110.0) as u32;
    let band = (mid - pitch / 2.0) as u32..=(mid + pitch / 2.0) as u32;
    let plain = render::backdrop(rest.width(), rest.height());
    let before = ink_box_in(&rest, &plain, text.clone(), band.clone()).expect("the row says something at rest");
    script::run(&mut sim, &format!("move {} {mid}\ntick 600\nshot hovered\n", card.x + card.w - 60.0), &out).expect("the pointer rests on the row");
    assert_eq!(sim.model.hover.cal_row, Some(uxivil_model::presence::id_of(&rows[account].name)), "the pointer is on the row that carries the controls");
    let hovered = sim.shot();
    assert_eq!(card_height(&hovered), card_height(&rest), "a hover never grows the card");
    let after = ink_box_in(&hovered, &plain, text, band).expect("it still says it");
    assert_eq!(after, before, "its name and the line under it stay exactly where they were");
}

#[test]
fn every_island_item_inks_on_the_same_rows_text_and_glyphs_alike() {
    use uxivil_model::model::Item;
    let mut sim = sim();
    let out = out_dir("island-centres");
    script::run(&mut sim, "tick 900\nshot island\n", &out).expect("the island draws");
    let shot = sim.shot();
    let mut centres: Vec<(String, f32)> = Vec::new();
    for (i, _) in sim.model.drag.pills.all() {
        let r = sim.model.geom().rect(Item::Pill(i));
        if r.w <= 0.0 {
            continue;
        }
        let Some((top, bottom)) = diff::ink_span(&shot, r.x as u32..=(r.x + r.w) as u32, r.y as u32..=(r.y + r.h) as u32, |_, _| local_background_lum(&shot, r.x, r.y)) else { continue };
        centres.push((format!("{i:?}"), (top + bottom) / 2.0));
    }
    assert!(centres.len() > 4, "the island draws its items: {centres:?}");
    let high = centres.iter().map(|(_, c)| *c).fold(f32::MIN, f32::max);
    let low = centres.iter().map(|(_, c)| *c).fold(f32::MAX, f32::min);
    assert!(high - low <= 1.0, "every island item inks on the same rows, text as much as glyphs: {centres:?}");
}

fn local_background_lum(shot: &tiny_skia::Pixmap, x: f32, y: f32) -> u32 {
    diff::luminance(shot, (x - 3.0).max(0.0) as u32, y as u32)
}

fn item_ink_offset(sim: &mut Sim, item: uxivil_model::pill_items::PillItem, label: &str) -> f32 {
    use uxivil_model::model::Item;
    let r = sim.model.geom().rect(Item::Pill(item));
    assert!(r.w > 0.0, "{label} is not shown by the sim, fix the test setup");
    let shot = sim.shot();
    let (top, bottom) = diff::ink_span(&shot, r.x as u32..=(r.x + r.w) as u32, r.y as u32..=(r.y + r.h) as u32, |_, _| local_background_lum(&shot, r.x, r.y)).unwrap_or_else(|| panic!("{label} paints nothing in its own cell {r:?}"));
    let ink_centre = (top + bottom) / 2.0;
    let cell_centre = r.y + r.h / 2.0;
    ink_centre - cell_centre
}

#[test]
fn every_island_item_inks_within_half_a_pixel_of_its_cell_centre() {
    use uxivil_model::pill_items::PillItem;
    let mut sim = sim();
    sim.tick(900);
    let mut offsets: Vec<(String, f32)> = Vec::new();

    for signal in [10u8, 30, 50, 70, 100] {
        sim.model.net.wifi.as_mut().expect("stub wifi").signal = signal;
        offsets.push((format!("wifi signal {signal}"), item_ink_offset(&mut sim, PillItem::Wifi, "wifi")));
    }
    sim.model.net.wifi = None;
    sim.model.net.wired = true;
    offsets.push(("wifi (ethernet)".into(), item_ink_offset(&mut sim, PillItem::Wifi, "wifi")));
    sim.model.net.wired = false;
    offsets.push(("wifi (off)".into(), item_ink_offset(&mut sim, PillItem::Wifi, "wifi")));
    sim.model.net.wifi = Some(uxivil_core::network::Wifi { signal: 82, ..Default::default() });

    for (vol, muted) in [(0u8, false), (20, false), (50, false), (80, false), (100, false), (50, true)] {
        sim.model.audio.volume = vol;
        sim.model.audio.muted = muted;
        offsets.push((format!("volume {vol} muted {muted}"), item_ink_offset(&mut sim, PillItem::Volume, "volume")));
    }

    for (pct, charging) in [(5u8, false), (20, false), (40, false), (60, false), (80, false), (100, false), (50, true)] {
        sim.model.bat.percent = Some(pct);
        sim.model.bat.charging = charging;
        offsets.push((format!("battery {pct} charging {charging}"), item_ink_offset(&mut sim, PillItem::Battery, "battery")));
    }
    sim.model.bat.percent = Some(74);
    sim.model.bat.charging = false;

    offsets.push(("bluetooth".into(), item_ink_offset(&mut sim, PillItem::Bluetooth, "bluetooth")));
    sim.model.tiles.set_on(Tile::Vpn, true);
    let mut net = sim.model.net.clone();
    net.vpns[0].active = true;
    sim.dispatch(Msg::Net(net));
    sim.tick(900);
    offsets.push(("vpn".into(), item_ink_offset(&mut sim, PillItem::Vpn, "vpn")));
    offsets.push(("bell".into(), item_ink_offset(&mut sim, PillItem::Bell, "bell")));
    offsets.push(("apps".into(), item_ink_offset(&mut sim, PillItem::Apps, "apps")));
    offsets.push(("clock".into(), item_ink_offset(&mut sim, PillItem::Clock, "clock")));
    offsets.push(("workspaces".into(), item_ink_offset(&mut sim, PillItem::Workspaces, "workspaces")));

    let bad: Vec<String> = offsets.iter().filter(|(_, off)| off.abs() > 0.5).map(|(name, off)| format!("{name}: {off:+.2}px")).collect();
    assert!(bad.is_empty(), "these island items ink off their cell centre: {}", bad.join(", "));
}

fn span_chase_sim() -> Sim {
    let mut sim = sim();
    for t in [Tile::Dnd, Tile::Power, Tile::Kb, Tile::Shot] {
        sim.model.tiles.set_on(t, false);
    }
    sim.dispatch(Msg::Net(uxivil_core::network::Network {
        available: true,
        wifi_enabled: true,
        wifi: Some(uxivil_core::network::Wifi { ssid: "Neighboring Household Extended".into(), signal: 82, freq_mhz: 5180, device: "wlan0".into() }),
        wired: false,
        vpns: Vec::new(),
        aps: Vec::new(),
    }));
    sim.dispatch(Msg::Bt(uxivil_core::bluetooth::Bluetooth {
        present: true,
        service: true,
        powered: true,
        discovering: false,
        blocked: false,
        devices: vec![uxivil_core::bluetooth::Device { name: "Overhead Studio Headphones Pro".into(), connected: true, paired: true, ..Default::default() }],
    }));
    sim.dispatch(Msg::GridEdit(true));
    sim.tick(400);
    sim
}

fn collect_leaves(node: &iced::advanced::layout::Node, out: &mut Vec<iced::Rectangle>) {
    if node.children().is_empty() {
        if node.bounds().width > 0.0 && node.bounds().height > 0.0 {
            out.push(node.bounds());
        }
        return;
    }
    for c in node.children() {
        collect_leaves(c, out);
    }
}

fn leaves_in(el: Element<'_, Msg>, renderer: &iced::Renderer, max: iced::Size) -> Vec<iced::Rectangle> {
    let mut tree = iced::advanced::widget::Tree::new(&el);
    let limits = iced::advanced::layout::Limits::new(iced::Size::ZERO, max);
    let node = el.as_widget().layout(&mut tree, renderer, &limits);
    let mut out = Vec::new();
    collect_leaves(&node, &mut out);
    out
}

#[test]
fn dragging_a_tile_chases_its_span_without_wrapping_the_label() {
    let mut sim = span_chase_sim();
    assert_eq!(sim.model.shown_tiles(), vec![Tile::Wifi, Tile::Bt], "exactly one row of two tiles, wifi wide and bt narrow");
    let g = crate::views::root::geometry(&sim.model);
    let wifi_r = g.tiles.iter().find(|(t, _)| *t == Tile::Wifi).expect("a wifi tile").1;
    let bt_r = g.tiles.iter().find(|(t, _)| *t == Tile::Bt).expect("a bt tile").1;
    sim.dispatch(Msg::EditGrab(wifi_r.center().0, wifi_r.center().1));
    sim.tick(300);
    sim.dispatch(Msg::EditMove(bt_r.center().0, bt_r.center().1));
    assert_eq!(sim.model.shown_tiles()[0], Tile::Bt, "bt takes over wifi's vacated wide slot");
    assert!(sim.model.tile_span_k(Tile::Wifi) > 0.9, "wifi starts wide (span 2)");
    assert!(sim.model.tile_span_k(Tile::Bt) < 0.1, "bt starts narrow (span 1)");

    let cols = tiles::columns(sim.model.shown_tiles().len(), sim.model.settings.cfg.tile_columns);
    let cell = crate::layout::tile_cell_in(crate::layout::CONTENT_W, cols);
    let row_h = crate::layout::TILE_H;
    let bt_col = 0;
    let icon_size = crate::layout::tile_icon(row_h);
    let one_line = crate::layout::TEXT;

    let label_leaf = |leaves: &[iced::Rectangle], tile_h: f32| -> Option<iced::Rectangle> {
        leaves.iter().copied().find(|r| (r.height - icon_size).abs() > 1.0 && (r.height - tile_h).abs() > 1.0)
    };

    let mut carried_widths = Vec::new();
    let mut carried_label_widths = Vec::new();
    let mut grid_widths = Vec::new();
    let mut frames = 0;
    let mut canvas = render::Canvas::new(SURFACE_W, SURFACE_H, 1.0);
    while sim.model.animating() {
        assert!(frames < 200, "the span chase never settled after {frames} frames");
        let (_, wifi_h) = sim.model.held_size();
        let ghost = crate::views::root::ghost(&sim.model, 1.0).expect("wifi stays held through the chase");
        let ghost_leaves = leaves_in(ghost, canvas.renderer(), iced::Size::new(SURFACE_W as f32, SURFACE_H as f32));
        if let Some(r) = label_leaf(&ghost_leaves, wifi_h) {
            assert!(r.height <= one_line + 1.0, "frame {frames}: the carried wifi tile's label wrapped, its text leaf is {}px tall for a {one_line}px line (k={:.3})", r.height, sim.model.tile_span_k(Tile::Wifi));
            carried_label_widths.push(r.width);
        }
        carried_widths.push(sim.model.held_size().0);

        let grid = crate::views::root::tile_grid(&sim.model, crate::layout::CONTENT_W, 1.0);
        let grid_leaves = leaves_in(grid, canvas.renderer(), iced::Size::new(crate::layout::CONTENT_W, 200.0));
        if let Some(r) = label_leaf(&grid_leaves, row_h) {
            let h = r.height;
            assert!(h <= one_line + 1.0, "frame {frames}: bt's label wrapped in the grid, its text leaf is {h}px tall for a {one_line}px line (k_bt={:.3})", sim.model.tile_span_k(Tile::Bt));
        }
        let bt_tw = uxivil_model::motion::lerp(tiles::span_w(cell, crate::layout::TILE_GAP, bt_col, 1), tiles::span_w(cell, crate::layout::TILE_GAP, bt_col, 2), sim.model.tile_span_k(Tile::Bt));
        grid_widths.push(bt_tw);

        frames += 1;
        sim.tick(FRAME_MS);
    }
    assert!(frames > 5, "the chase should take several frames to settle, not one: took {frames}");
    assert!(sim.model.tile_span_k(Tile::Wifi) < 0.01, "wifi ends narrow (span 1)");
    assert!(sim.model.tile_span_k(Tile::Bt) > 0.99, "bt ends wide (span 2)");
    assert_monotonic(&carried_widths, "the carried wifi tile's box width");
    let (first, last) = (carried_label_widths[0], carried_label_widths[carried_label_widths.len() - 1]);
    assert!(carried_label_widths.iter().all(|w| (w - first).abs() < 0.5), "the carried label keeps the layout it had where it came from: its text is laid out at {first}px on the first frame and {last}px on the last; only its plate shrinks");
    assert_monotonic(&grid_widths, "the grid bt tile's box width");
}

#[test]
fn a_swiped_notice_travels_whole_and_is_never_cut_at_the_slot_it_left() {
    let out = out_dir("swipe");
    {
        let page = "";
        let mut sim = Sim::new(&Options { anim_scale: 4.0, ..Options::default() });
        script::run(&mut sim, &format!("{page}tick 900\n"), &out).expect("settle");
        let mut items = stubs::notifications();
        items.items.push(uxivil_core::notify::Notif {
            id: 77,
            app: "Discord".into(),
            summary: "Ada: are you coming tonight?".into(),
            fresh: true,
            body: "The table is booked for eight, bring the cards".into(),
            ..Default::default()
        });
        sim.dispatch(Msg::Notif(items));
        script::run(&mut sim, "tick 1200\n", &out).expect("the notice shows");
        let shot = sim.shot();
        let plain = render::backdrop(shot.width(), shot.height());
        let band = (crate::layout::CARD_TOP as u32 + 4)..=(shot.height() - 1);
        let rest = ink_box_in(&shot, &plain, 0..=shot.width() - 1, band.clone()).expect("a notice is drawn");
        let wide = rest.2 - rest.0;
        script::run(&mut sim, &format!("move {} {}\npress\n", rest.0 + 60, rest.1 + 20), &out).expect("press");
        for step in 1..=4 {
            script::run(&mut sim, &format!("move {} {}\n", rest.0 + 60 + step * 16, rest.1 + 20), &out).expect("drag");
            let frame = sim.shot();
            let now = ink_box_in(&frame, &plain, 0..=frame.width() - 1, band.clone()).expect("it is still drawn");
            assert!(now.2 - now.0 + 2 >= wide, "a notice dragged {step} steps is cut at the slot it left: {} wide, was {wide}", now.2 - now.0);
            let moved = sim.model.popups().iter().any(|(it, _, dx)| it.id == 77 && dx.abs() > 0.0);
            assert!(moved, "the finger is carrying it");
        }
        script::run(&mut sim, "release\ntick 400\n", &out).expect("release");
    }
}

#[test]
fn every_item_is_lifted_at_exactly_the_size_it_was_drawn() {
    use uxivil_model::model::Zone;
    for zone in [Zone::Island, Zone::Stack, Zone::Grid] {
        let mut sim = sim();
        sim.tick(900);
        script::run(&mut sim, "open panel\ntick 1500\nedit on\ntick 1500\n", &out_dir("lift-size")).expect("the editor opens");
        for item in sim.model.shown_items(zone) {
            let r = sim.model.geom().rect(item);
            sim.dispatch(Msg::EditGrab(r.center().0, r.center().1));
            let held = sim.model.held().expect("a press on a drawn item picks something up");
            let carried = sim.model.geom().rect(held);
            let (w, h) = sim.model.held_size();
            assert!((w - carried.w).abs() < 0.51 && (h - carried.h).abs() < 0.51, "{held:?} is lifted at {w}x{h} where it was drawn {}x{}", carried.w, carried.h);
            sim.dispatch(Msg::EditDrop);
            sim.tick(1500);
        }
        let _ = std::fs::remove_dir_all(out_dir("lift-size"));
    }
}

#[test]
fn picking_an_island_item_up_never_moves_the_items_beside_it() {
    use uxivil_model::model::{Item, Zone};
    let mut sim = sim();
    sim.tick(900);
    script::run(&mut sim, "open panel\ntick 1500\nedit on\ntick 1500\n", &out_dir("island-pickup")).expect("the editor opens");
    let band = |sim: &mut Sim| {
        let shot = sim.shot();
        let plain = render::backdrop(shot.width(), shot.height());
        let b = sim.model.geom().pill.iter().fold(uxivil_model::geom::Rect::default(), |acc, (_, r)| if acc.w == 0.0 { *r } else { uxivil_model::geom::Rect { x: acc.x.min(r.x), y: acc.y, w: (r.x + r.w).max(acc.x + acc.w) - acc.x.min(r.x), h: acc.h } });
        ink_box_in(&shot, &plain, 0..=SURFACE_W - 1, b.y as u32..=(b.y + b.h) as u32).expect("the island paints something")
    };
    let rest = band(&mut sim);
    for item in sim.model.shown_items(Zone::Island) {
        let Item::Pill(picked) = item else { continue };
        let r = sim.model.geom().rect(item);
        sim.dispatch(Msg::EditGrab(r.center().0, r.center().1));
        let held = sim.model.held();
        let now = band(&mut sim);
        assert_eq!((now.0, now.2), (rest.0, rest.2), "picking up {picked:?} (held {held:?}) redrew the island from {}..{} where it was {}..{}", now.0, now.2, rest.0, rest.2);
        sim.dispatch(Msg::EditDrop);
        sim.tick(1500);
    }
    let _ = std::fs::remove_dir_all(out_dir("island-pickup"));
}

#[test]
fn every_island_item_is_drawn_at_the_whole_pixel_width_its_geometry_claims() {
    let mut sim = sim();
    sim.tick(900);
    for (i, r) in sim.island_seats() {
        assert_eq!(r.w, r.w.round(), "{i:?} claims a fractional slot {}px wide, so its glyphs land between pixels", r.w);
        assert_eq!(r.w, crate::views::pill::item_px(&sim.model, i), "{i:?} is laid out at one width and measured at another", );
        assert_eq!(r.x, r.x.round(), "{i:?} starts at a fraction of a pixel");
    }
}

#[test]
fn a_reply_field_unrolls_inside_the_popup_and_the_row_without_a_snap_and_leaves_the_same_way() {
    let out = std::env::temp_dir().join("uxivil-reply");
    std::fs::create_dir_all(&out).expect("out dir");
    let mut sim = sim();
    sim.dispatch(Msg::Notif(uxivil_core::notify::Notifications { available: true, paused: false, waiting: 0, items: vec![stubs::replyable(9)] }));
    sim.tick(900);
    let closed = card_bottom(&sim.shot());
    sim.write_shot(&out.join("popup-closed.png")).expect("shot");
    sim.dispatch(Msg::NotifReply(9));
    let mut bottoms = vec![closed];
    for i in 0..40 {
        sim.tick(16);
        bottoms.push(card_bottom(&sim.shot()));
        if i == 6 {
            sim.write_shot(&out.join("popup-midway.png")).expect("shot");
        }
    }
    assert!(bottoms.windows(2).all(|w| w[1] >= w[0] - 0.01), "the popup only grows while the field arrives: {bottoms:?}");
    let grown = *bottoms.last().unwrap() - closed;
    assert!((grown - crate::layout::reply_row_h()).abs() <= 1.5, "the popup grew by the reply row, {grown} for {}", crate::layout::reply_row_h());
    assert!(bottoms.iter().filter(|b| **b > closed + 1.0 && **b < closed + grown - 1.0).count() >= 3, "and it grew over several frames: {bottoms:?}");
    let want = crate::layout::popup_h(true, true, 1.0);
    let measured = *bottoms.last().unwrap() - crate::layout::CARD_TOP;
    assert!((measured - want).abs() <= 1.5, "the open popup is layout::popup_h with the field: {measured} vs {want}");
    sim.type_text("on my way");
    sim.tick(200);
    sim.write_shot(&out.join("popup-typed.png")).expect("shot");
    assert_eq!(sim.model.replying_to(9), Some("on my way"), "keys reach the field inside the popup");
    sim.dispatch(Msg::Escape);
    let mut back = Vec::new();
    for _ in 0..40 {
        sim.tick(16);
        back.push(card_bottom(&sim.shot()));
    }
    assert!(back.windows(2).all(|w| w[1] <= w[0] + 0.01), "escape lets the field leave on one curve: {back:?}");
    assert!((back.last().unwrap() - closed).abs() <= 1.0, "and the popup is back at its closed height");

    sim.dispatch(Msg::Ipc(uxivil_model::ipc::Command::OpenPage(uxivil_model::nav::Page::Notif)));
    sim.tick(900);
    sim.dispatch(Msg::NotifReply(9));
    sim.tick(900);
    sim.write_shot(&out.join("page-open.png")).expect("shot");
    assert_eq!(sim.model.presences.k(uxivil_model::presence::Key::NotifReply(9)), 1.0, "the same field opens on the page row");
}
