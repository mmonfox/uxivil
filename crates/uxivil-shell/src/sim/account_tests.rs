use super::*;
use uxivil_core::caldav::{Field as AccountField, Provider};
use uxivil_model::model::Probe;
use uxivil_model::nav::Page;

fn sim() -> Sim {
    Sim::new(&Options::default())
}

fn caldav_form_open(sim: &mut Sim) {
    sim.dispatch(Msg::Go(Page::CalSources));
    sim.tick(400);
    sim.dispatch(Msg::CalAccountOpen);
    sim.tick(400);
    sim.dispatch(Msg::CalPick(Provider::CalDav));
    sim.tick(400);
}

#[test]
fn the_url_field_takes_real_keyboard_focus_once_the_provider_is_picked() {
    let mut sim = sim();
    caldav_form_open(&mut sim);
    sim.type_text("https://cal.example.org/");
    assert_eq!(sim.model.cal.account.as_ref().expect("open").url, "https://cal.example.org/", "the freshly revealed url field is focused without a click");
}

#[test]
fn a_field_stays_editable_and_the_check_can_be_retried_after_a_failed_probe() {
    let mut sim = sim();
    caldav_form_open(&mut sim);
    sim.type_text("https://cal.example.org/");
    sim.dispatch(Msg::CalAccountInput(AccountField::User, "user".into()));
    sim.dispatch(Msg::CalAccountInput(AccountField::Secret, "wrong".into()));
    sim.dispatch(Msg::CalProbeRun);
    let gen = sim.model.cal.account.as_ref().expect("open").gen;
    sim.dispatch(Msg::CalProbed(gen, Err("Wrong user name or password".into())));
    assert!(sim.model.cal.account.as_ref().expect("open").probe.bad(), "the failure is recorded");

    sim.type_text("x");
    let form = sim.model.cal.account.as_ref().expect("open");
    assert_eq!(form.url, "https://cal.example.org/x", "the url field must still take keystrokes once the failure row appears below it");
    assert_eq!(form.probe, Probe::Idle, "typing again clears the old failed answer so Check is live again");

    sim.dispatch(Msg::CalAccountInput(AccountField::Secret, "right".into()));
    sim.dispatch(Msg::CalProbeRun);
    let gen = sim.model.cal.account.as_ref().expect("open").gen;
    assert!(gen > 0, "a fixed field starts a fresh check");
    sim.dispatch(Msg::CalProbed(gen, Ok("1 calendar found".into())));
    assert!(sim.model.cal.account.as_ref().expect("open").addable(), "a check that now succeeds unblocks the add");
}
