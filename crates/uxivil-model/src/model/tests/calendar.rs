use super::support::*;
use super::super::*;

#[test]
fn opening_the_calendar_loads_its_month_and_flipping_loads_the_next() {
    let mut m = model();
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 6 }), ..Default::default() }), at(0));
    let fx = m.update(Msg::ToggleCal, at(0));
    assert!(fx.contains(&Effect::Run(Action::LoadEvents(2026, 9))));
    let fx = m.update(Msg::Tick, at(16));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Run(Action::LoadEvents(..)))));
    let fx = m.update(Msg::CalNext, at(20));
    assert!(fx.contains(&Effect::Run(Action::LoadEvents(2026, 10))));
}

#[test]
fn events_arriving_for_another_month_are_ignored() {
    let mut m = model();
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 6 }), ..Default::default() }), at(0));
    m.update(Msg::ToggleCal, at(0));
    let e = events::Event { day: Ymd { year: 2026, month: 9, day: 7 }, minute: None, summary: "Late".into(), ..Default::default() };
    m.update(Msg::EventsLoaded(2026, 8, vec![e.clone()]), at(10));
    assert!(m.cal.events.is_empty());
    m.update(Msg::EventsLoaded(2026, 9, vec![e]), at(20));
    assert!(m.has_events(Ymd { year: 2026, month: 9, day: 7 }));
    assert_eq!(m.day_events(Ymd { year: 2026, month: 9, day: 7 }).len(), 1);
}

fn on_the_calendar() -> Model {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(0));
    m.update(Msg::ToggleCal, at(0));
    m
}

#[test]
fn the_plus_reveals_a_field_that_escape_takes_away_again() {
    let mut m = on_the_calendar();
    assert!(m.cal.add.is_none(), "nothing is shown until it is needed");
    m.update(Msg::CalAddOpen, at(10));
    assert_eq!(m.cal.add.as_deref(), Some(""));
    assert!(m.update(Msg::Tick, at(20)).contains(&Effect::Focus(Field::CalAdd)), "the field takes the keys once it is drawn");
    m.update(Msg::CalAddInput("Dentist".into()), at(30));
    m.update(Msg::Escape, at(40));
    assert!(m.cal.add.is_none(), "escape closes the field");
    assert!(m.nav.showing(Page::Cal), "and leaves the page alone");
    m.update(Msg::CalAddOpen, at(50));
    m.update(Msg::CalAddClose, at(60));
    assert!(m.cal.add.is_none());
}

#[test]
fn a_typed_line_becomes_a_draft_on_the_selected_day() {
    let mut m = on_the_calendar();
    m.update(Msg::CalDay(Ymd { year: 2026, month: 9, day: 14 }), at(10));
    m.update(Msg::CalAddOpen, at(20));
    m.update(Msg::CalAddInput("Dentist 14:30".into()), at(30));
    let fx = m.update(Msg::CalAddSubmit, at(40));
    let want = quickadd::Draft { title: "Dentist".into(), day: Ymd { year: 2026, month: 9, day: 14 }, minute: Some(870), end: None, lead: Some(10), calendar: "Local".into(), repeat: uxivil_core::events::Repeat::Never };
    assert!(runs(&fx).contains(&Action::CalAdd(want)), "{fx:?}");
    assert!(m.cal.add.is_none(), "a saved event closes the field");
}

#[test]
fn a_line_without_a_title_says_so_and_keeps_the_field() {
    let mut m = on_the_calendar();
    m.update(Msg::CalAddOpen, at(10));
    m.update(Msg::CalAddInput("14:30".into()), at(20));
    let fx = m.update(Msg::CalAddSubmit, at(30));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::CalAdd(_))));
    assert_eq!(m.cal.add.as_deref(), Some("14:30"), "the text stays so it can be fixed");
    assert_eq!(m.prompt.toast_text, "Nothing to add");
}

#[test]
fn the_socket_adds_an_event_without_opening_the_field() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(0));
    let fx = m.update(Msg::Ipc(Command::CalAdd("Dentist 14:30 tomorrow".into())), at(10));
    let want = quickadd::Draft { title: "Dentist".into(), day: Ymd { year: 2026, month: 9, day: 12 }, minute: Some(870), end: None, lead: Some(10), calendar: "Local".into(), repeat: uxivil_core::events::Repeat::Never };
    assert!(runs(&fx).contains(&Action::CalAdd(want)));
    assert!(m.nav.showing(Page::Cal), "the calendar comes forward to show what was added");
    assert!(m.cal.add.is_none(), "no field is opened");
    assert_eq!(m.cal.sel, Some(Ymd { year: 2026, month: 9, day: 12 }), "the day it landed on is selected");
}

#[test]
fn the_field_says_how_often_an_event_comes_round_and_leaves_a_rule_it_cannot_say_alone() {
    use uxivil_core::events::{Every, Repeat};
    let mut m = on_the_calendar();
    let day = Ymd { year: 2026, month: 9, day: 20 };
    let gym = events::Event { day, minute: Some(18 * 60), end: Some(19 * 60), summary: "Gym".into(), uid: "gym@home".into(), local: true, repeat: Repeat::Every(Every::Week, 1), ..Default::default() };
    let board = events::Event { day, minute: Some(10 * 60), summary: "Board".into(), uid: "board@work".into(), local: true, repeat: Repeat::Other, ..Default::default() };
    m.update(Msg::EventsLoaded(2026, 9, vec![gym, board]), at(10));
    let drafted = |fx: &[Effect]| {
        runs(fx).into_iter().find_map(|a| match a {
            Action::CalEdit(_, draft) => Some(draft),
            _ => None,
        })
    };

    m.update(Msg::CalEditOpen("gym@home".into()), at(20));
    assert_eq!(m.cal.add.as_deref(), Some("Gym 18:00-19:00 weekly"), "the field says how often it comes round");
    let fx = m.update(Msg::CalAddSubmit, at(30));
    assert_eq!(drafted(&fx).map(|d| d.repeat), Some(Repeat::Every(Every::Week, 1)), "and what it says is what is written");

    m.update(Msg::CalEditOpen("board@work".into()), at(40));
    assert_eq!(m.cal.add.as_deref(), Some("Board 10:00"), "a rule the field has no words for is not put into words");
    let fx = m.update(Msg::CalAddSubmit, at(50));
    assert_eq!(drafted(&fx).map(|d| d.repeat), Some(Repeat::Other), "so a field that says nothing has not taken it away");

    m.update(Msg::CalEditOpen("gym@home".into()), at(60));
    m.update(Msg::CalAddInput("Gym 18:00-19:00".into()), at(65));
    let fx = m.update(Msg::CalAddSubmit, at(70));
    assert_eq!(drafted(&fx).map(|d| d.repeat), Some(Repeat::Never), "a word the user rubs out is a word the user meant to rub out");
}

#[test]
fn a_repeating_event_goes_one_day_at_a_time_unless_the_whole_series_is_asked_for() {
    let mut m = on_the_calendar();
    let day = Ymd { year: 2026, month: 9, day: 15 };
    let gym = uxivil_core::events::Event { day, minute: Some(18 * 60), summary: "Gym".into(), uid: "gym@home".into(), local: true, repeat: uxivil_core::events::Repeat::Every(uxivil_core::events::Every::Week, 1), ..Default::default() };
    let lunch = uxivil_core::events::Event { day, minute: Some(12 * 60), summary: "Lunch".into(), uid: "lunch@home".into(), local: true, ..Default::default() };
    m.update(Msg::EventsLoaded(2026, 9, vec![gym.clone(), lunch.clone()]), at(10));
    let fx = m.update(Msg::CalDelete("gym@home".into()), at(20));
    assert!(runs(&fx).contains(&Action::CalDelete(gym.clone())), "the cross takes the night the user is looking at");
    let fx = m.update(Msg::CalDeleteSeries("gym@home".into()), at(30));
    assert!(runs(&fx).contains(&Action::CalDeleteSeries(gym)), "and the right button takes the term");
    let fx = m.update(Msg::CalDeleteSeries("lunch@home".into()), at(40));
    assert!(runs(&fx).contains(&Action::CalDelete(lunch)), "an event that happens once has no series to take");
}

#[test]
fn a_saved_or_deleted_event_reloads_the_month_and_a_failure_is_said_out_loud() {
    let mut m = on_the_calendar();
    let fx = m.update(Msg::CalDelete("a@local".into()), at(10));
    let local = uxivil_core::events::Event { uid: "a@local".into(), local: true, ..Default::default() };
    assert!(runs(&fx).contains(&Action::CalDelete(local)), "an event nobody is showing is still taken off this machine");

    let remote = uxivil_core::events::Event {
        day: Ymd { year: 2026, month: 9, day: 11 },
        summary: "Standup".into(),
        uid: "b@fastmail".into(),
        calendar: "Work".into(),
        local: false,
        href: Some("https://caldav.fastmail.com/dav/calendars/user/user/Work/b.ics".into()),
        ..Default::default()
    };
    m.update(Msg::EventsLoaded(2026, 9, vec![remote.clone()]), at(15));
    let fx = m.update(Msg::CalDelete("b@fastmail".into()), at(16));
    assert!(runs(&fx).contains(&Action::CalDelete(remote)), "a remote event is deleted where it lives, not on this machine");
    let fx = m.update(Msg::CalChanged(None), at(20));
    assert!(runs(&fx).contains(&Action::LoadEvents(2026, 9)), "the month is read back");
    assert!(runs(&fx).contains(&Action::LoadCalSources), "a first local event becomes a source");
    let fx = m.update(Msg::CalChanged(Some("disk full".into())), at(30));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::LoadEvents(..))));
    assert_eq!(m.prompt.toast_text, "disk full");
}

#[test]
fn the_agenda_is_all_day_first_and_only_grows_once_there_is_something_in_it() {
    let mut m = on_the_calendar();
    let day = Ymd { year: 2026, month: 9, day: 11 };
    settle(&mut m, 400);
    assert_eq!(m.presences.k(Key::CalAgenda), 0.0, "an empty day takes no room");
    let timed = events::Event { day, minute: Some(600), summary: "Stand up".into(), ..Default::default() };
    let allday = events::Event { day, minute: None, summary: "Holiday".into(), ..Default::default() };
    m.update(Msg::EventsLoaded(2026, 9, vec![timed, allday]), at(410));
    let list = m.agenda();
    assert_eq!(list.iter().map(|e| e.summary.as_str()).collect::<Vec<_>>(), vec!["Holiday", "Stand up"], "the agenda comes out in the order it is drawn, whatever order the day's events arrived in");
    assert!(m.presences.k(Key::CalAgenda) < 1.0, "it grows into place instead of jumping");
    settle(&mut m, 800);
    assert_eq!(m.presences.k(Key::CalAgenda), 1.0);
}

#[test]
fn a_hovered_local_row_offers_its_cross() {
    let mut m = on_the_calendar();
    let day = Ymd { year: 2026, month: 9, day: 11 };
    m.update(Msg::EventsLoaded(2026, 9, vec![events::Event { day, minute: Some(600), summary: "Mine".into(), uid: "a@local".into(), local: true, ..Default::default() }]), at(10));
    settle(&mut m, 400);
    assert_eq!(m.presences.k(Key::CalRowDelete(0)), 0.0);
    m.update(Msg::CalHover(0, true), at(410));
    settle(&mut m, 800);
    assert_eq!(m.presences.k(Key::CalRowDelete(0)), 1.0);
    m.update(Msg::CalHover(0, false), at(810));
    settle(&mut m, 1200);
    assert_eq!(m.presences.k(Key::CalRowDelete(0)), 0.0);
}

fn chooser_open(now: u64) -> Model {
    let mut m = on_the_calendar();
    m.update(Msg::Go(Page::CalSources), at(now));
    m.update(Msg::CalAccountOpen, at(now + 10));
    m
}

#[test]
fn the_chooser_reveals_exactly_the_fields_the_chosen_provider_needs() {
    let mut m = chooser_open(10);
    assert_eq!(m.cal.account.as_ref().expect("open").provider, None, "nothing is asked for until a provider is chosen");
    let cases = [
        (Provider::Nextcloud, vec![AccountField::Url, AccountField::User, AccountField::Secret], ""),
        (Provider::Fastmail, vec![AccountField::User, AccountField::Secret], "https://caldav.fastmail.com/dav/"),
        (Provider::Icloud, vec![AccountField::User, AccountField::Secret], "https://caldav.icloud.com/"),
        (Provider::CalDav, vec![AccountField::Url, AccountField::User, AccountField::Secret], ""),
        (Provider::Ics, vec![AccountField::Url], ""),
        (Provider::File, vec![AccountField::Path], ""),
        (Provider::Google, vec![], ""),
    ];
    let mut t = 100;
    for (provider, want, preset) in cases {
        m.update(Msg::CalPick(provider), at(t));
        let form = m.cal.account.as_ref().expect("open");
        assert_eq!(form.fields(), want.as_slice(), "{}", provider.name());
        assert_eq!(form.url, preset, "{} carries its own address", provider.name());
        t += 10;
    }
    m.update(Msg::CalPick(Provider::Google), at(t));
    assert_eq!(m.cal.account.as_ref().expect("open").provider, Some(Provider::Google), "picking the already active tile again is a no-op, not a silent close");
}

#[test]
fn picking_the_active_tile_again_keeps_whatever_was_typed() {
    let mut m = chooser_open(10);
    m.update(Msg::CalPick(Provider::CalDav), at(30));
    m.update(Msg::CalAccountInput(AccountField::Url, "https://cal.example.org/".into()), at(40));
    m.update(Msg::CalAccountInput(AccountField::User, "user".into()), at(50));
    let before = m.cal.account.clone().expect("open");
    m.update(Msg::CalPick(Provider::CalDav), at(60));
    assert_eq!(m.cal.account, Some(before), "clicking the tile you are already on must not wipe what was typed");
}

#[test]
fn google_says_why_it_cannot_be_added_and_offers_no_form() {
    let mut m = chooser_open(10);
    m.update(Msg::CalPick(Provider::Google), at(30));
    let form = m.cal.account.clone().expect("open");
    assert!(form.fields().is_empty());
    assert!(!form.ready() && !form.addable() && !form.checkable(), "there is nothing to check and nothing to add");
    assert!(Provider::Google.note().contains("OAuth"));
    let fx = m.update(Msg::CalAccountSave, at(40));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::CalAccountAdd(..))), "{fx:?}");
}

#[test]
fn a_caldav_account_is_checked_before_it_can_be_added() {
    let mut m = chooser_open(10);
    m.update(Msg::CalPick(Provider::Nextcloud), at(30));
    let fx = m.update(Msg::CalAccountSave, at(40));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::CalAccountAdd(..))), "an empty form adds nothing");
    m.update(Msg::CalAccountInput(AccountField::Url, "https://cloud.example/remote.php/dav".into()), at(50));
    m.update(Msg::CalAccountInput(AccountField::User, "user".into()), at(60));
    m.update(Msg::CalAccountInput(AccountField::Secret, "hunter2".into()), at(70));
    let form = m.cal.account.clone().expect("open");
    assert!(form.checkable() && !form.addable(), "a full form can be checked but is not added on trust");
    let fx = m.update(Msg::CalProbeRun, at(80));
    let entry = caldav::New { url: "https://cloud.example/remote.php/dav".into(), user: "user".into(), secret: "hunter2".into(), file: String::new() };
    assert!(runs(&fx).contains(&Action::CalProbe(None, Provider::Nextcloud, entry.clone(), 1)), "{fx:?}");
    assert_eq!(m.cal.account.as_ref().expect("open").probe, Probe::Running);
    m.update(Msg::CalProbed(1, Ok("3 calendars found".into())), at(90));
    assert_eq!(m.cal.account.as_ref().expect("open").probe.said(), Some("3 calendars found"));
    assert!(m.cal.account.as_ref().expect("open").addable());
    let fx = m.update(Msg::CalAccountSave, at(100));
    assert!(runs(&fx).contains(&Action::CalAccountAdd(None, Provider::Nextcloud, entry)), "{fx:?}");
    assert!(m.cal.account.is_none(), "adding closes the chooser");
}

#[test]
fn a_refused_check_is_shown_in_words_and_blocks_the_add() {
    let mut m = chooser_open(10);
    m.update(Msg::CalPick(Provider::CalDav), at(30));
    for (f, v) in [(AccountField::Url, "https://dav.example/"), (AccountField::User, "user"), (AccountField::Secret, "wrong")] {
        m.update(Msg::CalAccountInput(f, v.into()), at(40));
    }
    m.update(Msg::CalProbeRun, at(50));
    m.update(Msg::CalProbed(1, Err("Sign-in refused".into())), at(60));
    let form = m.cal.account.clone().expect("open");
    assert!(form.probe.bad());
    assert_eq!(form.probe.said(), Some("Sign-in refused"));
    assert!(!form.addable(), "a refused account is not added");
    m.update(Msg::CalAccountInput(AccountField::Secret, "right".into()), at(70));
    assert_eq!(m.cal.account.as_ref().expect("open").probe, Probe::Idle, "editing a field clears the old answer");
    let fx = m.update(Msg::CalProbeRun, at(80));
    let entry = caldav::New { url: "https://dav.example/".into(), user: "user".into(), secret: "right".into(), file: String::new() };
    assert!(runs(&fx).contains(&Action::CalProbe(None, Provider::CalDav, entry, 2)), "the fixed field can be checked again, not stuck behind the old failure: {fx:?}");
    m.update(Msg::CalProbed(2, Ok("1 calendar found".into())), at(90));
    assert!(m.cal.account.as_ref().expect("open").addable(), "a check that now succeeds unblocks the add");
}

#[test]
fn a_check_that_comes_back_late_is_ignored() {
    let mut m = chooser_open(10);
    m.update(Msg::CalPick(Provider::Ics), at(30));
    m.update(Msg::CalAccountInput(AccountField::Url, "webcal://example.com/a.ics".into()), at(40));
    m.update(Msg::CalProbeRun, at(50));
    m.update(Msg::CalAccountInput(AccountField::Url, "https://example.com/b.ics".into()), at(60));
    m.update(Msg::CalProbeRun, at(70));
    m.update(Msg::CalProbed(1, Ok("9 events found".into())), at(80));
    assert_eq!(m.cal.account.as_ref().expect("open").probe, Probe::Running, "the answer to the first address is dropped");
    m.update(Msg::CalProbed(2, Ok("2 events found".into())), at(90));
    assert_eq!(m.cal.account.as_ref().expect("open").probe.said(), Some("2 events found"));
}

#[test]
fn a_local_file_needs_no_check_and_is_added_straight_away() {
    let mut m = chooser_open(10);
    m.update(Msg::CalPick(Provider::File), at(30));
    m.update(Msg::CalAccountInput(AccountField::Path, "~/calendars/home.ics".into()), at(40));
    let form = m.cal.account.clone().expect("open");
    assert!(!form.checkable(), "a file is not probed over the network");
    assert!(form.addable());
    let fx = m.update(Msg::CalAccountSave, at(50));
    let entry = caldav::New { file: "~/calendars/home.ics".into(), ..caldav::New::default() };
    assert!(runs(&fx).contains(&Action::CalAccountAdd(None, Provider::File, entry)), "{fx:?}");
}

#[test]
fn the_chooser_closes_on_escape_and_on_the_plus_again() {
    let mut m = chooser_open(10);
    m.update(Msg::CalAccountOpen, at(30));
    assert!(m.cal.account.is_none(), "the plus toggles the chooser shut");
    m.update(Msg::CalAccountOpen, at(40));
    m.update(Msg::Escape, at(50));
    assert!(m.cal.account.is_none(), "escape closes it too");
    assert!(m.nav.showing(Page::CalSources));
}

#[test]
fn opening_edit_prefills_the_form_and_never_reads_the_stored_secret_back() {
    let mut m = on_the_calendar();
    m.update(Msg::Go(Page::CalSources), at(10));
    let fx = m.update(Msg::CalAccountEdit("cal.example.org".into()), at(20));
    assert!(runs(&fx).contains(&Action::CalAccountFind("cal.example.org".into())), "{fx:?}");
    assert!(m.cal.account.is_none(), "nothing opens until the lookup answers");
    let entry = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: String::new(), file: String::new() };
    m.update(Msg::CalAccountFound("cal.example.org".into(), Ok((Provider::CalDav, entry))), at(30));
    let form = m.cal.account.clone().expect("open");
    assert_eq!(form.editing.as_deref(), Some("cal.example.org"));
    assert_eq!(form.provider, Some(Provider::CalDav));
    assert_eq!(form.url, "https://cal.example.org/");
    assert_eq!(form.user, "user");
    assert!(form.secret.is_empty(), "the stored password is never read back into the form");
    assert!(form.ready(), "an editing form is ready to check even with the secret left blank");
}

#[test]
fn saving_an_edit_with_a_blank_secret_asks_the_write_to_keep_the_one_that_was_there() {
    let mut m = on_the_calendar();
    let entry = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: String::new(), file: String::new() };
    m.update(Msg::CalAccountFound("cal.example.org".into(), Ok((Provider::CalDav, entry))), at(10));
    m.update(Msg::CalAccountInput(AccountField::User, "mon2".into()), at(20));
    m.update(Msg::CalProbeRun, at(30));
    m.update(Msg::CalProbed(1, Ok("2 calendars found".into())), at(40));
    let fx = m.update(Msg::CalAccountSave, at(50));
    let saved = caldav::New { url: "https://cal.example.org/".into(), user: "mon2".into(), secret: String::new(), file: String::new() };
    assert!(runs(&fx).contains(&Action::CalAccountAdd(Some("cal.example.org".into()), Provider::CalDav, saved)), "an edit replaces the same block, blank secret and all: {fx:?}");
    assert!(m.cal.account.is_none(), "saving closes the form");
}

#[test]
fn checking_an_edit_with_a_blank_secret_still_names_the_account_being_edited() {
    let mut m = on_the_calendar();
    let entry = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: String::new(), file: String::new() };
    m.update(Msg::CalAccountFound("cal.example.org".into(), Ok((Provider::CalDav, entry))), at(10));
    let fx = m.update(Msg::CalProbeRun, at(20));
    let unchanged = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: String::new(), file: String::new() };
    assert!(
        runs(&fx).contains(&Action::CalProbe(Some("cal.example.org".into()), Provider::CalDav, unchanged, 1)),
        "the probe must carry which account is being edited so the shell can fill in its stored secret: {fx:?}"
    );
}

#[test]
fn saving_an_edit_with_a_freshly_typed_secret_sends_it_along() {
    let mut m = on_the_calendar();
    let entry = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: String::new(), file: String::new() };
    m.update(Msg::CalAccountFound("cal.example.org".into(), Ok((Provider::CalDav, entry))), at(10));
    m.update(Msg::CalAccountInput(AccountField::Secret, "newpass".into()), at(20));
    m.update(Msg::CalProbeRun, at(30));
    m.update(Msg::CalProbed(1, Ok("2 calendars found".into())), at(40));
    let fx = m.update(Msg::CalAccountSave, at(50));
    let saved = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: "newpass".into(), file: String::new() };
    assert!(runs(&fx).contains(&Action::CalAccountAdd(Some("cal.example.org".into()), Provider::CalDav, saved)), "{fx:?}");
}

#[test]
fn an_account_that_vanished_before_the_edit_opened_says_so_instead_of_opening_nothing() {
    let mut m = on_the_calendar();
    m.update(Msg::CalAccountFound("Ghost".into(), Err("Ghost is no longer there".into())), at(10));
    assert!(m.cal.account.is_none(), "nothing opens if the lookup failed");
    assert_eq!(m.prompt.toast_text, "Ghost is no longer there");
}

#[test]
fn switching_provider_mid_edit_keeps_the_edit_instead_of_silently_becoming_an_add() {
    let mut m = on_the_calendar();
    let entry = caldav::New { url: "https://cal.example.org/".into(), user: "user".into(), secret: String::new(), file: String::new() };
    m.update(Msg::CalAccountFound("cal.example.org".into(), Ok((Provider::CalDav, entry))), at(10));
    m.update(Msg::CalPick(Provider::Nextcloud), at(20));
    assert_eq!(m.cal.account.as_ref().expect("open").editing.as_deref(), Some("cal.example.org"), "picking a different tile must not drop which account is being edited");
}

#[test]
fn enter_on_the_calendar_never_launches_an_app() {
    let mut m = on_the_calendar();
    m.update(Msg::AppsLoaded(vec![apps::App { id: "a".into(), name: "a".into(), ..Default::default() }]), at(10));
    let fx = m.update(Msg::Submit, at(20));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::Launch(_))), "{fx:?}");
}

#[test]
fn pressing_an_event_fills_the_field_with_it_and_submitting_writes_that_same_event_back() {
    let mut m = on_the_calendar();
    let event = uxivil_core::events::Event {
        day: Ymd { year: 2026, month: 9, day: 20 },
        minute: Some(10 * 60),
        end: Some(11 * 60),
        summary: "Brunch".into(),
        uid: "b@fastmail".into(),
        lead: Some(10),
        calendar: "Home".into(),
        local: false,
        href: Some("https://caldav.fastmail.com/dav/calendars/user/user/Home/b.ics".into()),
        repeat: uxivil_core::events::Repeat::Never,
    };
    m.update(Msg::EventsLoaded(2026, 9, vec![event.clone()]), at(10));
    m.update(Msg::CalEditOpen("b@fastmail".into()), at(20));
    assert_eq!(m.cal.add.as_deref(), Some("Brunch 10:00-11:00 #Home"), "the field opens with the event written out");
    assert_eq!(m.cal.sel, Some(Ymd { year: 2026, month: 9, day: 20 }), "and its day is the one shown");

    m.update(Msg::CalAddInput("Late brunch 11:30-12:30 #Home".into()), at(30));
    let fx = m.update(Msg::CalAddSubmit, at(40));
    let sent = runs(&fx).into_iter().find_map(|a| match a {
        Action::CalEdit(e, d) => Some((e, d)),
        _ => None,
    });
    let (was, now) = sent.expect("an edit, not a second event");
    assert_eq!(was.uid, "b@fastmail", "the event keeps the identity it had");
    assert_eq!(was.href, event.href, "and its address on the server");
    assert_eq!(now.title, "Late brunch");
    assert_eq!(now.minute, Some(11 * 60 + 30));
    assert_eq!(now.end, Some(12 * 60 + 30));
    assert_eq!(now.calendar, "Home", "an edit stays on the calendar it was on");

    m.update(Msg::CalEditOpen("b@fastmail".into()), at(50));
    m.update(Msg::CalAddInput("Brunch 10:00".into()), at(60));
    let fx = m.update(Msg::CalAddSubmit, at(70));
    let moved = runs(&fx).into_iter().find_map(|a| match a {
        Action::CalEdit(_, d) => Some(d),
        _ => None,
    });
    assert_eq!(moved.map(|d| d.calendar), Some("Home".to_string()), "taking the calendar out of the words does not move the event to the default one");
    assert!(m.cal.editing.is_none(), "the field stops editing once it is submitted");
}

#[test]
fn an_event_nobody_can_write_offers_no_editor_and_closing_the_field_forgets_it() {
    let mut m = on_the_calendar();
    let read_only = uxivil_core::events::Event {
        day: Ymd { year: 2026, month: 9, day: 20 },
        summary: "Bank holiday".into(),
        uid: "h@holidays".into(),
        calendar: "Holidays".into(),
        local: false,
        href: None,
        ..Default::default()
    };
    m.update(Msg::EventsLoaded(2026, 9, vec![read_only]), at(10));
    m.update(Msg::CalEditOpen("h@holidays".into()), at(20));
    assert!(m.cal.add.is_none(), "a subscription nobody can write to does not open a field that cannot be saved");

    let mine = uxivil_core::events::Event { day: Ymd { year: 2026, month: 9, day: 20 }, summary: "Mine".into(), uid: "a@local".into(), local: true, ..Default::default() };
    m.update(Msg::EventsLoaded(2026, 9, vec![mine]), at(30));
    m.update(Msg::CalEditOpen("a@local".into()), at(40));
    assert!(m.cal.editing.is_some());
    m.update(Msg::CalAddClose, at(50));
    assert!(m.cal.editing.is_none(), "closing the field stops the edit, so the next add is an add");
    let fx = m.update(Msg::Ipc(Command::CalAdd("Dentist 14:30".into())), at(60));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::CalAdd(_))), "{:?}", runs(&fx));
}
