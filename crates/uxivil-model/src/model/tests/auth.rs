use super::support::*;
use super::super::*;
use uxivil_core::polkit::{Ask, Auth, Question, TRY_AGAIN};

const MESSAGE: &str = "Authentication is needed to run `/usr/bin/true' as the super user";

fn ask(id: u64, asked: u32) -> Ask {
    Ask { id, message: MESSAGE.into(), user: "user".into(), question: (asked > 0).then(|| Question { label: "Password:".into(), echo: false }), asked, ..Default::default() }
}

fn feed(asks: Vec<Ask>) -> Msg {
    Msg::Auth(Auth { answering: true, asks })
}

#[test]
fn a_request_opens_the_panel_on_its_question_and_the_field_takes_the_keys() {
    let mut m = model();
    assert!(!m.nav.is_open());
    m.update(feed(vec![ask(1, 1)]), at(0));
    assert!(m.nav.is_open(), "an app asking for rights is answered on screen, not in a terminal");
    let p = m.prompt.auth().expect("the dialog shows the request");
    assert_eq!(p.label.as_deref(), Some("Password"), "PAM's colon is not part of the placeholder");
    assert_eq!(p.message, MESSAGE);
    assert_eq!(m.keyboard(), KeyMode::Exclusive);
    let mut focused = false;
    for t in (0..400).step_by(16) {
        focused |= m.update(Msg::Tick, at(t)).contains(&Effect::Focus(Field::Auth));
    }
    assert!(focused, "the field is focused once it is drawn");
}

#[test]
fn the_answer_goes_to_the_request_it_was_typed_for_and_the_field_waits_for_the_verdict() {
    let mut m = model();
    m.update(feed(vec![ask(7, 1)]), at(0));
    m.update(Msg::AuthInput("hunter2".into()), at(10));
    let fx = m.update(Msg::ConfirmYes, at(20));
    assert_eq!(runs(&fx), vec![Action::AuthAnswer(7, "hunter2".into())]);
    assert!(m.prompt.auth().is_some_and(|p| p.busy && !p.can_answer()));
    m.update(Msg::AuthInput("more".into()), at(30));
    assert_eq!(m.prompt.auth().map(|p| p.text.as_str()), Some("hunter2"), "nothing is typed into an answer already sent");
    assert!(runs(&m.update(Msg::ConfirmYes, at(40))).is_empty(), "one answer per question");
    m.update(feed(vec![Ask { question: None, ..ask(7, 1) }]), at(50));
    assert!(m.prompt.auth().is_some_and(|p| p.busy), "while the helper checks, the dialog keeps saying so");
}

#[test]
fn a_wrong_answer_asks_again_with_an_empty_field_and_says_why() {
    let mut m = model();
    m.update(feed(vec![ask(1, 1)]), at(0));
    m.update(Msg::AuthInput("wrong".into()), at(10));
    m.update(Msg::ConfirmYes, at(20));
    m.update(feed(vec![Ask { error: Some(TRY_AGAIN.into()), ..ask(1, 2) }]), at(30));
    let p = m.prompt.auth().expect("still asking");
    assert!(p.text.is_empty() && p.can_answer());
    assert_eq!(p.error.as_deref(), Some(TRY_AGAIN));
}

#[test]
fn a_fingerprint_reader_is_waited_on_without_a_field_to_type_into() {
    let mut m = model();
    m.update(feed(vec![Ask { info: Some("Place your finger on the fingerprint reader".into()), ..ask(1, 0) }]), at(0));
    let p = m.prompt.auth().expect("the dialog shows while the reader waits");
    assert!(!p.can_answer(), "there is no question to answer yet");
    assert_eq!(p.info.as_deref(), Some("Place your finger on the fingerprint reader"));
    assert!(runs(&m.update(Msg::ConfirmYes, at(10))).is_empty());
    m.update(feed(vec![ask(1, 1)]), at(20));
    assert!(m.prompt.auth().is_some_and(|p| p.can_answer()), "the password is asked for when the reader gives up");
}

#[test]
fn cancelling_tells_polkit_and_closes_only_the_panel_the_request_opened() {
    for how in [Msg::ConfirmNo, Msg::Escape, Msg::TogglePanel] {
        let mut m = model();
        m.update(feed(vec![ask(3, 1)]), at(0));
        let fx = m.update(how.clone(), at(10));
        assert_eq!(runs(&fx), vec![Action::AuthCancel(3)], "{how:?}");
        assert!(m.prompt.auth().is_none(), "{how:?}");
        assert!(!m.nav.is_open() || matches!(how, Msg::TogglePanel), "{how:?}: the panel it opened goes with it");
        m.update(feed(vec![ask(3, 1)]), at(20));
        assert!(m.prompt.auth().is_none(), "{how:?}: a request already cancelled does not come back before polkit drops it");
    }
}

#[test]
fn a_granted_request_leaves_the_panel_as_the_user_had_it() {
    let mut m = model();
    m.update(feed(vec![ask(1, 1)]), at(0));
    m.update(feed(vec![]), at(10));
    assert!(m.prompt.auth().is_none());
    assert!(!m.nav.is_open(), "the panel the request opened closes with it");

    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    m.update(feed(vec![ask(1, 1)]), at(10));
    m.update(feed(vec![]), at(20));
    assert!(m.nav.is_open(), "a panel the user had open stays open");
}

#[test]
fn requests_queue_and_the_next_one_follows_the_first() {
    let mut m = model();
    m.update(feed(vec![ask(1, 1), ask(2, 1)]), at(0));
    assert_eq!(m.prompt.auth().map(|p| p.id), Some(1));
    m.update(Msg::ConfirmNo, at(10));
    m.update(feed(vec![ask(1, 1), ask(2, 1)]), at(20));
    assert_eq!(m.prompt.auth().map(|p| p.id), Some(2), "the cancelled one is skipped, the next one is asked");
}

#[test]
fn a_power_question_gives_way_to_a_request_and_cannot_cover_one() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    m.update(Msg::Power(PowerAction::Restart), at(10));
    m.update(feed(vec![ask(1, 1)]), at(20));
    assert!(m.prompt.auth().is_some());
    m.update(Msg::Power(PowerAction::PowerOff), at(30));
    assert!(m.prompt.auth().is_some(), "power off does not hide a request someone is waiting on");
    let fx = m.update(Msg::ConfirmYes, at(40));
    assert!(!runs(&fx).contains(&Action::PowerOff));
}

#[test]
fn the_island_stays_while_a_request_waits() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(feed(vec![ask(1, 1)]), at(10));
    let fx = m.update(Msg::IpcIdle(m.gens.ipc), at(20));
    assert!(runs(&fx).is_empty());
    assert!(m.nav.is_open(), "the idle close does not walk away from a question");
}
