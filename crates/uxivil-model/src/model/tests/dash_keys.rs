use super::support::*;
use super::super::*;
use uxivil_core::audio;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn dashboard() -> Model {
    let features = Features {
        night: true,
        emoji: true,
        tiles: names(&["night", "settings", "files", "power", "emoji"]),
        boards: vec![(0, names(&["volume", "mic", "tiles"]))],
        ..scaled(0.0)
    };
    let mut m = Model::new(features, at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::Audio(audio::Audio { volume: 40, mic: Some(audio::Level { volume: 50, muted: false }), ..Default::default() }), at(0));
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 300);
    m
}

fn key(m: &mut Model, s: Step) -> Vec<Effect> {
    m.update(Msg::Move(s), at(400))
}

#[test]
fn the_first_arrow_lands_on_the_first_thing_on_the_dashboard_and_up_on_the_last() {
    let mut m = dashboard();
    assert_eq!(m.dash_focus(), None, "nothing is focused until a key asks");
    key(&mut m, Step::Down);
    assert_eq!(m.dash_focus(), Some(Item::Block(Block::Volume)));
    let mut m = dashboard();
    key(&mut m, Step::Up);
    assert_eq!(m.dash_focus(), Some(Item::Tile(Tile::Emoji)));
}

#[test]
fn up_and_down_walk_rows_and_keep_to_the_column_they_were_in() {
    let features = Features {
        night: true,
        emoji: true,
        wallpapers: true,
        tiles: names(&["night", "settings", "files", "power", "emoji", "wallpaper"]),
        boards: vec![(0, names(&["volume", "mic", "tiles"]))],
        ..tuned(|c| {
            c.anim_scale = 0.0;
            c.tile_columns = 3;
        })
    };
    let mut m = Model::new(features, at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::Audio(audio::Audio { volume: 40, mic: Some(audio::Level { volume: 50, muted: false }), ..Default::default() }), at(0));
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 300);
    assert_eq!(m.tile_columns(), 3, "two rows of three");
    key(&mut m, Step::Down);
    key(&mut m, Step::Down);
    assert_eq!(m.dash_focus(), Some(Item::Block(Block::Mic)));
    key(&mut m, Step::Down);
    assert_eq!(m.dash_focus(), Some(Item::Tile(Tile::Settings)), "a full-width row lands on the middle of the grid");
    key(&mut m, Step::Down);
    assert_eq!(m.dash_focus(), Some(Item::Tile(Tile::Emoji)), "down keeps the column");
    key(&mut m, Step::Down);
    assert_eq!(m.dash_focus(), Some(Item::Tile(Tile::Emoji)), "the last row holds, it does not wrap");
    key(&mut m, Step::Prev);
    key(&mut m, Step::Up);
    assert_eq!(m.dash_focus(), Some(Item::Tile(Tile::Night)), "left then up keeps the new column");
    key(&mut m, Step::Up);
    assert_eq!(m.dash_focus(), Some(Item::Block(Block::Mic)));
}

#[test]
fn tab_walks_everything_in_reading_order_and_wraps_both_ways() {
    let mut m = dashboard();
    let order: Vec<Item> = m.dash_stops().iter().map(|s| s.item).collect();
    key(&mut m, Step::Tab);
    let mut seen = vec![m.dash_focus().unwrap()];
    for _ in 1..order.len() {
        key(&mut m, Step::Tab);
        seen.push(m.dash_focus().unwrap());
    }
    assert_eq!(seen, order);
    key(&mut m, Step::Tab);
    assert_eq!(m.dash_focus(), Some(order[0]), "past the end it comes back to the start");
    m.update(Msg::Mods(Mods { shift: true, ctrl: false }), at(400));
    key(&mut m, Step::Tab);
    assert_eq!(m.dash_focus(), order.last().copied(), "shift-tab goes back");
}

#[test]
fn left_and_right_on_a_slider_move_its_level_and_write_it() {
    let mut m = dashboard();
    key(&mut m, Step::Down);
    let fx = key(&mut m, Step::Next);
    assert_eq!(m.audio.volume, 45);
    assert!(runs(&fx).contains(&Action::SetVolume(45)), "{fx:?}");
    assert_eq!(m.dash_focus(), Some(Item::Block(Block::Volume)), "the slider keeps the focus");
    key(&mut m, Step::Prev);
    key(&mut m, Step::Prev);
    assert_eq!(m.audio.volume, 35);
}

#[test]
fn enter_does_what_a_click_on_the_focused_thing_does() {
    let mut m = dashboard();
    while m.dash_focus() != Some(Item::Tile(Tile::Night)) {
        key(&mut m, Step::Tab);
    }
    let click = m.tile_press(Tile::Night).expect("night light can be pressed");
    let mut clicked = dashboard();
    let want = runs(&clicked.update(click, at(400)));
    let got = runs(&m.update(Msg::Submit, at(400)));
    assert!(!want.is_empty());
    assert_eq!(got, want);
    let mut m = dashboard();
    key(&mut m, Step::Down);
    assert_eq!(runs(&m.update(Msg::Submit, at(400))), vec![Action::ToggleMute], "enter on the volume row mutes");
}

#[test]
fn the_pointer_or_closing_the_panel_takes_the_focus_away() {
    let mut m = dashboard();
    key(&mut m, Step::Down);
    m.update(Msg::Pointer(300.0), at(400));
    assert_eq!(m.dash_focus(), None, "one look for the thing under the pointer, never two");
    key(&mut m, Step::Down);
    m.update(Msg::TogglePanel, at(500));
    m.update(Msg::TogglePanel, at(900));
    assert_eq!(m.dash_focus(), None, "a reopened panel starts with nothing focused");
}

#[test]
fn a_tile_with_nothing_to_do_is_not_a_stop() {
    let features = Features { tiles: names(&["keyboard", "settings"]), boards: vec![(0, names(&["tiles"]))], ..scaled(0.0) };
    let mut m = Model::new(features, at(0));
    m.update(Msg::Start, at(0));
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 300);
    let stops: Vec<Item> = m.dash_stops().iter().map(|s| s.item).collect();
    assert!(!stops.contains(&Item::Tile(Tile::Kb)), "no layouts known, so the keyboard tile draws nothing: {stops:?}");
}
