use super::{ord, Event, Every, Repeat};
use crate::calendar::{add_days, days_in_month, weekday, Ymd};
use crate::clock::East;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone)]
struct Rule {
    freq: Freq,
    interval: u32,
    count: Option<u32>,
    until: Option<Ymd>,
    weekdays: Vec<(i32, u32)>,
    months: Vec<u32>,
    month_days: Vec<i32>,
}

fn weekday_of(name: &str) -> Option<(i32, u32)> {
    let name = name.trim().to_ascii_uppercase();
    let at = name.char_indices().rev().take(2).map(|(i, _)| i).last()?;
    let (ordinal, day) = name.split_at(at);
    let day = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| *d == day)? as u32;
    Some((ordinal.parse().unwrap_or(0), day))
}

fn weekday_in(month: Ymd, ordinal: i32, day: u32) -> Option<Ymd> {
    let first = Ymd { day: 1, ..month };
    let lead = (7 + day - weekday(first.year, first.month, 1)) % 7;
    let last = days_in_month(month.year, month.month);
    let all: Vec<u32> = (0..).map(|n| 1 + lead + n * 7).take_while(|d| *d <= last).collect();
    let at = match ordinal {
        0 => return None,
        n if n > 0 => all.get(n as usize - 1),
        n => all.iter().rev().nth((-n) as usize - 1),
    }?;
    Some(Ymd { day: *at, ..month })
}

fn weekdays_in(month: Ymd, ordinal: i32, day: u32) -> Vec<Ymd> {
    match ordinal {
        0 => (1..=5).filter_map(|n| weekday_in(month, n, day)).collect(),
        n => weekday_in(month, n, day).into_iter().collect(),
    }
}

const INTERVAL_MAX: u32 = 10_000;
const STEPS_MAX: u32 = 1000;
const MINUTES_A_DAY: i32 = 24 * 60;
const LEAD_MAX: u32 = 366 * 24 * 60;

fn month_ahead(d: Ymd, n: u32) -> Ymd {
    let total = (d.month - 1) + n;
    Ymd { year: d.year + (total / 12) as i32, month: total % 12 + 1, day: 1 }
}

fn days_in(month: Ymd, rule: &Rule, plain: u32) -> Vec<Ymd> {
    if !rule.weekdays.is_empty() {
        return rule.weekdays.iter().flat_map(|(ordinal, day)| weekdays_in(month, *ordinal, *day)).collect();
    }
    let last = days_in_month(month.year, month.month) as i32;
    if !rule.month_days.is_empty() {
        return rule.month_days.iter().map(|d| if *d > 0 { *d } else { last + 1 + *d }).filter(|d| (1..=last).contains(d)).map(|d| Ymd { day: d as u32, ..month }).collect();
    }
    (plain as i32 <= last).then_some(Ymd { day: plain, ..month }).into_iter().collect()
}

pub(super) fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match line.strip_prefix([' ', '\t']) {
            Some(rest) => {
                if let Some(last) = out.last_mut() {
                    last.push_str(rest);
                }
            }
            None => out.push(line.to_string()),
        }
    }
    out
}

pub(super) fn date_of(value: &str, east: &East) -> Option<(Ymd, Option<u32>)> {
    let v = value.trim();
    let digits: String = v.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() < 8 {
        return None;
    }
    let day = Ymd {
        year: digits[0..4].parse().ok()?,
        month: digits[4..6].parse().ok()?,
        day: digits[6..8].parse().ok()?,
    };
    if day.month == 0 || day.month > 12 || day.day == 0 || day.day > days_in_month(day.year, day.month) {
        return None;
    }
    let minute = v.split_once('T').and_then(|(_, t)| {
        let d: String = t.chars().take_while(char::is_ascii_digit).collect();
        (d.len() >= 4).then(|| d[0..2].parse::<u32>().ok().zip(d[2..4].parse::<u32>().ok()))?
    })
    .filter(|(h, m)| *h < 24 && *m < 60)
    .map(|(h, m)| h * 60 + m);
    match minute.filter(|_| v.ends_with('Z') || v.ends_with('z')) {
        Some(utc) => Some(here(day, utc as i32 + east.at_utc(day, utc))),
        None => Some((day, minute)),
    }
}

fn here(day: Ymd, minute: i32) -> (Ymd, Option<u32>) {
    (add_days(day, minute.div_euclid(MINUTES_A_DAY)), Some(minute.rem_euclid(MINUTES_A_DAY) as u32))
}

fn rule_of(value: &str, east: &East) -> Option<Rule> {
    let mut freq = None;
    let mut interval = 1;
    let mut count = None;
    let mut until = None;
    let mut weekdays: Vec<(i32, u32)> = Vec::new();
    let mut months: Vec<u32> = Vec::new();
    let mut month_days: Vec<i32> = Vec::new();
    for part in value.split(';') {
        let Some((k, v)) = part.split_once('=') else { continue };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => {
                freq = match v.trim().to_ascii_uppercase().as_str() {
                    "DAILY" => Some(Freq::Daily),
                    "WEEKLY" => Some(Freq::Weekly),
                    "MONTHLY" => Some(Freq::Monthly),
                    "YEARLY" => Some(Freq::Yearly),
                    _ => None,
                }
            }
            "INTERVAL" => interval = v.trim().parse().unwrap_or(1).clamp(1, INTERVAL_MAX),
            "COUNT" => count = v.trim().parse().ok(),
            "UNTIL" => until = date_of(v, east).map(|(d, _)| d),
            "BYDAY" => weekdays = v.split(",").filter_map(weekday_of).collect(),
            "BYMONTH" => months = v.split(",").filter_map(|m| m.trim().parse().ok()).filter(|m| (1..=12).contains(m)).collect(),
            "BYMONTHDAY" => month_days = v.split(",").filter_map(|d| d.trim().parse().ok()).filter(|d: &i32| *d != 0 && d.abs() <= 31).collect(),
            _ => {}
        }
    }
    weekdays.sort_unstable();
    weekdays.dedup();
    Some(Rule { freq: freq?, interval, count, until, weekdays, months, month_days })
}

fn occurrences(start: Ymd, rule: &Option<Rule>, from: Ymd, to: Ymd) -> Vec<Ymd> {
    let (lo, hi) = (ord(from), ord(to));
    let Some(rule) = rule else {
        return if ord(start) >= lo && ord(start) <= hi { vec![start] } else { Default::default() };
    };
    let mut out = Vec::new();
    let mut kept = 0;
    'steps: for step in 0..STEPS_MAX {
        let dates = nth(start, rule, step);
        if dates.first().is_some_and(|d| ord(*d) > hi) {
            break;
        }
        for at in dates {
            if rule.until.is_some_and(|u| ord(at) > ord(u)) || rule.count.is_some_and(|c| kept >= c) {
                break 'steps;
            }
            if ord(at) > hi {
                continue;
            }
            kept += 1;
            if ord(at) >= lo {
                out.push(at);
            }
        }
    }
    out
}

const SPAN_MAX: i64 = 366;

fn all_day_span(minute: Option<u32>, start: Ymd, stop: Option<Ymd>, lasting: Option<u32>) -> u32 {
    if minute.is_some() {
        return 1;
    }
    if let Some(stop) = stop {
        return (ord(stop) - ord(start)).clamp(1, SPAN_MAX) as u32;
    }
    lasting.map(|m| (m / (24 * 60)).clamp(1, SPAN_MAX as u32)).unwrap_or(1)
}

fn nth(start: Ymd, rule: &Rule, step: u32) -> Vec<Ymd> {
    let every = rule.interval * step;
    let mut out = match rule.freq {
        Freq::Daily => vec![add_days(start, every as i32)],
        Freq::Weekly if rule.weekdays.is_empty() => vec![add_days(start, (every * 7) as i32)],
        Freq::Weekly => {
            let monday = add_days(start, -(weekday(start.year, start.month, start.day) as i32) + (every * 7) as i32);
            rule.weekdays.iter().map(|(_, day)| add_days(monday, *day as i32)).collect()
        }
        Freq::Monthly => days_in(month_ahead(start, every), rule, start.day),
        Freq::Yearly => {
            let year = start.year + every as i32;
            let months = if rule.months.is_empty() { vec![start.month] } else { rule.months.clone() };
            months.iter().flat_map(|m| days_in(Ymd { year, month: *m, day: 1 }, rule, start.day)).collect()
        }
    };
    out.retain(|at| ord(*at) >= ord(start));
    out.sort_by_key(|at| ord(*at));
    out.dedup();
    out
}

fn minutes_of(digits: &str, each: u32) -> u32 {
    digits.parse::<u32>().unwrap_or(0).saturating_mul(each)
}

pub fn duration_minutes(value: &str) -> Option<u32> {
    let v = value.trim().to_ascii_uppercase();
    let body = v.strip_prefix('P')?;
    let (days, rest) = match body.split_once('T') {
        Some((d, t)) => (d, t),
        None => (body, ""),
    };
    let mut total = 0u32;
    let mut digits = String::new();
    let mut said = false;
    for (part, units) in [(days, [('D', 24 * 60), ('W', 7 * 24 * 60)].as_slice()), (rest, [('H', 60), ('M', 1), ('S', 0)].as_slice())] {
        for c in part.chars() {
            if c.is_ascii_digit() {
                digits.push(c);
                continue;
            }
            if let Some((_, each)) = units.iter().find(|(name, _)| *name == c) {
                total = total.saturating_add(minutes_of(&digits, *each));
                said = true;
            }
            digits.clear();
        }
    }
    said.then_some(total)
}

pub fn trigger_minutes(value: &str) -> Option<u32> {
    let v = value.trim();
    let before = v.strip_prefix('-')?;
    Some(duration_minutes(before).unwrap_or(0).min(LEAD_MAX))
}

pub fn parse(text: &str, from: Ymd, to: Ymd) -> Vec<Event> {
    parse_in(text, from, to, &crate::clock::east())
}

fn told(rule: Option<&Rule>, moved: bool) -> Repeat {
    let Some(rule) = rule else { return if moved { Repeat::Other } else { Repeat::Never } };
    let plain = rule.count.is_none() && rule.until.is_none() && rule.weekdays.is_empty() && rule.months.is_empty() && rule.month_days.is_empty();
    let every = match rule.freq {
        Freq::Daily => Every::Day,
        Freq::Weekly => Every::Week,
        Freq::Monthly => Every::Month,
        Freq::Yearly => Every::Year,
    };
    match plain {
        true => Repeat::Every(every, rule.interval),
        false => Repeat::Other,
    }
}

fn field(line: &str) -> Option<(String, &str)> {
    let (name, value) = line.split_once(':')?;
    Some((name.split(';').next().unwrap_or("").trim().to_ascii_uppercase(), value))
}

fn moved_occurrences(lines: &[String], east: &East) -> Vec<(String, Ymd)> {
    let mut out = Vec::new();
    let (mut uid, mut replaces) = (String::new(), None);
    for line in lines {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("BEGIN:VEVENT") {
            uid.clear();
            replaces = None;
            continue;
        }
        if upper.starts_with("END:VEVENT") {
            if let Some(day) = replaces.take() {
                out.push((std::mem::take(&mut uid), day));
            }
            continue;
        }
        match field(line) {
            Some((key, value)) if key == "UID" => uid = value.trim().to_string(),
            Some((key, value)) if key == "RECURRENCE-ID" => replaces = date_of(value, east).map(|(d, _)| d),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
pub(crate) fn parse_east(text: &str, from: Ymd, to: Ymd, east: i32) -> Vec<Event> {
    parse_in(text, from, to, &East::Fixed(east))
}

pub fn parse_in(text: &str, from: Ymd, to: Ymd, east: &East) -> Vec<Event> {
    let lines = unfold(text);
    let moved = moved_occurrences(&lines, east);
    let mut out = Vec::new();
    let mut inside = false;
    let mut alarm = false;
    let mut start: Option<(Ymd, Option<u32>)> = None;
    let mut end: Option<u32> = None;
    let mut last: Option<Ymd> = None;
    let mut lasting: Option<u32> = None;
    let mut called_off = false;
    let mut summary = String::new();
    let mut uid = String::new();
    let mut lead = None;
    let mut rule = None;
    let mut calendar = String::new();
    let mut href = None;
    let mut skip: Vec<Ymd> = Vec::new();
    let mut replaces: Option<Ymd> = None;
    for line in &lines {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("BEGIN:VEVENT") {
            inside = true;
            start = None;
            end = None;
            last = None;
            lasting = None;
            called_off = false;
            summary.clear();
            uid.clear();
            lead = None;
            rule = None;
            calendar.clear();
            href = None;
            skip.clear();
            replaces = None;
            continue;
        }
        if upper.starts_with("END:VEVENT") {
            if let Some((day, minute)) = start.take().filter(|_| !called_off) {
                let title = if summary.is_empty() { "Busy".to_string() } else { summary.clone() };
                let days = all_day_span(minute, day, last.take(), lasting);
                let end = end.or_else(|| Some((minute? + lasting?) % MINUTES_A_DAY as u32));
                for d in occurrences(day, &rule, add_days(from, 1 - days as i32), to) {
                    if skip.contains(&d) || (replaces.is_none() && moved.iter().any(|(u, at)| *u == uid && *at == d)) {
                        continue;
                    }
                    for k in 0..days {
                        let on = add_days(d, k as i32);
                        if ord(on) > ord(to) {
                            break;
                        }
                        if ord(on) < ord(from) {
                            continue;
                        }
                        let repeat = told(rule.as_ref(), replaces.is_some());
                        out.push(Event { day: on, minute, end, summary: title.clone(), uid: uid.clone(), lead, calendar: calendar.clone(), local: false, href: href.clone(), repeat });
                    }
                }
            }
            inside = false;
            continue;
        }
        if !inside {
            continue;
        }
        if upper.starts_with("BEGIN:VALARM") {
            alarm = true;
            continue;
        }
        if upper.starts_with("END:VALARM") {
            alarm = false;
            continue;
        }
        let Some((key, value)) = field(line) else { continue };
        match key.as_str() {
            "TRIGGER" if alarm => lead = lead.or_else(|| trigger_minutes(value)),
            _ if alarm => {}
            "DTSTART" => start = date_of(value, east),
            "DTEND" => {
                let stop = date_of(value, east);
                end = stop.and_then(|(_, m)| m);
                last = stop.map(|(d, _)| d);
            }
            "UID" => uid = value.trim().to_string(),
            "EXDATE" => skip.extend(value.split(',').filter_map(|one| date_of(one, east).map(|(d, _)| d))),
            "DURATION" => lasting = duration_minutes(value),
            "STATUS" => called_off = value.trim().eq_ignore_ascii_case("CANCELLED"),
            "RECURRENCE-ID" => replaces = date_of(value, east).map(|(d, _)| d),
            "SUMMARY" => summary = value.replace("\\,", ",").replace("\\n", " ").trim().to_string(),
            "RRULE" => rule = rule_of(value, east),
            super::stamp::CALENDAR => calendar = value.trim().to_string(),
            super::stamp::HREF => href = Some(value.trim().to_string()).filter(|h: &String| !h.is_empty()),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(year: i32, month: u32, day: u32) -> Ymd {
        Ymd { year, month, day }
    }

    #[test]
    fn a_timed_event_keeps_its_day_and_minute() {
        let ics = "BEGIN:VEVENT\r\nDTSTART;TZID=Europe/Helsinki:20260907T133000\r\nSUMMARY:Stand up\r\nEND:VEVENT\r\n";
        let got = parse(ics, ymd(2026, 9, 1), ymd(2026, 9, 30));
        assert_eq!(got, vec![Event { day: ymd(2026, 9, 7), minute: Some(13 * 60 + 30), summary: "Stand up".into(), ..Default::default() }]);
    }

    #[test]
    fn a_time_written_in_utc_is_shown_in_the_hour_it_happens_here() {
        let ics = "BEGIN:VEVENT\r\nDTSTART:20260907T133000Z\r\nDTEND:20260907T143000Z\r\nSUMMARY:Stand up\r\nEND:VEVENT\r\n";
        let got = parse_east(ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 3 * 60);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].minute, Some(16 * 60 + 30), "13:30 UTC is 16:30 three hours east of it");
        assert_eq!(got[0].end, Some(17 * 60 + 30));
        assert_eq!(got[0].day, ymd(2026, 9, 7));
        let floating = parse_east("BEGIN:VEVENT\r\nDTSTART;TZID=Europe/Helsinki:20260907T133000\r\nSUMMARY:Stand up\r\nEND:VEVENT\r\n", ymd(2026, 9, 1), ymd(2026, 9, 30), 3 * 60);
        assert_eq!(floating[0].minute, Some(13 * 60 + 30), "a time already written in the local zone is left where it is");
    }

    #[test]
    fn an_evening_on_the_far_side_of_a_clock_change_is_read_with_that_days_offset() {
        let Some(bytes) = crate::zone::zone_file("Europe/Helsinki") else { return };
        let zone = East::Zone(crate::zone::read(&bytes).expect("a zone file reads"));
        let november = "BEGIN:VEVENT\r\nDTSTART:20261101T220000Z\r\nSUMMARY:Call\r\nEND:VEVENT\r\n";
        let got = parse_in(november, ymd(2026, 11, 1), ymd(2026, 11, 30), &zone);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].day, got[0].minute), (ymd(2026, 11, 2), Some(0)), "two hours east in November");
        let summer = "BEGIN:VEVENT\r\nDTSTART:20260901T220000Z\r\nSUMMARY:Call\r\nEND:VEVENT\r\n";
        let then = parse_in(summer, ymd(2026, 9, 1), ymd(2026, 9, 30), &zone);
        assert_eq!((then[0].day, then[0].minute), (ymd(2026, 9, 2), Some(60)), "and three in September");
        let one_offset = parse_east(november, ymd(2026, 11, 1), ymd(2026, 11, 30), 3 * 60);
        assert_eq!(one_offset[0].minute, Some(60), "which is what September's offset would have made of it");
    }

    #[test]
    fn a_utc_time_late_enough_in_the_day_belongs_to_tomorrow() {
        let ics = "BEGIN:VEVENT\r\nDTSTART:20260907T230000Z\r\nSUMMARY:Launch\r\nEND:VEVENT\r\n";
        let got = parse_east(ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 3 * 60);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].day, ymd(2026, 9, 8), "23:00 UTC is two in the morning here, on the next day");
        assert_eq!(got[0].minute, Some(2 * 60));
        let west = parse_east("BEGIN:VEVENT\r\nDTSTART:20260907T010000Z\r\nSUMMARY:Call\r\nEND:VEVENT\r\n", ymd(2026, 9, 1), ymd(2026, 9, 30), -5 * 60);
        assert_eq!(west[0].day, ymd(2026, 9, 6), "and west of it, an hour past midnight is the evening before");
        assert_eq!(west[0].minute, Some(20 * 60));
    }

    #[test]
    fn an_all_day_event_lasting_several_days_is_on_every_one_of_them() {
        let ics = "BEGIN:VEVENT\nDTSTART;VALUE=DATE:20260907\nDTEND;VALUE=DATE:20260910\nSUMMARY:Away\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 8, 9], "DTEND is the morning it ends, so the 10th is not one of its days");

        let over = "BEGIN:VEVENT\nDTSTART;VALUE=DATE:20260829\nDTEND;VALUE=DATE:20260903\nSUMMARY:Holiday\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(over, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![1, 2], "one that began before the month still fills its first days");

        let timed = "BEGIN:VEVENT\nDTSTART:20260907T230000\nDTEND:20260908T010000\nSUMMARY:Night shift\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(timed, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7], "a timed event keeps the one day it starts on, whatever hour it ends");
    }

    #[test]
    fn an_all_day_event_has_no_minute_and_folded_lines_join() {
        let ics = "BEGIN:VEVENT\nDTSTART;VALUE=DATE:20260903\nSUMMARY:Long\n  name\nEND:VEVENT\n";
        let got = parse(ics, ymd(2026, 9, 1), ymd(2026, 9, 30));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].minute, None);
        assert_eq!(got[0].summary, "Long name");
    }

    #[test]
    fn a_weekly_rule_repeats_inside_the_window_and_stops_at_until() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260901T090000\nSUMMARY:Gym\nRRULE:FREQ=WEEKLY;INTERVAL=1;UNTIL=20260916\nEND:VEVENT\n";
        let days: Vec<u32> = parse(ics, ymd(2026, 9, 1), ymd(2026, 9, 30)).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![1, 8, 15]);
    }

    #[test]
    fn a_monthly_rule_can_name_a_weekday_by_its_place_in_the_month() {
        let second_friday = "BEGIN:VEVENT\nDTSTART:20260911T180000\nSUMMARY:Board\nRRULE:FREQ=MONTHLY;BYDAY=2FR\nEND:VEVENT\n";
        let on = |ics: &str, m: u32| parse_east(ics, ymd(2026, m, 1), ymd(2026, m, days_in_month(2026, m)), 0).into_iter().map(|e| e.day.day).collect::<Vec<_>>();
        assert_eq!(on(second_friday, 9), vec![11]);
        assert_eq!(on(second_friday, 10), vec![9], "the second Friday of October");
        assert_eq!(on(second_friday, 11), vec![13]);

        let last_sunday = "BEGIN:VEVENT\nDTSTART:20260927T100000\nSUMMARY:Call home\nRRULE:FREQ=MONTHLY;BYDAY=-1SU\nEND:VEVENT\n";
        assert_eq!(on(last_sunday, 9), vec![27]);
        assert_eq!(on(last_sunday, 10), vec![25], "counting back from the end of the month");
        assert_eq!(on(last_sunday, 11), vec![29]);

        let every_tuesday = "BEGIN:VEVENT\nDTSTART:20260901T090000\nSUMMARY:Bins\nRRULE:FREQ=MONTHLY;BYDAY=TU\nEND:VEVENT\n";
        assert_eq!(on(every_tuesday, 9), vec![1, 8, 15, 22, 29], "no number in front means every one of them in the month");
    }

    #[test]
    fn a_monthly_rule_can_name_the_days_of_the_month_it_falls_on() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260901\nSUMMARY:Rent\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,15,-1\nEND:VEVENT\n";
        let on = |m: u32| parse_east(ics, ymd(2026, m, 1), ymd(2026, m, days_in_month(2026, m)), 0).into_iter().map(|e| e.day.day).collect::<Vec<_>>();
        assert_eq!(on(9), vec![1, 15, 30], "-1 is the last day of the month, whatever that month is");
        assert_eq!(on(10), vec![1, 15, 31]);
        assert_eq!(on(2), Vec::<u32>::new(), "and February 2026 is behind the start of the series");
    }

    #[test]
    fn a_yearly_rule_can_name_the_month_it_falls_in() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260329T030000\nSUMMARY:Clocks forward\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\nEND:VEVENT\n";
        let on = |y: i32| parse_east(ics, ymd(y, 3, 1), ymd(y, 3, 31), 0).into_iter().map(|e| e.day.day).collect::<Vec<_>>();
        assert_eq!(on(2026), vec![29], "the last Sunday in March 2026");
        assert_eq!(on(2027), vec![28]);
        assert_eq!(on(2028), vec![26]);
    }

    #[test]
    fn an_event_that_says_how_long_it_lasts_ends_when_it_says() {
        let timed = "BEGIN:VEVENT\nDTSTART:20260907T090000\nDURATION:PT1H30M\nSUMMARY:Review\nEND:VEVENT\n";
        let got = parse_east(timed, ymd(2026, 9, 1), ymd(2026, 9, 30), 0);
        assert_eq!(got[0].minute, Some(9 * 60));
        assert_eq!(got[0].end, Some(10 * 60 + 30), "an hour and a half after nine");

        let both = "BEGIN:VEVENT\nDTSTART:20260907T090000\nDTEND:20260907T100000\nDURATION:PT5H\nSUMMARY:Review\nEND:VEVENT\n";
        assert_eq!(parse_east(both, ymd(2026, 9, 1), ymd(2026, 9, 30), 0)[0].end, Some(10 * 60), "an end time already said wins over a length");

        let away = "BEGIN:VEVENT\nDTSTART;VALUE=DATE:20260907\nDURATION:P3D\nSUMMARY:Away\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(away, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 8, 9], "three days means three days");
    }

    #[test]
    fn an_event_called_off_is_not_drawn() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260907T090000\nSTATUS:CANCELLED\nSUMMARY:Was a meeting\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20260908T090000\nSTATUS:CONFIRMED\nSUMMARY:Still a meeting\nEND:VEVENT\n";
        let titles: Vec<String> = parse_east(ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.summary).collect();
        assert_eq!(titles, vec!["Still a meeting"], "a calendar that keeps its cancellations should not put them on the day");
    }

    #[test]
    fn a_weekly_rule_that_names_its_days_lands_on_every_one_of_them() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260907T090000\nSUMMARY:Stand up\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 9, 11, 14, 16, 18, 21, 23, 25, 28, 30], "2026-09-07 is a Monday, so it is every Monday, Wednesday and Friday from then on");

        let fortnight = ics.replace("FREQ=WEEKLY", "FREQ=WEEKLY;INTERVAL=2");
        let days: Vec<u32> = parse_east(&fortnight, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 9, 11, 21, 23, 25], "every second week skips the week between");

        let counted = ics.replace("BYDAY=MO,WE,FR", "BYDAY=MO,WE,FR;COUNT=4");
        let days: Vec<u32> = parse_east(&counted, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 9, 11, 14], "a count is a count of occurrences, not of weeks");

        let midweek = "BEGIN:VEVENT\nDTSTART:20260909T090000\nSUMMARY:Stand up\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(midweek, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![9, 11, 14, 16, 18, 21, 23, 25, 28, 30], "a series starting on the Wednesday does not reach back to the Monday before it");
    }

    #[test]
    fn an_occurrence_the_file_says_is_gone_is_gone_and_one_that_moved_is_only_where_it_moved_to() {
        let ics = "BEGIN:VEVENT\nUID:standup@work\nDTSTART:20260907T090000\nSUMMARY:Stand up\nRRULE:FREQ=WEEKLY\nEXDATE:20260914T090000\nEND:VEVENT\n";
        let days: Vec<u32> = parse_east(ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 21, 28], "the 14th was struck out of the series");

        let two = "EXDATE:20260914T090000,20260921T090000";
        let ics = ics.replace("EXDATE:20260914T090000", two);
        let days: Vec<u32> = parse_east(&ics, ymd(2026, 9, 1), ymd(2026, 9, 30), 0).into_iter().map(|e| e.day.day).collect();
        assert_eq!(days, vec![7, 28], "a line can strike out more than one at a time");

        let moved = "BEGIN:VEVENT\nUID:standup@work\nDTSTART:20260907T090000\nSUMMARY:Stand up\nRRULE:FREQ=WEEKLY\nEND:VEVENT\nBEGIN:VEVENT\nUID:standup@work\nRECURRENCE-ID:20260914T090000\nDTSTART:20260915T110000\nSUMMARY:Stand up\nEND:VEVENT\n";
        let got = parse_east(moved, ymd(2026, 9, 1), ymd(2026, 9, 30), 0);
        let at: Vec<(u32, Option<u32>)> = got.iter().map(|e| (e.day.day, e.minute)).collect();
        assert!(!at.contains(&(14, Some(9 * 60))), "the occurrence that moved is not left behind on the 14th: {at:?}");
        assert!(at.contains(&(15, Some(11 * 60))), "it is on the 15th, at the hour it moved to: {at:?}");
        assert!(at.contains(&(7, Some(9 * 60))) && at.contains(&(21, Some(9 * 60))), "and the rest of the series is untouched: {at:?}");
    }

    #[test]
    fn a_monthly_rule_on_the_last_day_of_a_long_month_skips_the_short_ones_without_drifting() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260131\nSUMMARY:Rent\nRRULE:FREQ=MONTHLY\nEND:VEVENT\n";
        let days = |m: u32| parse(ics, ymd(2026, m, 1), ymd(2026, m, 31)).into_iter().map(|e| e.day.day).collect::<Vec<_>>();
        assert_eq!(days(1), vec![31]);
        assert!(days(2).is_empty(), "February has no 31st, so the rule has no occurrence there");
        assert_eq!(days(3), vec![31], "and March is still the 31st, not the 28th February left it on");
        assert!(days(4).is_empty());
        assert_eq!(days(5), vec![31]);
    }

    #[test]
    fn a_yearly_rule_on_a_leap_day_waits_for_the_next_leap_year() {
        let ics = "BEGIN:VEVENT\nDTSTART:20240229\nSUMMARY:Leap\nRRULE:FREQ=YEARLY\nEND:VEVENT\n";
        let found = |y: i32| parse(ics, ymd(y, 2, 1), ymd(y, 3, 1)).into_iter().map(|e| e.day).collect::<Vec<_>>();
        assert_eq!(found(2024), vec![ymd(2024, 2, 29)]);
        assert!(found(2025).is_empty());
        assert!(found(2027).is_empty());
        assert_eq!(found(2028), vec![ymd(2028, 2, 29)]);
    }

    #[test]
    fn a_count_limits_a_monthly_rule_and_a_window_clips_it() {
        let ics = "BEGIN:VEVENT\nDTSTART:20260115\nSUMMARY:Rent\nRRULE:FREQ=MONTHLY;COUNT=6\nEND:VEVENT\n";
        let got = parse(ics, ymd(2026, 3, 1), ymd(2026, 3, 31));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].day, ymd(2026, 3, 15));
        assert!(parse(ics, ymd(2026, 8, 1), ymd(2026, 8, 31)).is_empty());
    }

    #[test]
    fn events_outside_the_window_are_dropped_and_bad_dates_ignored() {
        let ics = "BEGIN:VEVENT\nDTSTART:20261301\nSUMMARY:Nope\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20260610\nSUMMARY:Away\nEND:VEVENT\n";
        assert!(parse(ics, ymd(2026, 9, 1), ymd(2026, 9, 30)).is_empty());
    }
}

#[cfg(test)]
mod rough_input {
    use super::*;

    fn window() -> (Ymd, Ymd) {
        (Ymd { year: 2026, month: 9, day: 1 }, Ymd { year: 2026, month: 9, day: 30 })
    }

    fn lines() -> Vec<&'static str> {
        vec![
            "", " ", "\t", "BEGIN:VEVENT", "END:VEVENT", "BEGIN:VALARM", "END:VALARM", "BEGIN:VCALENDAR", "END:VCALENDAR",
            "DTSTART", "DTSTART:", "DTSTART:2026", "DTSTART:20260931", "DTSTART:20261301", "DTSTART:00000000", "DTSTART:99999999",
            "DTSTART;VALUE=DATE:20260915", "DTSTART:20260915T2599", "DTSTART:20260915T", "DTEND:20260915T0000", "DTEND:19700101",
            "SUMMARY:", "SUMMARY:\u{1f600}", "UID:", "X-NOPE:x", ":", ";", "=", "RRULE:", "RRULE:FREQ", "RRULE:FREQ=",
            "RRULE:FREQ=DAILY;INTERVAL=0", "RRULE:FREQ=DAILY;INTERVAL=-1", "RRULE:FREQ=YEARLY;INTERVAL=4000000000",
            "RRULE:FREQ=WEEKLY;INTERVAL=999999999;COUNT=4294967295", "RRULE:FREQ=MONTHLY;UNTIL=", "RRULE:FREQ=MONTHLY;COUNT=abc",
            "TRIGGER:", "TRIGGER:-P", "TRIGGER:-P999999999D", "TRIGGER:-P999999999W999999999H999999999M", "TRIGGER:PT15M",
            "ATTENDEE;X=\u{feff}:mailto:a@b", "  folded", "\u{feff}BEGIN:VEVENT",
        ]
    }

    #[test]
    fn a_rough_calendar_file_is_read_without_taking_the_shell_down() {
        let (from, to) = window();
        let parts = lines();
        let mut events = 0;
        for a in &parts {
            for b in &parts {
                let text = format!("BEGIN:VEVENT\nDTSTART:20260915T0900\n{a}\n{b}\nEND:VEVENT\n{a}\n");
                for got in [parse(&text, from, to), parse(&format!("{a}\n{b}"), from, to)] {
                    events += got.len();
                    for e in got {
                        assert!(e.day.month >= 1 && e.day.month <= 12, "{text:?} dated a month {}", e.day.month);
                        assert!(e.day.day >= 1 && e.day.day <= 31, "{text:?} dated a day {}", e.day.day);
                        assert!(e.minute.is_none_or(|m| m < 24 * 60), "{text:?} started at minute {:?}", e.minute);
                        assert!(e.lead.is_none_or(|l| l <= LEAD_MAX), "{text:?} rings {:?} minutes early", e.lead);
                        assert!(!e.summary.is_empty(), "{text:?} left an event with no title");
                    }
                }
            }
        }
        assert!(events > 500, "the rough input really does reach the parser: {events} events");
    }

    #[test]
    fn a_duration_too_large_to_mean_anything_is_held_to_a_year() {
        assert_eq!(trigger_minutes("-P999999999D"), Some(LEAD_MAX));
        assert_eq!(trigger_minutes("-PT15M"), Some(15));
        assert_eq!(trigger_minutes("-P1DT2H3M"), Some(24 * 60 + 123));
    }
}
