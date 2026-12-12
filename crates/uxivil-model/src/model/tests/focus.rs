use super::support::*;
use super::super::*;

fn focused(fx: &[Effect]) -> Vec<Field> {
    fx.iter().filter_map(|e| if let Effect::Focus(f) = e { Some(*f) } else { None }).collect()
}

#[test]
fn a_field_takes_the_keys_only_once_it_is_on_screen_and_then_only_once() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Go(Page::Emoji), at(10));
    assert!(focused(&fx).contains(&Field::Emoji), "the page asks for the field as it arrives");

    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Go(Page::Apps), at(10));
    settle(&mut m, 1000);
    assert!(focused(&m.update(Msg::Tick, at(1010))).is_empty(), "a field nobody is typing into is not asked for again");
    let fx = m.update(Msg::Typed("k".into()), at(1010));
    assert_eq!(m.run.focus_want, Some(Field::Search), "typing wants the field that does not exist yet");
    assert!(focused(&fx).is_empty(), "and the field is not asked for on the frame that starts drawing it");
    let mut asked = 0;
    for i in 0..40 {
        asked += focused(&m.update(Msg::Tick, at(1020 + i * 16))).len();
    }
    assert_eq!(asked, 1, "it is asked for once the field exists, and only once");
    assert_eq!(m.run.focus_want, None, "the want is spent");
}

#[test]
fn the_password_field_is_asked_for_the_moment_the_prompt_exists() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Net(network::Network { wifi_enabled: true, aps: vec![network::Ap { ssid: "cafe".into(), secured: true, ..Default::default() }], ..Default::default() }), at(10));
    m.update(Msg::Go(Page::Wifi), at(20));
    let fx = m.update(Msg::PickAp(0), at(30));
    assert!(m.prompt.pw.is_some(), "a secured network nobody knows asks for a password");
    assert_eq!(focused(&fx), vec![Field::Password], "and the field is there to be asked for at once");
}

#[test]
fn the_timer_field_belongs_to_the_page_and_is_asked_for_with_it() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Go(Page::Timer), at(10));
    assert_eq!(focused(&fx), vec![Field::Timer]);
    m.update(Msg::Go(Page::Apps), at(20));
    assert!(!m.field_ready(Field::Timer), "away from the page there is nothing to type into");
}

#[test]
fn a_reply_field_waits_for_its_own_notification_and_no_other() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let note = |id: u32| notify::Notif { id, reply: Some(notify::Reply { placeholder: "Reply".into(), submit: "Send".into() }), ..Default::default() };
    m.update(Msg::Notif(notify::Notifications { items: vec![note(1), note(2)], available: true, ..Default::default() }), at(10));
    m.update(Msg::NotifReply(1), at(30));
    settle(&mut m, 1000);
    assert!(m.field_ready(Field::Reply), "the field on the note being replied to is the one that is ready");
    m.update(Msg::NotifReply(2), at(1000));
    settle(&mut m, 2000);
    assert!(m.field_ready(Field::Reply), "and moving to another note moves the field with it");
    m.update(Msg::Escape, at(2000));
    assert!(!m.field_ready(Field::Reply), "with no reply open there is no field");
}
