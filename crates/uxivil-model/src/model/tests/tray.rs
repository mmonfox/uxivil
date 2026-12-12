use super::super::*;
use super::support::*;
use crate::pill_items::PillItem;
use uxivil_core::tray::{Item, MenuEntry, Status, Tray};

fn item(id: &str, status: Status, menu: bool) -> Item {
    Item { id: id.into(), title: id.to_uppercase(), status, icon: None, tooltip: String::new(), menu }
}

fn feed(items: Vec<Item>) -> Tray {
    Tray { available: true, items }
}

fn ready(items: Vec<Item>) -> Model {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Tray(feed(items)), at(0));
    settle(&mut m, 400);
    m
}

#[test]
fn the_tray_tab_shows_every_item_that_is_not_passive_and_hides_itself_when_none_is_left() {
    let mut m = ready(vec![item("a", Status::Active, true), item("b", Status::Passive, false), item("c", Status::Attention, false)]);
    let shown: Vec<&str> = m.tray_items().iter().map(|i| i.id.as_str()).collect();
    assert_eq!(shown, vec!["a", "c"], "a passive item is not drawn");
    assert!(m.pill_available(PillItem::Tray), "the tab is in the bar while it has something to draw");
    assert!(m.shown_pill_items().contains(&PillItem::Tray));
    m.update(Msg::Tray(feed(vec![item("b", Status::Passive, false)])), at(500));
    settle(&mut m, 1000);
    assert!(!m.pill_available(PillItem::Tray), "with nothing to draw the bar drops the tab");
    assert!(!m.shown_pill_items().contains(&PillItem::Tray));
    assert!(m.pill_supported(PillItem::Tray), "but the editor still arranges it");
}

#[test]
fn a_click_activates_the_item_and_a_menu_opens_its_page_which_closes_after_a_choice() {
    let mut m = ready(vec![item("a", Status::Active, true), item("plain", Status::Active, false)]);
    let fx = m.update(Msg::TrayActivate("a".into()), at(10));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::TrayActivate(id)) if id == "a")));
    assert!(m.update(Msg::TrayActivate("ghost".into()), at(11)).iter().all(|e| !matches!(e, Effect::Run(Action::TrayActivate(_)))), "an item that is not there cannot be activated");

    assert!(m.update(Msg::TrayMenu("plain".into()), at(20)).iter().all(|e| !matches!(e, Effect::Run(Action::TrayMenu(_)))), "an item without a menu opens nothing");
    assert!(!m.nav.showing(Page::Tray));
    let fx = m.update(Msg::TrayMenu("a".into()), at(21));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::TrayMenu(id)) if id == "a")), "the menu is asked for");
    assert!(m.nav.showing(Page::Tray), "and its page opens while it loads");
    assert_eq!(m.tray_menu_title(), "A");
    let entries = vec![
        MenuEntry { id: 1, label: "Show".into(), enabled: true, ..Default::default() },
        MenuEntry { id: 2, label: "Quit".into(), enabled: false, ..Default::default() },
        MenuEntry { id: 3, separator: true, ..Default::default() },
    ];
    m.update(Msg::TrayMenuLoaded("other".into(), entries.clone()), at(22));
    assert!(m.tray_menu_entries().is_empty(), "a menu for another item is not this page");
    m.update(Msg::TrayMenuLoaded("a".into(), entries), at(23));
    assert_eq!(m.tray_menu_entries().len(), 3);
    assert!(m.update(Msg::TrayMenuClick("a".into(), 2), at(30)).iter().all(|e| !matches!(e, Effect::Run(Action::TrayMenuClick(..)))), "a disabled entry does nothing");
    assert!(m.update(Msg::TrayMenuClick("a".into(), 3), at(31)).iter().all(|e| !matches!(e, Effect::Run(Action::TrayMenuClick(..)))), "nor does a separator");
    assert!(m.nav.showing(Page::Tray));
    let fx = m.update(Msg::TrayMenuClick("a".into(), 1), at(32));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::TrayMenuClick(id, 1)) if id == "a")));
    settle(&mut m, 600);
    assert!(!m.nav.showing(Page::Tray), "the page closes once the choice is made");
    assert!(m.tray.menu.is_none());
}

#[test]
fn a_menu_page_closes_when_its_item_leaves_the_bus() {
    let mut m = ready(vec![item("a", Status::Active, true)]);
    m.update(Msg::TrayMenu("a".into()), at(10));
    assert!(m.nav.showing(Page::Tray));
    m.update(Msg::Tray(feed(Vec::new())), at(20));
    settle(&mut m, 600);
    assert!(!m.nav.showing(Page::Tray), "a menu for an item that is gone cannot stay open");
    assert!(m.tray.menu.is_none());
}

#[test]
fn the_tray_tab_is_the_users_to_arrange_like_every_other_tab() {
    let mut m = ready(vec![item("a", Status::Active, false)]);
    assert!(m.drag.pills.set_on(PillItem::Tray, false), "it can be put away");
    settle(&mut m, 1000);
    assert!(!m.shown_pill_items().contains(&PillItem::Tray));
    assert!(m.drag.pills.set_on(PillItem::Tray, true), "and brought back");
    assert!(m.drag.pills.move_to(PillItem::Tray, 0), "and moved");
    settle(&mut m, 1000);
    assert_eq!(m.shown_pill_items().first(), Some(&PillItem::Tray));
}

#[test]
fn a_menu_opened_again_shows_its_last_answer_at_once_and_never_claims_to_be_empty_while_it_is_asked() {
    let mut m = ready(vec![item("a", Status::Active, true)]);
    m.update(Msg::TrayMenu("a".into()), at(10));
    assert!(m.tray_menu_entries().is_empty() && !m.tray_menu_known_empty(), "a menu not answered yet is not an empty one");
    let entries = vec![MenuEntry { id: 1, label: "Show".into(), enabled: true, ..Default::default() }];
    m.update(Msg::TrayMenuLoaded("a".into(), entries.clone()), at(11));
    m.update(Msg::TrayMenuClick("a".into(), 1), at(20));
    settle(&mut m, 600);
    m.update(Msg::TrayMenu("a".into()), at(1000));
    assert_eq!(m.tray_menu_entries(), entries.as_slice(), "opened again, it shows what it said last while it is asked again (user, 2026-10-03: \"when u right click again on the tray, it shows Nothing to choose for a frame or two\")");
    assert!(!m.tray_menu_known_empty());
    m.update(Msg::TrayMenuLoaded("a".into(), Vec::new()), at(1001));
    assert!(m.tray_menu_known_empty(), "an answer with nothing in it is the empty state");
}

#[test]
fn the_tray_menu_is_a_surface_of_the_bar_so_a_choice_or_its_item_leaving_closes_the_panel_instead_of_landing_on_the_dashboard() {
    let entries = vec![MenuEntry { id: 1, label: "Show".into(), enabled: true, ..Default::default() }];
    let mut m = ready(vec![item("a", Status::Active, true)]);
    m.update(Msg::TrayMenu("a".into()), at(10));
    m.update(Msg::TrayMenuLoaded("a".into(), entries.clone()), at(11));
    m.update(Msg::TrayMenuClick("a".into(), 1), at(20));
    settle(&mut m, 600);
    assert!(!m.nav.is_open(), "a choice closes the menu and the panel with it");

    m.update(Msg::TrayMenu("a".into()), at(1000));
    m.update(Msg::Back, at(1010));
    settle(&mut m, 1600);
    assert!(!m.nav.is_open(), "there is nothing behind the tray menu to back out to (user, 2026-10-03: \"there's nowhere to go back … it goes to a dashboard\")");

    m.update(Msg::TrayMenu("a".into()), at(2000));
    m.update(Msg::Tray(feed(Vec::new())), at(2010));
    settle(&mut m, 2600);
    assert!(!m.nav.is_open(), "a menu whose item left closes the same way");
}
