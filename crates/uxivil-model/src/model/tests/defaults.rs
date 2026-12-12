use super::super::*;
use super::support::*;

use std::collections::HashMap;
use uxivil_core::apps::App;

fn app(id: &str, name: &str, mimes: &[&str]) -> App {
    App { id: id.into(), name: name.into(), mimes: mimes.iter().map(|m| m.to_string()).collect(), ..Default::default() }
}

fn open() -> (Model, Vec<Action>) {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(
        Msg::AppsLoaded(vec![
            app("firefox.desktop", "Firefox", &["x-scheme-handler/http", "text/html"]),
            app("chromium.desktop", "Chromium", &["x-scheme-handler/http"]),
        ]),
        at(0),
    );
    let fx = m.update(Msg::Go(Page::Defaults), at(10));
    settle(&mut m, 400);
    (m, runs(&fx))
}

fn row(m: &Model, role: Role) -> DefaultRow {
    m.default_rows().into_iter().find(|r| r.role == role).expect("every role has a row")
}

#[test]
fn opening_default_apps_asks_for_the_current_handlers_and_a_role_reads_what_is_installed() {
    let (m, actions) = open();
    assert!(actions.contains(&Action::LoadDefaults), "the page reads the file it edits: {actions:?}");
    assert_eq!(m.default_rows().len(), Role::ALL.len(), "every role is offered");
    assert_eq!(row(&m, Role::Browser).choices, 2);
    assert_eq!(row(&m, Role::Browser).app, None, "nothing is claimed before the file is read");
    assert_eq!(row(&m, Role::Video).choices, 0, "a role with nothing installed offers nothing to pick");
}

#[test]
fn picking_a_handler_writes_it_for_every_mime_of_the_role_and_the_row_says_so() {
    let (mut m, _) = open();
    m.update(Msg::DefaultsLoaded(HashMap::new()), at(20));
    m.update(Msg::DefaultsOpen(Role::Browser), at(30));
    assert_eq!(m.defaults.role, Some(Role::Browser));
    assert_eq!(m.default_choices(Role::Browser).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Chromium", "Firefox"]);

    let fx = m.update(Msg::DefaultsPick(Role::Browser, "firefox.desktop".into()), at(40));
    assert_eq!(runs(&fx), vec![Action::SaveDefault(Role::Browser, "firefox.desktop".into())]);
    assert_eq!(m.defaults.role, None, "picking closes the choices");
    assert_eq!(row(&m, Role::Browser).app.as_deref(), Some("Firefox"), "the row shows the app, not its id");
    for mime in Role::Browser.mimes() {
        assert_eq!(m.defaults.set.get(*mime).map(String::as_str), Some("firefox.desktop"), "{mime} was left behind");
    }
    assert_eq!(row(&m, Role::Mail).app, None, "another role is untouched");
}

#[test]
fn a_handler_that_is_not_installed_still_names_the_row_and_back_leaves_the_choices_first() {
    let (mut m, _) = open();
    m.update(Msg::DefaultsLoaded(HashMap::from([("inode/directory".to_string(), "dolphin.desktop".to_string())])), at(20));
    assert_eq!(row(&m, Role::Files).app.as_deref(), Some("dolphin"), "a handler no longer installed is still named");

    m.update(Msg::DefaultsOpen(Role::Browser), at(30));
    m.update(Msg::Back, at(40));
    assert_eq!(m.defaults.role, None, "back closes the choices");
    assert!(m.nav.showing(Page::Defaults), "and stays on the page");
    m.update(Msg::Back, at(50));
    assert!(!m.nav.showing(Page::Defaults), "a second back leaves the page");
}

#[test]
fn opening_the_same_role_twice_closes_it_and_leaving_the_page_forgets_which_was_open() {
    let (mut m, _) = open();
    m.update(Msg::DefaultsOpen(Role::Browser), at(20));
    m.update(Msg::DefaultsOpen(Role::Browser), at(30));
    assert_eq!(m.defaults.role, None, "the same row toggles shut");

    m.update(Msg::DefaultsOpen(Role::Browser), at(40));
    m.update(Msg::Go(Page::Settings), at(50));
    settle(&mut m, 400);
    m.update(Msg::Go(Page::Defaults), at(500));
    assert_eq!(m.defaults.role, None, "the page opens on the role list");
}
