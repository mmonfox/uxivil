use super::super::*;
use super::support::*;
use super::super::radios::window_due;
use uxivil_core::clock;

fn scheduled(from: u64, until: u64, night: bool) -> Model {
    let config = uxivil_core::config::Config { night_from: from, night_until: until, ..Default::default() };
    let mut m = Model::new(Features { config, night, ..Features::default() }, at(0));
    m.update(Msg::Start, at(0));
    m
}

fn clock_at(m: &mut Model, hour: u32, minute: u32, ms: u64) -> Vec<Action> {
    runs(&m.update(Msg::Clock(clock::Clock { minute: Some(hour * 60 + minute), ..Default::default() }), at(ms)))
}

#[test]
fn a_night_window_may_run_past_midnight_or_stay_inside_one_day() {
    assert_eq!(window_due(21, 6, 20 * 60 + 59), Some(false));
    assert_eq!(window_due(21, 6, 21 * 60), Some(true));
    assert_eq!(window_due(21, 6, 0), Some(true));
    assert_eq!(window_due(21, 6, 5 * 60 + 59), Some(true));
    assert_eq!(window_due(21, 6, 6 * 60), Some(false));
    assert_eq!(window_due(1, 5, 3 * 60), Some(true), "a window after midnight");
    assert_eq!(window_due(1, 5, 23 * 60), Some(false));
    assert_eq!(window_due(7, 7, 7 * 60), Some(false), "a window that ends where it starts is empty");
    assert_eq!(window_due(0, 6, 0), Some(true), "midnight is an hour like any other");
    assert_eq!(window_due(HOUR_NEVER, 6, 23 * 60), None, "no schedule says nothing");
}

#[test]
fn the_schedule_turns_night_light_on_and_off_at_its_edges_only() {
    let mut m = scheduled(21, 6, true);
    assert!(!clock_at(&mut m, 20, 59, 10).contains(&Action::SetNight(true)));
    assert!(clock_at(&mut m, 21, 0, 20).contains(&Action::SetNight(true)));
    assert!(m.radios.night);
    m.update(Msg::SetNight(false), at(30));
    assert!(clock_at(&mut m, 22, 0, 40).is_empty(), "turned off by hand inside the window, it stays off until the next edge");
    assert!(!m.radios.night);
    assert!(clock_at(&mut m, 6, 0, 50).is_empty(), "already off at the end");
    m.update(Msg::SetNight(true), at(60));
    assert!(clock_at(&mut m, 12, 0, 70).is_empty(), "turned on by hand in the day, it stays on until the next edge");
    assert!(clock_at(&mut m, 21, 0, 80).is_empty(), "already on at the start");
    assert!(clock_at(&mut m, 6, 0, 90).contains(&Action::SetNight(false)));
    assert!(!m.radios.night);
}

#[test]
fn a_shell_started_inside_the_window_starts_with_night_light_on() {
    let mut m = scheduled(21, 6, true);
    assert!(clock_at(&mut m, 23, 30, 10).contains(&Action::SetNight(true)));
}

#[test]
fn choosing_a_start_applies_the_schedule_at_once_and_never_leaves_it_as_it_was() {
    let mut m = scheduled(HOUR_NEVER, 7, true);
    assert!(clock_at(&mut m, 19, 30, 10).is_empty(), "no schedule touches nothing");
    assert_eq!(Knob::NightFrom.shown(Knob::NightFrom.get(&m.settings.cfg)), "Never");
    let fx = runs(&m.update(Msg::SettingsStep(Knob::NightFrom, 1), at(20)));
    assert_eq!(m.settings.cfg.night_from, 18, "one press from Never lands in the evening, not at one in the morning");
    assert_eq!(Knob::NightFrom.shown(Knob::NightFrom.get(&m.settings.cfg)), "18:00");
    assert!(fx.contains(&Action::SetNight(true)), "19:30 is inside 18:00 to 07:00");
    m.update(Msg::SettingsStep(Knob::NightFrom, -1), at(30));
    assert_eq!(m.settings.cfg.night_from, HOUR_NEVER);
    assert!(m.radios.night, "switching the schedule off leaves the light as it is");
}

#[test]
fn the_start_stepper_walks_every_hour_once_from_the_evening() {
    let mut cfg = uxivil_core::config::Config { night_from: HOUR_NEVER, ..Default::default() };
    let mut seen = Vec::new();
    for _ in 0..30 {
        let v = Knob::NightFrom.get(&cfg);
        let (_, hi) = Knob::NightFrom.bounds();
        if v == hi {
            break;
        }
        let mut m = Model::new(Features { config: cfg.clone(), ..Features::default() }, at(0));
        m.update(Msg::SettingsStep(Knob::NightFrom, 1), at(1));
        cfg = m.settings.cfg.clone();
        seen.push(cfg.night_from);
    }
    let mut hours = seen.clone();
    hours.sort();
    assert_eq!(hours, (0..24).collect::<Vec<u64>>(), "{seen:?}");
    assert_eq!(seen[0], 18);
}

#[test]
fn a_machine_without_night_light_ignores_the_schedule() {
    let mut m = scheduled(21, 6, false);
    assert!(clock_at(&mut m, 22, 0, 10).is_empty());
    assert!(!m.radios.night);
}

fn quiet(from: u64, until: u64) -> Model {
    let config = uxivil_core::config::Config { quiet_from: from, quiet_until: until, ..Default::default() };
    let mut m = Model::new(Features { config, ..Features::default() }, at(0));
    m.update(Msg::Start, at(0));
    m
}

#[test]
fn quiet_hours_pause_notifications_on_the_same_edges_as_night_light() {
    let mut m = quiet(23, 8);
    assert!(clock_at(&mut m, 22, 59, 10).is_empty());
    assert!(clock_at(&mut m, 23, 0, 20).contains(&Action::SetDnd(true)));
    assert!(m.notif.paused);
    m.update(Msg::SetDnd(false), at(30));
    assert!(clock_at(&mut m, 2, 0, 40).is_empty(), "let through by hand, the night stays loud until the next edge");
    assert!(clock_at(&mut m, 8, 0, 50).is_empty(), "already loud at the end");
    assert!(clock_at(&mut m, 23, 0, 60).contains(&Action::SetDnd(true)));
    assert!(clock_at(&mut m, 8, 0, 70).contains(&Action::SetDnd(false)));
    assert!(!m.notif.paused);
}

#[test]
fn every_schedule_starts_in_the_evening_and_reads_never_when_off() {
    for (from, until) in [(Knob::NightFrom, Knob::NightUntil), (Knob::QuietFrom, Knob::QuietUntil)] {
        let mut m = quiet(HOUR_NEVER, 7);
        m.settings.cfg.night_from = HOUR_NEVER;
        assert_eq!(from.shown(from.get(&m.settings.cfg)), "Never");
        m.update(Msg::SettingsStep(from, 1), at(10));
        assert_eq!(from.shown(from.get(&m.settings.cfg)), "18:00", "{from:?}");
        m.update(Msg::SettingsStep(until, 1), at(20));
        assert_eq!(until.shown(until.get(&m.settings.cfg)), "08:00", "{until:?}");
        m.update(Msg::SettingsStep(from, -1), at(30));
        assert_eq!(from.shown(from.get(&m.settings.cfg)), "Never");
    }
}
