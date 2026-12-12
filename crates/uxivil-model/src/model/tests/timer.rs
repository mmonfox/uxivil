use super::support::*;
use super::super::*;

fn secs(input: &str) -> Option<u64> {
    timer_spec(input).map(|(_, d)| d.as_secs())
}

fn named(input: &str) -> Option<String> {
    timer_spec(input).map(|(n, _)| n)
}

#[test]
fn progress_advances_with_wall_time() {
    let mut m = model();
    m.update(Msg::TimerPreset(1), at(0));
    assert!(m.timer.armed());
    settle(&mut m, 10_000);
    let p = m.timer_progress();
    assert!((p - 1.0 / 6.0).abs() < 0.01, "progress was {p}");
    assert_eq!(m.timer_text(), "0:50");
}

#[test]
fn a_duration_is_written_the_way_it_is_said_and_a_name_is_whatever_is_left() {
    assert_eq!(secs("25"), Some(25 * 60), "a bare number is minutes, the way a preset is");
    assert_eq!(secs("25m"), Some(25 * 60));
    assert_eq!(secs("25 min"), Some(25 * 60), "the unit may stand as its own word");
    assert_eq!(secs("25 minutes"), Some(25 * 60));
    assert_eq!(secs("90s"), Some(90));
    assert_eq!(secs("2h"), Some(2 * 3600));
    assert_eq!(secs("1h30"), Some(90 * 60), "a trailing number carries on in the next unit down");
    assert_eq!(secs("1h30m"), Some(90 * 60));
    assert_eq!(secs("1h 30m 15s"), Some(90 * 60 + 15));
    assert_eq!(secs("1:30"), Some(90), "a clock reads the way the countdown is drawn: minutes and seconds");
    assert_eq!(secs("1:30:00"), Some(90 * 60));
    assert_eq!(named("tea 10"), Some("tea".to_string()));
    assert_eq!(named("10 tea"), Some("tea".to_string()), "the name may come either side of the time");
    assert_eq!(named("bread in the oven 45 min"), Some("bread in the oven".to_string()));
    assert_eq!(named("25"), Some(String::new()), "a name is never required");
    assert_eq!(secs("tea"), None, "a duration is, so a name on its own starts nothing");
    assert_eq!(secs(""), None);
    assert_eq!(secs("0"), None);
    assert_eq!(secs("0m 0s"), None);
    assert_eq!(secs("25 h"), None, "over a day is out of range, never quietly clamped");
    assert_eq!(secs("999999999999999999999"), None, "and neither is a number that cannot be one");
}

#[test]
fn several_timers_run_at_once_and_each_one_ends_on_its_own() {
    let mut m = model();
    m.update(Msg::TimerDraft("tea 1".into()), at(0));
    m.update(Msg::TimerSubmit, at(0));
    m.update(Msg::TimerPreset(5), at(0));
    assert_eq!(m.timer_rows().len(), 2, "both are running");
    assert_eq!(m.timer.draft, "", "a started timer clears the field it came from");
    assert_eq!(m.timer_text(), "1:00", "the island shows the one that ends first");

    let fx = m.update(Msg::Tick, at(60_000));
    assert_eq!(runs(&fx), vec![Action::Notify("tea done".into(), String::new())], "the one that ended says its own name");
    assert_eq!(m.timer_rows().len(), 1, "and only it leaves");
    assert!(m.timer.armed(), "the other one is still going");
    assert_eq!(m.timer_text(), "4:00");

    let fx = m.update(Msg::Tick, at(300_000));
    assert_eq!(runs(&fx), vec![Action::Notify("Timer done".into(), String::new())], "one with no name is just a timer");
    assert!(!m.timer.armed());
    assert!(!m.tile_state(Tile::Timer));
}

#[test]
fn a_preset_takes_the_name_in_the_field_and_needs_nothing_else() {
    let mut m = model();
    m.update(Msg::TimerDraft("pasta".into()), at(0));
    m.update(Msg::TimerSubmit, at(0));
    assert!(!m.timer.armed(), "a name with no duration starts nothing");
    assert_eq!(m.timer.draft, "pasta", "and the field keeps what was typed");
    m.update(Msg::TimerPreset(10), at(0));
    assert_eq!(m.timer_rows().first().map(|r| r.label()), Some("pasta".to_string()), "a preset borrows the name");
    m.update(Msg::TimerPreset(25), at(0));
    assert_eq!(m.timer_rows().last().map(|r| r.label()), Some("25min".to_string()), "and a preset with nothing typed names itself after its length");
}

#[test]
fn pausing_one_timer_leaves_its_neighbours_running() {
    let mut m = model();
    m.update(Msg::TimerPreset(10), at(0));
    m.update(Msg::TimerPreset(20), at(0));
    let (first, second) = (m.timer_rows()[0].id, m.timer_rows()[1].id);
    m.update(Msg::Tick, at(120_000));
    m.update(Msg::TimerToggle(first), at(120_000));
    assert!(!m.timer.get(first).expect("the first").running());
    assert!(m.timer.get(second).expect("the second").running(), "its neighbour never stopped");
    m.update(Msg::Tick, at(300_000));
    assert_eq!(clock_text(m.timer.get(first).expect("the first").left), "8:00", "a paused timer does not move while the shell ticks on");
    assert_eq!(clock_text(m.timer.get(second).expect("the second").left), "15:00");
    m.update(Msg::TimerToggle(first), at(300_000));
    assert_eq!(clock_text(m.timer.get(first).expect("the first").remaining(at(360_000))), "7:00");
}

#[test]
fn cancelling_takes_one_timer_or_every_one() {
    let mut m = model();
    m.update(Msg::TimerPreset(5), at(0));
    m.update(Msg::TimerPreset(10), at(0));
    let first = m.timer_rows()[0].id;
    m.update(Msg::TimerCancel(first), at(1000));
    assert_eq!(m.timer_rows().len(), 1, "one row leaves");
    assert!(m.timer.armed());
    m.update(Msg::TimerCancel(first), at(1000));
    assert_eq!(m.timer_rows().len(), 1, "cancelling a timer that is already gone is not an error");
    m.update(Msg::TimerPreset(25), at(1000));
    m.update(Msg::TimerCancelAll, at(2000));
    assert!(m.timer_rows().is_empty());
    assert!(!m.timer.armed());
    m.update(Msg::TimerCancelAll, at(3000));
    assert!(m.timer_rows().is_empty(), "and with nothing left it is still not an error");
}

#[test]
fn the_socket_starts_a_named_timer_and_cancels_every_one() {
    let mut m = model();
    m.update(Msg::Ipc(Command::Timer(Some("tea 10".into()))), at(1));
    assert_eq!(m.timer_rows().first().map(|r| r.label()), Some("tea".to_string()));
    m.update(Msg::Ipc(Command::Timer(Some("5".into()))), at(1));
    assert_eq!(m.timer_rows().len(), 2);
    m.update(Msg::Ipc(Command::Timer(None)), at(2));
    assert!(m.timer_rows().is_empty());
}

#[test]
fn a_countdown_reads_as_a_clock_at_every_length() {
    assert_eq!(clock_text(Duration::from_secs(0)), "0:00");
    assert_eq!(clock_text(Duration::from_secs(59)), "0:59");
    assert_eq!(clock_text(Duration::from_secs(60)), "1:00");
    assert_eq!(clock_text(Duration::from_secs(25 * 60)), "25:00");
    assert_eq!(clock_text(Duration::from_secs(59 * 60 + 59)), "59:59", "the last minute under an hour still reads as minutes");
    assert_eq!(clock_text(Duration::from_secs(3600)), "1:00:00", "an hour grows an hours field instead of counting past 60 minutes");
    assert_eq!(clock_text(Duration::from_secs(90 * 60)), "1:30:00");
    assert_eq!(clock_text(Duration::from_secs(3600 + 65)), "1:01:05", "and every field below it is padded");
    assert_eq!(clock_text(Duration::from_secs(MAX_SECS)), "24:00:00");
}
