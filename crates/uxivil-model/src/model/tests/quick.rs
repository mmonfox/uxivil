use super::super::*;
use super::support::*;
use uxivil_core::clipboard;

fn opened() -> Model {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::TogglePanel, at(0));
    m
}

#[test]
fn the_four_quick_tiles_are_hidden_until_the_palette_puts_them_on() {
    let m = model();
    for t in [Tile::Caffeine, Tile::Clipboard, Tile::Timer, Tile::Profile] {
        assert!(!m.tiles.is_on(t), "{t:?} must not sit on a fresh dashboard");
        assert!(m.tiles.index(t).is_some(), "{t:?} still belongs to the palette list");
        assert!(Tile::parse(t.name()).is_some());
    }
    assert_eq!(Tile::NATIVE.len(), 19);
}

#[test]
fn a_tile_is_only_offered_when_its_machine_can_run_it() {
    let mut m = model();
    for t in [Tile::Caffeine, Tile::Clipboard, Tile::Profile] {
        assert!(!m.tile_available(t), "{t:?} without its service is greyed out like Vpn");
    }
    assert!(m.tile_available(Tile::Timer), "a timer needs nothing but a clock");
    m.update(Msg::Caffeine(caffeine::Caffeine { available: true, on: false }), at(0));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: Vec::new(), ..Default::default() }), at(0));
    m.update(Msg::Profiles(profiles::Profiles { available: true, list: vec!["balanced".into()], active: "balanced".into() }), at(0));
    for t in [Tile::Caffeine, Tile::Clipboard, Tile::Profile] {
        assert!(m.tile_available(t), "{t:?}");
    }
}

#[test]
fn pressing_caffeine_asks_the_service_and_the_face_follows_the_child() {
    let mut m = model();
    m.update(Msg::Caffeine(caffeine::Caffeine { available: true, on: false }), at(0));
    assert!(!m.tile_state(Tile::Caffeine));
    let fx = m.update(Msg::SetCaffeine(true), at(1));
    assert_eq!(runs(&fx), vec![Action::SetCaffeine(true)]);
    assert!(!m.tile_state(Tile::Caffeine), "the face waits for the child, it never guesses");
    m.update(Msg::Caffeine(caffeine::Caffeine { available: true, on: true }), at(2));
    assert!(m.tile_state(Tile::Caffeine));
    let fx = m.update(Msg::SetCaffeine(false), at(3));
    assert_eq!(runs(&fx), vec![Action::SetCaffeine(false)]);
}

#[test]
fn pressing_the_profile_tile_cycles_only_the_listed_profiles() {
    let mut m = model();
    let two = profiles::Profiles { available: true, list: vec!["power-saver".into(), "balanced".into()], active: "power-saver".into() };
    m.update(Msg::Profiles(two), at(0));
    assert!(!m.tile_state(Tile::Profile), "only performance lights the tile");
    assert_eq!(m.profile_label(), "Power saver");
    let fx = m.update(Msg::ProfileCycle, at(1));
    assert_eq!(runs(&fx), vec![Action::SetProfile("balanced".into())]);
    assert_eq!(m.profiles.active, "balanced");
    let fx = m.update(Msg::ProfileCycle, at(2));
    assert_eq!(runs(&fx), vec![Action::SetProfile("power-saver".into())], "two profiles wrap without ever asking for performance");
    let three = profiles::Profiles { available: true, list: vec!["power-saver".into(), "balanced".into(), "performance".into()], active: "performance".into() };
    m.update(Msg::Profiles(three), at(3));
    assert!(m.tile_state(Tile::Profile));
}

#[test]
fn the_panel_watches_the_profile_only_while_it_is_open() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Profiles(profiles::Profiles { available: true, list: vec!["balanced".into()], active: "balanced".into() }), at(0));
    let fx = m.update(Msg::TogglePanel, at(1));
    assert!(runs(&fx).contains(&Action::ProfileWatch(true)));
    let fx = m.update(Msg::TogglePanel, at(2));
    assert!(runs(&fx).contains(&Action::ProfileWatch(false)));
}

#[test]
fn the_clipboard_page_polls_while_it_shows_and_rests_when_left() {
    let mut m = opened();
    let fx = m.update(Msg::Go(Page::Clipboard), at(10));
    assert!(runs(&fx).contains(&Action::ClipWatch(true)));
    let fx = m.update(Msg::Back, at(20));
    assert!(runs(&fx).contains(&Action::ClipWatch(false)));
}

#[test]
fn picking_an_entry_copies_it_and_closes_the_panel() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into()], ..Default::default() }), at(11));
    assert_eq!(m.clip_rows(), vec!["one", "two"]);
    assert!(!m.clip_empty());
    let fx = m.update(Msg::ClipPick("two".into()), at(12));
    assert!(runs(&fx).contains(&Action::ClipCopy("two".into())));
    assert!(!m.nav.is_open());
}

#[test]
fn removing_one_entry_rewrites_the_store_and_clearing_all_needs_a_second_tap() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into()], ..Default::default() }), at(11));
    let fx = m.update(Msg::ClipRemove(crate::presence::id_of("one")), at(12));
    assert_eq!(runs(&fx), vec![Action::ClipSave(vec!["two".into()])]);
    assert_eq!(m.clip_rows(), vec!["two"]);
    let fx = m.update(Msg::ClipClear, at(13));
    assert!(m.board.confirm.armed(), "the first tap only asks");
    assert!(runs(&fx).is_empty());
    let fx = m.update(Msg::ClipClear, at(14));
    assert_eq!(runs(&fx), vec![Action::ClipSave(Vec::new())]);
    assert!(m.clip_empty());
    assert!(!m.board.confirm.armed());
}

#[test]
fn nothing_leaves_the_clipboard_until_something_is_removed() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into()], ..Default::default() }), at(11));
    settle(&mut m, 400);
    assert!(m.board.leaving.is_empty());
    assert_eq!(m.presences.k(Key::ClipEntry(crate::presence::id_of("one"))), 1.0);
    assert_eq!(m.presences.k(Key::ClipEntry(crate::presence::id_of("two"))), 1.0);
}

#[test]
fn removing_one_entry_keeps_it_fading_in_place_while_the_list_below_it_closes_up() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into(), "three".into()], ..Default::default() }), at(11));
    settle(&mut m, 400);
    let mid = crate::presence::id_of("two");
    m.update(Msg::ClipRemove(mid), at(400));
    assert_eq!(m.board.entries, vec!["one".to_string(), "three".to_string()], "the live list drops it at once");
    assert!(m.board.leaving.iter().any(|(id, (at, _))| *id == mid && *at == 1), "the leaving entry remembers the slot it left from");
    let mut last_k = 2.0;
    for t in (400..=800).step_by(10) {
        m.update(Msg::Tick, at(t));
        let k = m.presences.k(Key::ClipEntry(mid));
        assert!(k <= last_k + 1e-6, "a leaving row's presence must fall, never rise, at {t}ms");
        last_k = k;
    }
    settle(&mut m, 800);
    assert_eq!(m.presences.k(Key::ClipEntry(mid)), 0.0);
    assert!(m.board.leaving.is_empty(), "it is swept once fully faded");
}

#[test]
fn removing_the_last_entry_hands_the_row_height_to_empty_without_a_dip() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["only".into()], ..Default::default() }), at(11));
    settle(&mut m, 400);
    let id = crate::presence::id_of("only");
    assert_eq!(m.presences.k(Key::ClipEntry(id)), 1.0);
    assert_eq!(m.presences.k(Key::ClipEmpty), 0.0);
    m.update(Msg::ClipRemove(id), at(400));
    assert!(m.clip_empty(), "the live list is empty at once");
    for t in (400..=800).step_by(10) {
        m.update(Msg::Tick, at(t));
        let leaving = m.presences.k(Key::ClipEntry(id));
        let empty = m.presences.k(Key::ClipEmpty);
        assert!((leaving + empty - 1.0).abs() < 1e-3, "at {t}ms leaving={leaving} empty={empty} should be complementary, not sequential");
    }
    settle(&mut m, 800);
    assert_eq!(m.presences.k(Key::ClipEntry(id)), 0.0);
    assert_eq!(m.presences.k(Key::ClipEmpty), 1.0);
}

#[test]
fn an_unanswered_clear_forgets_itself_after_the_timeout() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    let fx = m.update(Msg::ClipClear, at(11));
    let g = match fx.iter().find_map(|e| if let Effect::Timer { msg: Msg::ClipClearIdle(g), .. } = e { Some(*g) } else { None }) {
        Some(g) => g,
        None => panic!("a confirm must arm its own timeout"),
    };
    m.update(Msg::ClipClearIdle(g.wrapping_sub(1)), at(12));
    assert!(m.board.confirm.armed(), "a stale timeout leaves a fresh question alone");
    m.update(Msg::ClipClearIdle(g), at(13));
    assert!(!m.board.confirm.armed());
}

#[test]
fn a_timer_counts_down_from_its_preset_and_lights_the_tile() {
    let mut m = model();
    assert!(!m.tile_state(Tile::Timer));
    m.update(Msg::TimerPreset(5), at(0));
    assert!(m.tile_state(Tile::Timer));
    assert_eq!(clock_text(m.timer_left(at(0))), "5:00");
    assert_eq!(clock_text(m.timer_left(at(60_000))), "4:00");
    assert_eq!(clock_text(m.timer_left(at(299_500))), "0:01", "half a second left still reads as a second");
    assert_eq!(clock_text(m.timer_left(at(300_000))), "0:00");
    assert!((m.timer_progress() - 0.0).abs() < 1e-6);
    m.update(Msg::Tick, at(150_000));
    assert!((m.timer_progress() - 0.5).abs() < 0.01, "{}", m.timer_progress());
    assert_eq!(m.timer_text(), "2:30");
}

#[test]
fn pausing_holds_the_remainder_and_resuming_starts_from_it() {
    let mut m = model();
    m.update(Msg::TimerPreset(10), at(0));
    m.update(Msg::Tick, at(120_000));
    m.update(Msg::TimerToggle(0), at(120_000));
    assert!(!m.timer.soonest().expect("one timer").running());
    assert_eq!(m.timer_text(), "8:00");
    m.update(Msg::Tick, at(300_000));
    assert_eq!(m.timer_text(), "8:00", "a paused timer does not move while the shell ticks on");
    m.update(Msg::TimerToggle(0), at(300_000));
    assert!(m.timer.soonest().expect("one timer").running());
    assert_eq!(clock_text(m.timer_left(at(360_000))), "7:00");
}

#[test]
fn a_finished_timer_posts_once_and_puts_the_tile_out() {
    let mut m = model();
    m.update(Msg::TimerPreset(5), at(0));
    let fx = m.update(Msg::Tick, at(299_000));
    assert!(runs(&fx).is_empty(), "a second early is not done");
    let fx = m.update(Msg::Tick, at(300_000));
    assert_eq!(runs(&fx), vec![Action::Notify("Timer done".into(), String::new())]);
    assert!(!m.tile_state(Tile::Timer));
    assert!(!m.timer.armed());
    let fx = m.update(Msg::Tick, at(301_000));
    assert!(runs(&fx).is_empty(), "the notice is posted exactly once");
}

#[test]
fn cancelling_drops_the_timer_and_the_island_returns_to_the_date() {
    let mut m = model();
    m.update(Msg::TimerPreset(25), at(0));
    assert!(m.timer.slot.target());
    m.update(Msg::TimerCancelAll, at(1000));
    assert!(!m.timer.armed());
    assert!(!m.timer.slot.target());
    assert_eq!(m.timer_text(), "0:00");
    let fx = m.update(Msg::Tick, at(2000));
    assert!(runs(&fx).is_empty(), "a cancelled timer never posts");
}

#[test]
fn a_running_timer_survives_walking_to_another_page_and_back() {
    let mut m = opened();
    m.update(Msg::Go(Page::Timer), at(10));
    m.update(Msg::TimerPreset(5), at(20));
    m.update(Msg::Go(Page::Wifi), at(30));
    m.update(Msg::Go(Page::Timer), at(40));
    assert!(m.timer.armed() && m.timer.soonest().expect("one timer").running());
    assert_eq!(clock_text(m.timer_left(at(60_020))), "4:00");
}

#[test]
fn the_preset_row_offers_the_four_lengths_people_reach_for() {
    assert_eq!(PRESETS, [5, 10, 25, 60]);
    assert_eq!(
        clock_text(Duration::from_secs(3600)),
        "1:00:00",
        "the hour preset counts in hours now that a custom duration can reach a day (\"optional name and custom duration, never required\")"
    );
}

#[test]
fn the_socket_starts_and_stops_a_timer_on_its_own_page() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::Timer(Some("5".into()))), at(1));
    assert!(m.nav.showing(Page::Timer), "the command brings its page up with it");
    assert!(m.timer.armed() && m.timer.soonest().expect("one timer").running());
    assert_eq!(clock_text(m.timer_left(at(60_001))), "4:00");
    m.update(Msg::Ipc(Command::Timer(None)), at(70_000));
    assert!(!m.timer.armed());
    assert!(!m.timer.slot.target(), "the island goes back to the date");
}

#[test]
fn a_clipboard_row_swiped_far_enough_leaves_like_a_notification_does() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Clip(uxivil_core::clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into(), "three".into()], ..Default::default() }), at(10));
    m.update(Msg::Go(Page::Clipboard), at(20));
    let one = crate::presence::id_of("one");
    assert_eq!(m.clip_dx(one), 0.0, "a row at rest sits where it belongs");
    m.update(Msg::ClipDragStart(one, 100.0), at(30));
    m.update(Msg::ClipDragMove(140.0), at(31));
    assert_eq!(m.clip_dx(one), 40.0, "it follows the finger");
    let fx = m.update(Msg::ClipDragEnd, at(32));
    assert_eq!(m.board.entries, ["one", "two", "three"], "a short swipe keeps the row");
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::ClipSave(_))), "and writes nothing: {fx:?}");
    m.update(Msg::ClipDragStart(one, 100.0), at(40));
    m.update(Msg::ClipDragMove(100.0 + NOTIF_DRAG_PX + 4.0), at(41));
    let fx = m.update(Msg::ClipDragEnd, at(42));
    assert_eq!(m.board.entries, ["two", "three"], "a long swipe takes it away");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::ClipSave(list) if list.len() == 2)), "{fx:?}");
    assert!(m.animating(), "and it flies out instead of vanishing");
}

#[test]
fn an_entry_arriving_mid_swipe_does_not_change_which_entry_the_swipe_removes() {
    let mut m = opened();
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into(), "three".into()], ..Default::default() }), at(10));
    m.update(Msg::Go(Page::Clipboard), at(20));
    let two = crate::presence::id_of("two");
    m.update(Msg::ClipDragStart(two, 100.0), at(30));
    m.update(Msg::ClipDragMove(100.0 + NOTIF_DRAG_PX + 4.0), at(31));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["fresh".into(), "one".into(), "two".into(), "three".into()], ..Default::default() }), at(32));
    let fx = m.update(Msg::ClipDragEnd, at(33));
    assert_eq!(m.board.entries, vec!["fresh".to_string(), "one".to_string(), "three".to_string()], "the entry gestured at leaves, not whatever now sits at its old index");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::ClipSave(list) if *list == vec!["fresh".to_string(), "one".to_string(), "three".to_string()])), "{fx:?}");
}

#[test]
fn an_entry_arriving_while_its_cross_is_hovered_and_pressed_does_not_change_which_entry_is_removed() {
    let mut m = opened();
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["one".into(), "two".into(), "three".into()], ..Default::default() }), at(10));
    m.update(Msg::Go(Page::Clipboard), at(20));
    let two = crate::presence::id_of("two");
    m.update(Msg::ClipHover(two, true), at(30));
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec!["fresh".into(), "one".into(), "two".into(), "three".into()], ..Default::default() }), at(31));
    let fx = m.update(Msg::ClipRemove(two), at(32));
    assert_eq!(m.board.entries, vec!["fresh".to_string(), "one".to_string(), "three".to_string()], "pressing the cross removes the entry it was drawn on, not whatever now sits at that old index");
    assert_eq!(runs(&fx), vec![Action::ClipSave(vec!["fresh".to_string(), "one".to_string(), "three".to_string()])]);
}

#[test]
fn a_copied_picture_reads_as_its_size_and_copies_back_as_itself() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    let shot = "\u{1}image:00000000000000aa.png".to_string();
    let lost = "\u{1}image:00000000000000bb.png".to_string();
    let picture = clipboard::Picture { entry: shot.clone(), w: 1920, h: 1080, thumb: None };
    m.update(Msg::Clip(clipboard::Clipboard { available: true, entries: vec![shot.clone(), lost, "text".into()], pictures: vec![picture] }), at(11));
    assert_eq!(m.clip_rows(), vec!["Image 1920 \u{d7} 1080", "Image", "text"], "a picture whose file went missing still says what it was");
    assert!(m.clip_picture(&shot).is_some());
    let fx = m.update(Msg::ClipPick(shot.clone()), at(12));
    assert!(runs(&fx).contains(&Action::ClipCopy(shot)));
}

#[test]
fn the_presences_stop_growing_however_much_passes_through_the_clipboard() {
    let mut m = opened();
    m.update(Msg::Go(Page::Clipboard), at(10));
    let mut held = |m: &mut Model, n: u64, t: u64| {
        let entries = (n..n + 30).map(|i| format!("copied {i}")).collect();
        m.update(Msg::Clip(clipboard::Clipboard { available: true, entries, ..Default::default() }), at(t));
        settle(m, t + 400);
        m.presences.count(|_| true)
    };
    let first = held(&mut m, 0, 20);
    let later = (1..4).fold(first, |_, n| held(&mut m, n * 30, 20 + n * 500));
    assert_eq!(later, first, "what left the clipboard left the presences too");
}
