use super::super::*;
use super::support::*;

pub fn calendar(account: &str, name: &str) -> caldav::Calendar {
    caldav::Calendar { account: account.into(), name: name.into(), url: format!("https://dav.example/{name}/"), color: None, tag: None, events: 3 }
}

pub fn status(name: &str, error: Option<&str>) -> caldav::Status {
    caldav::Status { account: name.into(), list: vec![calendar(name, "Work")], error: error.map(str::to_string), writable: true }
}

#[test]
fn the_shown_month_is_what_the_sync_task_is_asked_for() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Clock(clock::Clock { time: "10:00".into(), date: "2026-09-11".into(), today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(10));
    assert!(runs(&fx).contains(&Action::WantMonth(2026, 9)), "the current month syncs without opening anything");
    let fx = m.update(Msg::Tick, at(20));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::WantMonth(..))), "the same month is not asked for twice");
    m.update(Msg::ToggleCal, at(30));
    let fx = m.update(Msg::CalPrev, at(40));
    assert!(runs(&fx).contains(&Action::WantMonth(2026, 8)), "paging back syncs the month you are looking at");
}

#[test]
fn a_sync_result_reloads_the_month_and_shows_up_on_the_calendars_page() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Clock(clock::Clock { time: "10:00".into(), date: "2026-09-11".into(), today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(10));
    m.update(Msg::ToggleCal, at(20));
    let remote = caldav::Remote { accounts: vec![status("Fastmail", None)], syncing: false };
    let fx = m.update(Msg::Caldav(remote.clone()), at(30));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::LoadEvents(2026, 9))), "new remote events are read back for the shown month");
    assert_eq!(m.caldav_accounts().len(), 1);
    let fx = m.update(Msg::Caldav(remote), at(40));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::LoadEvents(..))), "an unchanged sync reloads nothing");
    let fx = m.update(Msg::CalRefresh, at(50));
    assert!(runs(&fx).contains(&Action::CaldavRefresh(2026, 9)), "the refresh button syncs the shown month");
}

#[test]
fn a_failing_account_keeps_its_name_and_reason() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Caldav(caldav::Remote { accounts: vec![status("Broken", Some("Sign-in refused"))], syncing: false }), at(10));
    let shown = m.caldav_accounts();
    assert_eq!(shown[0].account, "Broken");
    assert_eq!(shown[0].error.as_deref(), Some("Sign-in refused"));
}

#[test]
fn two_caldav_accounts_both_keep_their_own_row_and_remove_control() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let personal = caldav::Status { account: "cal.example.org".into(), list: vec![calendar("cal.example.org", "Home")], error: None, writable: true };
    let office = caldav::Status { account: "dav.example".into(), list: vec![calendar("dav.example", "Team")], error: None, writable: true };
    m.update(Msg::Caldav(caldav::Remote { accounts: vec![personal, office], syncing: false }), at(10));
    assert_eq!(m.caldav_accounts().len(), 2, "adding a second self hosted account must not replace the first");
    let rows = m.calendar_rows();
    assert_eq!(rows.iter().filter_map(|r| r.account.as_deref()).collect::<Vec<_>>(), ["cal.example.org", "dav.example"], "{rows:?}");
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Local", "Home", "Team"], "both accounts' own calendars are listed side by side");
    for name in ["cal.example.org", "dav.example"] {
        let fx = m.update(Msg::CalRemove(name.into()), at(20));
        assert!(runs(&fx).contains(&Action::CalAccountRemove(name.into())), "each account gets a working remove control: {fx:?}");
    }
}

pub(super) fn synced(now: u64) -> Model {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(10));
    m.update(Msg::ToggleCal, at(20));
    let account = caldav::Status {
        account: "Fastmail".into(),
        list: vec![calendar("Fastmail", "Work"), calendar("Fastmail", "Home")],
        error: None,
        writable: true,
    };
    m.update(Msg::Caldav(caldav::Remote { accounts: vec![account], syncing: false }), at(now));
    m
}

#[test]
fn the_calendar_list_leads_with_local_and_local_is_the_default_until_one_is_chosen() {
    let m = synced(30);
    let rows = m.calendar_rows();
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Local", "Work", "Home"]);
    assert_eq!(m.last_calendar(), "Local");
    assert!(rows.iter().all(|r| r.shown), "nothing is hidden to begin with");
    assert!(rows[0].account.is_none(), "local is not an account and cannot be removed");
    assert_eq!(rows[1].account.as_deref(), Some("Fastmail"));
    assert_eq!(m.writable_calendars(), ["Local", "Work", "Home"]);
}

fn drag_row(m: &mut Model, from: f32, to: f32, ms: u64) -> Vec<Effect> {
    m.update(Msg::CalGrab(from), at(ms));
    m.update(Msg::CalCursor(to), at(ms + 1));
    m.update(Msg::CalDrop, at(ms + 2))
}

#[test]
fn dragging_a_calendar_writes_the_order_and_leaves_the_default_where_it_was() {
    let mut m = synced(30);
    let fx = drag_row(&mut m, 1.5, 0.5, 40);
    assert_eq!(m.calendar_names(), ["Work", "Local", "Home"], "the row lands where it was dropped");
    assert_eq!(m.last_calendar(), "Local", "moving a calendar never changes where an event is saved");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveConfig(c) if c.calendar_order.starts_with("Work"))), "{fx:?}");
    let fx = m.update(Msg::CalDrop, at(60));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::SaveConfig(_))), "a drop without a grab writes nothing");
}

fn add_event(m: &mut Model, text: &str, ms: u64) -> Vec<Effect> {
    m.update(Msg::CalAddOpen, at(ms));
    m.update(Msg::CalAddInput(text.into()), at(ms + 1));
    m.update(Msg::CalAddSubmit, at(ms + 2))
}

#[test]
fn the_calendar_an_event_was_written_to_is_where_the_next_one_starts() {
    let mut m = synced(30);
    assert_eq!(m.last_calendar(), "Local", "nothing has been written yet, so the machine's own calendar");

    m.update(Msg::CalTarget, at(40));
    let aimed = m.target_calendar();
    assert_ne!(aimed, "Local", "the chip beside the field moved the aim off local");

    let fx = add_event(&mut m, "standup 9am", 50);
    assert_eq!(m.last_calendar(), aimed, "writing an event remembers where it went");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveConfig(c) if c.last_calendar == aimed)), "and says so to the file: {fx:?}");
    assert_eq!(m.target_calendar(), aimed, "so the next event starts there without being asked");

    let fx = add_event(&mut m, "lunch 1pm", 60);
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::SaveConfig(_))), "a second event in the same calendar has nothing new to remember");

    drag_row(&mut m, 1.5, 0.5, 70);
    assert_eq!(m.last_calendar(), aimed, "what is remembered is a name, so a reorder cannot move it");
    m.update(Msg::CalRemove("Fastmail".into()), at(80));
    m.update(Msg::Caldav(caldav::Remote::default()), at(90));
    assert_eq!(m.last_calendar(), "Local", "and taking that account away falls back to local");
}

#[test]
fn a_dragged_calendar_glides_to_its_new_row_and_settles_there() {
    let mut m = synced(30);
    m.update(Msg::Go(Page::CalSources), at(31));
    let names = m.calendar_names();
    let moved = names[1].clone();
    m.update(Msg::CalGrab(1.5), at(40));
    m.update(Msg::CalCursor(0.5), at(41));
    assert!((m.cal.rows.y(&m.calendar_names(), &moved) - 0.0).abs() > 0.5, "it has not arrived the moment the order changed");
    m.update(Msg::CalDrop, at(42));
    let mut ms = 42;
    while m.animating() && ms < 4000 {
        ms += 16;
        m.update(Msg::Tick, at(ms));
    }
    assert!(!m.animating(), "the row settles");
    assert!((m.cal.rows.y(&m.calendar_names(), &moved)).abs() < 0.01, "and rests exactly where the list says it sits");
}

#[test]
fn the_calendar_last_written_to_is_skipped_while_it_cannot_take_an_event() {
    let mut m = synced(30);
    m.update(Msg::CalTarget, at(40));
    add_event(&mut m, "standup 9am", 41);
    assert_eq!(m.last_calendar(), "Work");
    drag_row(&mut m, 1.5, 0.5, 45);
    m.update(Msg::Caldav(caldav::Remote::default()), at(50));
    assert_eq!(m.last_calendar(), "Local", "a calendar that stopped syncing is not a place to save to");
    assert_eq!(uxivil_core::config::names(&m.settings.cfg.calendar_order)[0], "Work", "its place is kept for when it comes back");
    assert_eq!(m.settings.cfg.last_calendar, "Work", "and so is the memory of it, for when it does");
}

#[test]
fn hiding_a_calendar_takes_its_events_off_the_month_and_is_remembered() {
    let mut m = synced(30);
    let day = Ymd { year: 2026, month: 9, day: 14 };
    let event = |cal: &str| events::Event { day, minute: Some(600), summary: cal.into(), uid: cal.into(), calendar: cal.into(), ..Default::default() };
    m.update(Msg::EventsLoaded(2026, 9, vec![event("Work"), event("Home")]), at(40));
    m.update(Msg::CalDay(day), at(50));
    assert_eq!(m.agenda().len(), 2);
    assert!(m.has_events(day));
    let fx = m.update(Msg::CalShown("Work".into()), at(60));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveConfig(c) if c.hidden_calendars.contains("Work"))), "{fx:?}");
    assert_eq!(m.agenda().len(), 1, "the hidden calendar's events are gone from the day");
    assert_eq!(m.agenda()[0].calendar, "Home");
    assert!(!m.calendar_rows()[1].shown, "and its switch reads off");
    m.update(Msg::CalShown("Home".into()), at(70));
    assert!(!m.has_events(day), "hiding every calendar clears the day's dot");
    m.update(Msg::CalShown("Work".into()), at(80));
    assert_eq!(m.agenda().len(), 1, "showing it again brings its events back");
    assert!(m.calendar_rows()[1].shown);
}

#[test]
fn the_quick_add_chip_cycles_through_the_calendars_an_event_can_be_saved_to() {
    let mut m = synced(30);
    assert_eq!(m.target_calendar(), "Local");
    m.update(Msg::CalTarget, at(40));
    assert_eq!(m.target_calendar(), "Work");
    m.update(Msg::CalTarget, at(50));
    assert_eq!(m.target_calendar(), "Home");
    m.update(Msg::CalTarget, at(60));
    assert_eq!(m.target_calendar(), "Local", "the chip wraps round");
    m.update(Msg::CalTarget, at(65));
    m.update(Msg::CalGrab(2.5), at(70));
    m.update(Msg::CalCursor(0.5), at(71));
    m.update(Msg::CalDrop, at(72));
    assert_eq!(m.target_calendar(), "Work", "reordering the calendars is not a choice, so the chip stays");
}

#[test]
fn an_event_is_saved_to_the_chip_calendar_unless_the_line_names_another() {
    let mut m = synced(30);
    m.update(Msg::CalDay(Ymd { year: 2026, month: 9, day: 14 }), at(40));
    m.update(Msg::CalTarget, at(50));
    m.update(Msg::CalAddOpen, at(60));
    m.update(Msg::CalAddInput("Standup 9:30".into()), at(70));
    let fx = m.update(Msg::CalAddSubmit, at(80));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::CalAdd(d) if d.calendar == "Work" && d.title == "Standup")), "{fx:?}");
    assert_eq!(m.target_calendar(), "Work", "the chip stays where the event went: just remember the last calendar an event was created from");
    m.update(Msg::CalAddOpen, at(90));
    m.update(Msg::CalAddInput("Groceries #ho".into()), at(100));
    let fx = m.update(Msg::CalAddSubmit, at(110));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::CalAdd(d) if d.calendar == "Home" && d.title == "Groceries")), "a hash target wins over the chip: {fx:?}");
    m.update(Msg::CalAddOpen, at(120));
    m.update(Msg::CalAddInput("Dentist #nowhere".into()), at(130));
    let fx = m.update(Msg::CalAddSubmit, at(140));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::CalAdd(d) if d.calendar == "Home")), "a target that names nothing falls back to where the last event went: {fx:?}");
}

#[test]
fn removing_an_account_asks_for_the_file_to_be_rewritten() {
    let mut m = synced(30);
    let fx = m.update(Msg::CalRemove("Fastmail".into()), at(40));
    assert!(runs(&fx).contains(&Action::CalAccountRemove("Fastmail".into())), "{fx:?}");
}

#[test]
fn every_calendar_row_counts_its_own_events_not_the_accounts() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(10));
    m.update(Msg::ToggleCal, at(20));
    let mut work = calendar("Fastmail", "Work");
    work.events = 1;
    let mut home = calendar("Fastmail", "Home");
    home.events = 12;
    let account = caldav::Status { account: "Fastmail".into(), list: vec![work, home], error: None, writable: true };
    m.update(Msg::Caldav(caldav::Remote { accounts: vec![account], syncing: false }), at(30));
    let rows = m.calendar_rows();
    let said = |name: &str| rows.iter().find(|r| r.name == name).map(|r| r.sub.clone()).unwrap_or_default();
    assert_eq!(said("Work"), "Fastmail · 1 event");
    assert_eq!(said("Home"), "Fastmail · 12 events", "two calendars on one account do not both report the account's total");
}

#[test]
fn a_row_sliding_under_a_still_pointer_while_another_row_is_held_shows_no_hover_only_buttons() {
    let mut m = synced(30);
    m.update(Msg::Go(Page::CalSources), at(31));
    assert_eq!(m.calendar_names(), ["Local", "Work", "Home"]);
    let home = crate::presence::id_of("Home");

    m.update(Msg::CalHoverRow(home, true), at(32));
    assert!(m.presences.shown(Key::CalEdit(home)), "hovering a row at rest shows its edit button");
    assert!(m.presences.shown(Key::CalRemove(home)), "and its remove button");

    m.update(Msg::CalGrab(1.5), at(40));
    assert_eq!(m.cal.rows.dragging(), Some("Work".to_string()), "the row under the grab is the one carried, not Home");

    let mut ms = 40;
    for y in [1.4, 1.2, 1.0, 0.8, 0.6, 0.5] {
        ms += 1;
        m.update(Msg::CalCursor(y), at(ms));
        assert!(!m.presences.shown(Key::CalEdit(home)), "at cursor y={y}, Home has slid under the still pointer while Work is held: its edit button must stay off");
        assert!(!m.presences.shown(Key::CalRemove(home)), "at cursor y={y}, nor its remove button");
    }

    ms += 1;
    m.update(Msg::CalDrop, at(ms));
    let mut iters = 0;
    while m.animating() {
        ms += 16;
        m.update(Msg::Tick, at(ms));
        iters += 1;
        assert!(iters < 1000, "the calendar rows never settled");
    }
    assert!(m.presences.shown(Key::CalEdit(home)), "once the reorder has settled, a row the pointer genuinely rests on shows its buttons again");
    assert!(m.presences.shown(Key::CalRemove(home)));
}

fn abandon_mid_drag(leave: impl FnOnce(&mut Model, Instant) -> Vec<Effect>, leave_at: u64) {
    let mut dropped = synced(30);
    dropped.update(Msg::Go(Page::CalSources), at(31));
    let fx_dropped = drag_row(&mut dropped, 1.5, 0.5, 40);
    assert!(runs(&fx_dropped).iter().any(|a| matches!(a, Action::SaveConfig(_))), "a real drop saves the order: {fx_dropped:?}");
    let order_a_real_drop_would_leave = dropped.calendar_names();

    let mut abandoned = synced(30);
    abandoned.update(Msg::Go(Page::CalSources), at(31));
    abandoned.update(Msg::CalGrab(1.5), at(40));
    abandoned.update(Msg::CalCursor(0.5), at(41));
    assert!(abandoned.cal.rows.dragging().is_some(), "the row is still held going into the close");

    let fx = leave(&mut abandoned, at(leave_at));
    assert_eq!(abandoned.cal.rows.dragging(), None, "leaving ends the press that was never let go");
    assert_eq!(abandoned.calendar_names(), order_a_real_drop_would_leave, "the abandoned drag lands exactly where letting go there would have");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SaveConfig(_))), "and the order is saved, the same as a real drop: {fx:?}");

    let mut ms = leave_at;
    let mut iters = 0;
    while abandoned.animating() {
        ms += 16;
        abandoned.update(Msg::Tick, at(ms));
        iters += 1;
        assert!(iters < 1000, "the calendar rows never settled after the abandoned drag");
    }
    abandoned.update(Msg::Go(Page::CalSources), at(ms + 16));
    let mut iters = 0;
    while abandoned.animating() {
        ms += 16;
        abandoned.update(Msg::Tick, at(ms));
        iters += 1;
        assert!(iters < 1000, "the calendar rows never settled on reopening");
    }
    assert_eq!(abandoned.cal.rows.dragging(), None, "reopening the page still holds nothing");
    let names = abandoned.calendar_names();
    for n in &names {
        assert!((abandoned.cal.rows.y(&names, n) - names.iter().position(|x| x == n).unwrap() as f32).abs() < 0.01, "{n} rests exactly at its slot on reopening, nothing is left stuck mid-swap");
    }
}

#[test]
fn closing_the_panel_mid_drag_ends_the_calendar_reorder_the_way_a_drop_would() {
    abandon_mid_drag(|m, now| m.update(Msg::Backdrop, now), 42);
}

#[test]
fn leaving_the_calendars_page_mid_drag_ends_the_calendar_reorder_the_way_a_drop_would() {
    abandon_mid_drag(|m, now| m.update(Msg::Escape, now), 42);
}

#[test]
fn a_change_made_here_asks_the_server_for_its_version_rather_than_waiting_for_the_next_poll() {
    let mut m = synced(40);
    let fx = m.update(Msg::CalChanged(None), at(50));
    assert!(runs(&fx).contains(&Action::LoadEvents(2026, 9)), "the month is read back at once");
    assert!(runs(&fx).contains(&Action::CaldavRefresh(2026, 9)), "and the server is asked again, so a remote write does not sit unseen until the next poll");

    let mut alone = model();
    alone.update(Msg::Start, at(0));
    alone.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 11 }), ..Default::default() }), at(10));
    alone.update(Msg::ToggleCal, at(20));
    let fx = alone.update(Msg::CalChanged(None), at(30));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::CaldavRefresh(..))), "with no account there is no server to ask");
}
