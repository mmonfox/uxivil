use super::support::*;
use super::super::*;

use crate::ipc::Command;

fn started() -> Model {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m
}

#[test]
fn a_command_that_names_a_query_opens_the_page_with_the_query_already_run() {
    let mut m = started();
    m.update(Msg::Ipc(Command::Emoji("fire".into())), at(10));
    assert!(m.nav.showing(Page::Emoji));
    assert_eq!(m.emoji.query, "fire");
    assert_eq!(m.emoji_hits().first().map(|e| e.glyph), Some("🔥"), "the hits are there before the field is");
    assert_eq!(m.run.focus_want, Some(Field::Emoji), "and the field takes the keys as soon as it is drawn");

    let mut m = started();
    m.update(Msg::Ipc(Command::AppsQuery("term".into())), at(10));
    assert!(m.nav.showing(Page::Apps));
    assert_eq!(m.launcher.query, "term");
    assert_eq!(m.run.focus_want, Some(Field::Search));
}

#[test]
fn the_volume_keys_step_by_one_notch_and_never_walk_off_either_end() {
    let mut m = started();
    m.audio.volume = 50;
    m.update(Msg::Ipc(Command::VolumeUp), at(10));
    assert_eq!(m.audio.volume, 50 + VOL_STEP as u8);
    m.update(Msg::Ipc(Command::VolumeDown), at(20));
    assert_eq!(m.audio.volume, 50);
    assert_eq!(m.island.peek(), Some(Peek::Volume), "and the island says what changed");

    m.audio.volume = 2;
    m.update(Msg::Ipc(Command::VolumeDown), at(30));
    assert_eq!(m.audio.volume, 0, "down at the bottom stays at the bottom");
    m.audio.volume = 98;
    m.update(Msg::Ipc(Command::VolumeUp), at(40));
    assert_eq!(m.audio.volume, 100, "and up at the top stays at the top");
}

#[test]
fn a_page_command_opens_that_page_and_the_same_command_again_puts_it_away() {
    let mut m = started();
    m.update(Msg::Ipc(Command::TogglePage(Page::Wifi)), at(10));
    assert!(m.nav.showing(Page::Wifi));
    m.update(Msg::Ipc(Command::TogglePage(Page::Wifi)), at(20));
    assert!(!m.nav.showing(Page::Wifi));
}

#[test]
fn a_command_that_opens_the_panel_arms_the_idle_close_and_one_that_was_already_open_does_not() {
    let mut m = started();
    let idle = |fx: &[Effect]| fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::IpcIdle(_), .. }));
    assert!(idle(&m.update(Msg::Ipc(Command::OpenPanel), at(10))), "arriving from the socket starts the clock");
    assert!(!idle(&m.update(Msg::Ipc(Command::OpenPage(Page::Wifi)), at(20))), "a second command does not restart it");
    m.update(Msg::Ipc(Command::Close), at(30));
    assert!(idle(&m.update(Msg::Ipc(Command::OpenPanel), at(40))), "and opening again does");
}

#[test]
fn a_toast_from_the_socket_says_the_words_it_was_given_and_takes_them_back_on_its_own() {
    let mut m = started();
    let fx = m.update(Msg::Ipc(Command::Toast("build finished".into())), at(10));
    assert_eq!(m.prompt.toast_text, "build finished");
    let hide = fx.iter().find_map(|e| match e {
        Effect::Timer { msg: Msg::ToastHide(g), .. } => Some(*g),
        _ => None,
    });
    assert_eq!(hide, Some(m.gens.toast), "the words arrive with their own way out");
    m.update(Msg::ToastHide(m.gens.toast), at(2000));
    assert!(!m.prompt.toast.target(), "and take it");
}

fn lit(percent: u8) -> Msg {
    Msg::Backlight(uxivil_core::session::Backlight { available: true, percent })
}

#[test]
fn the_brightness_keys_step_the_backlight_and_show_where_it_landed() {
    let mut m = model();
    m.update(lit(50), at(0));
    let fx = m.update(Msg::Ipc(Command::BrightnessUp), at(10));
    assert_eq!(m.backlight.percent, 55);
    assert!(runs(&fx).contains(&Action::SetBacklight(55)), "{fx:?}");
    assert_eq!(m.island.peek(), Some(Peek::Brightness));
    for t in 0..30 {
        m.update(Msg::Ipc(Command::BrightnessDown), at(20 + t));
    }
    assert_eq!(m.backlight.percent, 0, "never walks off the bottom");
}

#[test]
fn a_machine_without_a_backlight_ignores_the_brightness_keys() {
    let mut m = model();
    let fx = m.update(Msg::Ipc(Command::BrightnessUp), at(10));
    assert!(runs(&fx).is_empty());
    assert_eq!(m.island.peek(), None, "nothing to show for a screen the shell cannot dim");
}

#[test]
fn a_backlight_changed_elsewhere_shows_the_peek_but_the_first_reading_does_not() {
    let mut m = model();
    m.update(lit(40), at(0));
    assert_eq!(m.island.peek(), None, "learning the level at start is not a change");
    m.update(lit(40), at(10));
    assert_eq!(m.island.peek(), None);
    m.update(lit(70), at(20));
    assert_eq!(m.island.peek(), Some(Peek::Brightness), "a key the firmware handled still shows where it landed");
}

#[test]
fn the_record_tile_starts_after_the_panel_is_out_of_the_way_and_its_second_press_saves() {
    let mut m = Model::new(Features { record: true, ..Features::default() }, at(0));
    m.update(Msg::TogglePanel, at(0));
    let mut fx = m.update(m.tile_press(Tile::Record).expect("a machine that can record offers the tile"), at(10));
    for t in (20..900).step_by(16) {
        fx.extend(m.update(Msg::Tick, at(t)));
    }
    let later = fx.iter().find_map(|e| match e {
        Effect::Timer { msg: msg @ Msg::RunHidden(Action::RecordStart), .. } => Some(msg.clone()),
        _ => None,
    });
    let later = later.expect("the recorder waits for the panel to leave");
    assert!(!m.nav.is_open(), "the region is chosen with the panel gone");
    assert!(runs(&m.update(later, at(900))).contains(&Action::RecordStart));
    assert!(!m.tile_state(Tile::Record), "lit only once the recorder runs");
    m.update(Msg::RecordStarted(Ok("/v/Recording.mp4".into())), at(900));
    assert!(m.tile_state(Tile::Record));
    assert_eq!(m.tile_press(Tile::Record), Some(Msg::Record(false)));
    assert_eq!(runs(&m.update(Msg::Ipc(Command::Record), at(910))), vec![Action::RecordStop], "`uxivil record` toggles the same way");
    let fx = m.update(Msg::RecordStopped(Some("/v/Recording.mp4".into())), at(920));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::Notify(_, body) if body == "/v/Recording.mp4")), "the file is named where it can be found later");
    assert!(!m.tile_state(Tile::Record));
}

#[test]
fn a_cancelled_region_says_nothing_and_a_failure_says_why() {
    let mut m = Model::new(Features { record: true, ..Features::default() }, at(0));
    let fx = m.update(Msg::RecordStarted(Err(String::new())), at(0));
    assert!(runs(&fx).is_empty() && !m.rec.on && m.prompt.toast_text.is_empty(), "letting go of the region picker is not an error");
    m.update(Msg::RecordStarted(Err("wf-recorder: no such file".into())), at(10));
    assert_eq!(m.prompt.toast_text, "wf-recorder: no such file");
    let mut m = model();
    assert!(!m.tile_available(Tile::Record), "no recorder, no tile");
    assert!(runs(&m.update(Msg::Ipc(Command::Record), at(0))).is_empty());
}
