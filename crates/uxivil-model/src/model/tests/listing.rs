use super::super::*;
use super::support::*;

fn ap(ssid: &str) -> network::Ap {
    network::Ap { ssid: ssid.to_string(), ..Default::default() }
}

fn on_wifi(aps: &[&str]) -> Model {
    let mut m = model();
    m.update(Msg::Net(network::Network { wifi_enabled: true, aps: aps.iter().map(|s| ap(s)).collect(), ..Default::default() }), at(0));
    m.update(Msg::Ipc(crate::ipc::Command::OpenPage(Page::Wifi)), at(10));
    m
}

#[test]
fn an_arrow_on_a_list_page_picks_the_first_row_and_then_walks_it() {
    let mut m = on_wifi(&["home", "cafe", "office"]);
    assert_eq!(m.list_at(Page::Wifi), None, "the page opens with nothing picked out");

    m.update(Msg::Move(Step::Down), at(20));
    assert_eq!(m.list_at(Page::Wifi), Some(0), "the first arrow lands on the first row");
    m.update(Msg::Move(Step::Down), at(30));
    assert_eq!(m.list_at(Page::Wifi), Some(1));
    m.update(Msg::Move(Step::Up), at(40));
    assert_eq!(m.list_at(Page::Wifi), Some(0));
    m.update(Msg::Move(Step::Up), at(50));
    assert_eq!(m.list_at(Page::Wifi), Some(2), "and it wraps round the end the way every other cursor does");
}

#[test]
fn a_list_page_walks_one_row_at_a_time_whichever_arrow_is_pressed() {
    let mut m = on_wifi(&["home", "cafe", "office"]);
    m.update(Msg::Move(Step::Next), at(20));
    m.update(Msg::Move(Step::Next), at(30));
    assert_eq!(m.list_at(Page::Wifi), Some(1), "a list is one column wide, so sideways is the same as down");
}

#[test]
fn enter_on_a_list_page_sends_what_pressing_that_row_sends() {
    let mut m = on_wifi(&["home", "cafe"]);
    m.update(Msg::Move(Step::Down), at(20));
    m.update(Msg::Move(Step::Down), at(30));
    assert_eq!(m.list_at(Page::Wifi), Some(1));

    let by_key = m.update(Msg::Submit, at(40));
    assert_eq!(runs(&by_key), vec![Action::Connect(ap("cafe"), None)], "Enter joins the network the cursor is on");

    let mut pointer = on_wifi(&["home", "cafe"]);
    let by_press = pointer.update(Msg::PickAp(1), at(40));
    assert_eq!(runs(&by_press), runs(&by_key), "which is the message the pointer sends for that row");
}

#[test]
fn a_row_already_joined_has_nothing_for_enter_to_do() {
    let mut m = model();
    let joined = network::Ap { ssid: "home".to_string(), active: true, ..Default::default() };
    m.update(Msg::Net(network::Network { wifi_enabled: true, aps: vec![joined], ..Default::default() }), at(0));
    m.update(Msg::Ipc(crate::ipc::Command::OpenPage(Page::Wifi)), at(10));
    m.update(Msg::Move(Step::Down), at(20));
    assert_eq!(m.list_at(Page::Wifi), Some(0), "the cursor still reaches it");
    assert_eq!(m.list_press_msg(Page::Wifi, 0), None, "but there is nothing to join");
    assert!(runs(&m.update(Msg::Submit, at(30))).is_empty());
}

#[test]
fn the_pointer_and_the_arrows_share_one_cursor_on_a_list_page() {
    let mut m = on_wifi(&["home", "cafe", "office"]);
    m.update(Msg::ApHover(2, true), at(20));
    assert_eq!(m.list_at(Page::Wifi), Some(2), "the pointer moves the same cursor");
    m.update(Msg::Move(Step::Down), at(30));
    assert_eq!(m.list_at(Page::Wifi), Some(0), "so an arrow carries on from where the pointer left it");
}

#[test]
fn an_arrow_on_a_list_page_leaves_the_launcher_alone() {
    let mut m = on_wifi(&["home", "cafe"]);
    let before = m.launcher.sel;
    m.update(Msg::Move(Step::Down), at(20));
    m.update(Msg::Move(Step::Down), at(30));
    assert_eq!(m.launcher.sel, before, "walking the Wi-Fi list does not move the app the launcher would open");
}

#[test]
fn the_clipboard_cursor_is_the_row_the_remove_button_belongs_to() {
    let mut m = model();
    m.update(Msg::Clip(uxivil_core::clipboard::Clipboard { available: true, entries: vec!["one".to_string(), "two".to_string()], ..Default::default() }), at(0));
    m.update(Msg::Ipc(crate::ipc::Command::OpenPage(Page::Clipboard)), at(10));
    m.update(Msg::Move(Step::Down), at(20));
    m.update(Msg::Move(Step::Down), at(30));
    assert_eq!(m.board.hover, Some(crate::presence::id_of("two")), "the arrows move the hover the pointer sets, so the row shows its cross");
    assert_eq!(m.list_press_msg(Page::Clipboard, 1), Some(Msg::ClipPick("two".to_string())));
}
