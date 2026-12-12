use super::support::*;
use super::super::*;

fn armed(fx: &[Effect]) -> Option<u32> {
    fx.iter().find_map(|e| match e {
        Effect::Timer { msg: Msg::HideNow(g), .. } => Some(*g),
        _ => None,
    })
}

#[test]
fn the_island_waits_rather_than_vanishing_while_a_question_is_on_screen() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Power(PowerAction::Restart), at(10));
    assert!(m.prompt.power().is_some());
    let g = armed(&m.update(Msg::Leave, at(20))).expect("leaving still arms a hide");
    let fx = m.update(Msg::HideNow(g), at(30));
    assert_eq!(armed(&fx), Some(g), "it asks itself again instead of hiding the question away");
    m.update(Msg::ConfirmNo, at(40));
    let fx = m.update(Msg::HideNow(g), at(50));
    assert_eq!(armed(&fx), None, "once the question is gone it hides");
}

#[test]
fn escape_undoes_one_thing_at_a_time_and_the_innermost_first() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Go(Page::Files), at(10));
    settle(&mut m, 1000);
    m.update(Msg::FilesEnter(std::path::PathBuf::from("/home/user/a")), at(1000));
    m.update(Msg::Files(uxivil_core::files::Files {
        gen: m.files.view.target(),
        dir: Some(std::path::PathBuf::from("/home/user/a")),
        entries: vec![uxivil_core::files::Entry {
            name: "note.txt".into(),
            path: std::path::PathBuf::from("/home/user/a/note.txt"),
            ..Default::default()
        }],
        ..Default::default()
    }), at(1000));
    m.update(Msg::FilesQuery("no".into()), at(1000));
    m.update(Msg::FilesPress(std::path::PathBuf::from("/home/user/a/note.txt")), at(1000));
    assert!(m.files.selected.is_some());

    m.update(Msg::Escape, at(1010));
    assert!(m.files.selected.is_none(), "the choices on a file go first");
    assert_eq!(m.files.query, "no", "and nothing else goes with them");

    m.update(Msg::Escape, at(1020));
    assert_eq!(m.files.query, "", "the search goes next");
    assert_eq!(m.files.here(), Some(&std::path::PathBuf::from("/home/user/a")), "still in the same directory");

    m.update(Msg::Escape, at(1030));
    assert!(m.files.at_root(), "then one directory back");
    assert!(m.nav.showing(Page::Files), "and only then does the page itself go");

    m.update(Msg::Escape, at(1040));
    assert!(!m.nav.showing(Page::Files));
}

#[test]
fn losing_the_keyboard_closes_the_panel_unless_something_is_being_carried() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Go(Page::Wifi), at(10));
    assert!(m.nav.is_open());
    m.update(Msg::Unfocused, at(20));
    assert!(!m.nav.is_open(), "clicking away puts the panel away");

    m.update(Msg::Go(Page::Wifi), at(30));
    m.drag.live = true;
    m.update(Msg::Unfocused, at(40));
    assert!(m.nav.is_open(), "a drag in progress is not a click away");
}
