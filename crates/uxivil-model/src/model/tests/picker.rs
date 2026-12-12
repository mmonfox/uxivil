use super::super::*;
use super::support::*;

#[test]
fn a_plain_pick_types_the_emoji_and_closes_the_picker() {
    let mut m = typing_model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(1));
    let fx = m.update(Msg::EmojiPick("🔥".into()), at(2));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::EmojiType(g) if g == "🔥")));
    assert!(runs(&fx).iter().all(|a| !matches!(a, Action::Copy(_))));
    assert_eq!(m.keyboard(), KeyMode::None, "focus goes back to the app being typed into");
    assert!(!m.nav.is_open());
    m.update(Msg::EmojiTyped, at(3));
}

#[test]
fn shift_keeps_the_picker_open_and_ctrl_copies_instead() {
    let mut m = typing_model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(1));
    m.update(Msg::Mods(Mods { shift: true, ctrl: false }), at(2));
    let fx = m.update(Msg::EmojiPick("🔥".into()), at(3));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::EmojiType(g) if g == "🔥")));
    assert!(m.nav.showing(Page::Emoji));
    m.update(Msg::EmojiTyped, at(4));
    m.update(Msg::Mods(Mods { shift: false, ctrl: true }), at(5));
    let fx = m.update(Msg::EmojiPick("☕".into()), at(6));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::Copy(g) if g == "☕")));
    assert!(runs(&fx).iter().all(|a| !matches!(a, Action::EmojiType(_))));
    assert!(!m.nav.is_open());
}

#[test]
fn recents_only_move_when_the_picker_is_opened_again() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::EmojiRecents(vec!["☕".into()]), at(1));
    let fx = m.update(Msg::EmojiPick("🔥".into()), at(2));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::EmojiPick(g) if g == "🔥")));
    let order: Vec<&str> = m.emoji_recents().iter().map(|e| e.glyph).collect();
    assert_eq!(order, ["☕"], "the grid never shifts under the cursor");
    let fx = m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(3));
    assert!(runs(&fx).contains(&Action::LoadEmojiRecents));
    m.update(Msg::EmojiRecents(vec!["🔥".into(), "☕".into()]), at(4));
    let order: Vec<&str> = m.emoji_recents().iter().map(|e| e.glyph).collect();
    assert_eq!(order, ["🔥", "☕"]);
}

#[test]
fn an_unknown_glyph_is_ignored() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::EmojiPick("not an emoji".into()), at(1));
    assert!(runs(&fx).iter().all(|a| !matches!(a, Action::EmojiPick(_))));
    assert!(m.emoji_recents().is_empty());
}

#[test]
fn typing_on_the_emoji_page_searches_and_enter_picks_the_top_hit() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(1));
    assert!(m.nav.showing(Page::Emoji));
    m.update(Msg::Typed("f".into()), at(2));
    assert!(m.emoji_searching());
    m.update(Msg::EmojiQuery("fire".into()), at(3));
    assert_eq!(m.emoji_hits().first().map(|e| e.glyph), Some("🔥"));
    let fx = m.update(Msg::Submit, at(4));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::EmojiPick(g) if g == "🔥")));
}

#[test]
fn arrows_walk_the_hits_and_typing_elsewhere_still_reaches_the_launcher() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(1));
    m.update(Msg::EmojiQuery("heart".into()), at(2));
    let first = m.emoji_hits()[0].glyph;
    m.update(Msg::Move(Step::Next), at(3));
    let second = m.emoji_hits()[m.emoji.sel].glyph;
    assert_ne!(first, second);
    m.update(Msg::Ipc(Command::OpenPage(Page::Apps)), at(4));
    m.update(Msg::Typed("k".into()), at(5));
    assert_eq!(m.launcher.query, "k");
    assert_eq!(m.emoji.query, "heart");
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(6));
    assert!(!m.emoji_searching(), "entering the page starts clean");
}

#[test]
fn a_pick_shows_the_emoji_in_the_pill_instead_of_a_toast() {
    let mut m = typing_model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(1));
    m.update(Msg::EmojiPick("🔥".into()), at(2));
    assert_eq!(m.clip.last, Some(Copied::Emoji { item: emoji::find("🔥").unwrap(), typed: true }));
    assert_eq!(m.island.peek(), Some(Peek::Copy));
    assert!(m.prompt.toast_text.is_empty(), "the pill says it, not a toast");
}

#[test]
fn a_copied_colour_peeks_with_its_swatch() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::CopyColor("#123456".into(), "rgb(18, 52, 86)".into()), at(1));
    assert!(runs(&fx).contains(&Action::Copy("rgb(18, 52, 86)".into())));
    assert_eq!(m.clip.last, Some(Copied::Color { swatch: "#123456".into(), value: "rgb(18, 52, 86)".into() }));
    assert_eq!(m.island.peek(), Some(Peek::Copy));
    assert!(m.prompt.toast_text.is_empty());
}

#[test]
fn enter_only_launches_where_the_launcher_is() {
    let apps = vec![apps::App { id: "a".into(), name: "a".into(), ..Default::default() }];
    for page in [Page::Timer, Page::Files, Page::Clipboard, Page::Wall, Page::Tray, Page::Wifi, Page::Tiles, Page::Settings] {
        let mut m = model();
        m.update(Msg::Start, at(0));
        m.update(Msg::AppsLoaded(apps.clone()), at(1));
        m.update(Msg::Ipc(Command::OpenPage(page)), at(2));
        let fx = m.update(Msg::Submit, at(3));
        assert!(!runs(&fx).iter().any(|a| matches!(a, Action::Launch(_))), "enter on {page:?} launched an app: {:?}", runs(&fx));
        assert!(m.nav.is_open(), "and it did not take the panel away either");
    }

    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::AppsLoaded(apps), at(1));
    m.update(Msg::Ipc(Command::OpenPage(Page::Apps)), at(2));
    let fx = m.update(Msg::Submit, at(3));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::Launch(_))), "the launcher still launches what it has selected");
}

#[test]
fn down_on_the_emoji_grid_lands_straight_below_and_not_where_the_launcher_would_go() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ipc(Command::OpenPage(Page::Emoji)), at(1));
    m.update(Msg::EmojiQuery("face".into()), at(2));
    assert!(m.emoji_hits().len() > 2 * EMOJI_COLS, "the query must fill more than two rows for this to mean anything");
    m.update(Msg::Move(Step::Down), at(3));
    assert_eq!(m.emoji.sel, EMOJI_COLS, "one row down is the grid's own width, not the launcher's");
    m.update(Msg::Move(Step::Up), at(4));
    assert_eq!(m.emoji.sel, 0);
    assert_ne!(EMOJI_COLS, APPS_COLS, "and the two grids really are different widths");
}
