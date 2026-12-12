use super::parse::{date_of, unfold};
use crate::calendar::{add_days, Ymd};
use crate::clock::East;

const REPEATS: [&str; 3] = ["RRULE", "RDATE", "EXDATE"];

fn blocks(text: &str) -> Vec<(usize, usize)> {
    let upper = text.to_ascii_uppercase();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(head) = upper[at..].find("BEGIN:VEVENT") {
        let from = at + head;
        let Some(tail) = upper[from..].find("END:VEVENT") else { break };
        let after = from + tail + "END:VEVENT".len();
        let line_end = upper[after..].find('\n').map(|n| after + n + 1).unwrap_or(upper.len());
        out.push((from, line_end));
        at = line_end;
    }
    out
}

fn key_of(line: &str) -> &str {
    let name = line.split_once(':').map(|(name, _)| name).unwrap_or(line);
    name.split(';').next().unwrap_or("").trim()
}

fn named(line: &str, key: &str) -> bool {
    key_of(line).eq_ignore_ascii_case(key)
}

fn value_of<'a>(lines: &'a [String], key: &str) -> Option<(&'a str, &'a str)> {
    let line = lines.iter().find(|l| named(l, key))?;
    let (name, value) = line.split_once(':')?;
    Some((name.split_once(';').map(|(_, params)| params).unwrap_or(""), value.trim_end()))
}

fn blocks_of(text: &str, uid: &str) -> Vec<(usize, usize, Vec<String>)> {
    blocks(text)
        .into_iter()
        .map(|(a, b)| (a, b, unfold(&text[a..b])))
        .filter(|(_, _, lines)| value_of(lines, "UID").is_some_and(|(_, v)| v.trim() == uid))
        .collect()
}

fn holding(lines: &[String], key: &str, day: Ymd, east: &East) -> bool {
    value_of(lines, key).and_then(|(_, v)| date_of(v, east)).is_some_and(|(d, _)| d == day)
}

fn same_shape(value: &str, day: Ymd, east: &East) -> Option<String> {
    let v = value.trim();
    let here = date_of(v, east)?.0;
    let step = (super::ord(day) - super::ord(here)) as i32;
    let moved = add_days(Ymd { year: v[0..4].parse().ok()?, month: v[4..6].parse().ok()?, day: v[6..8].parse().ok()? }, step);
    Some(format!("{:04}{:02}{:02}{}", moved.year, moved.month, moved.day, &v[8..]))
}

fn before_the_end(block: &str, lines: &str) -> Option<String> {
    let at = block.to_ascii_uppercase().rfind("END:VEVENT")?;
    Some(format!("{}{lines}{}", &block[..at], &block[at..]))
}

pub fn struck(block: &str, day: Ymd, east: &East) -> Option<String> {
    let lines = unfold(block);
    value_of(&lines, "RRULE")?;
    let (params, start) = value_of(&lines, "DTSTART")?;
    let mark = format!("EXDATE{}{params}:{}", if params.is_empty() { "" } else { ";" }, same_shape(start, day, east)?);
    if lines.iter().any(|l| l.eq_ignore_ascii_case(&mark)) {
        return Some(block.to_string());
    }
    before_the_end(block, &format!("{mark}\r\n"))
}

pub fn carrying(old: &str, uid: &str, block: &str) -> String {
    let held = blocks_of(old, uid);
    let Some(master) = held.iter().find(|(_, _, lines)| value_of(lines, "RRULE").is_some()) else { return block.to_string() };
    let says = unfold(block);
    let repeats: String = unfold(&old[master.0..master.1])
        .into_iter()
        .filter(|l| REPEATS.iter().any(|key| named(l, key) && value_of(&says, key).is_none()))
        .map(|l| format!("{l}\r\n"))
        .collect();
    let moved: String = held.iter().filter(|(_, _, lines)| value_of(lines, "RECURRENCE-ID").is_some()).map(|(a, b, _)| &old[*a..*b]).collect();
    format!("{}{moved}", before_the_end(block, &repeats).unwrap_or_else(|| block.to_string()))
}

pub fn without_day(text: &str, uid: &str, day: Ymd) -> Option<String> {
    without_day_in(text, uid, day, &crate::clock::east())
}

pub fn without_day_east(text: &str, uid: &str, day: Ymd, east: i32) -> Option<String> {
    without_day_in(text, uid, day, &East::Fixed(east))
}

pub fn without_day_in(text: &str, uid: &str, day: Ymd, east: &East) -> Option<String> {
    let held = blocks_of(text, uid);
    let detached = held.iter().find(|(_, _, lines)| value_of(lines, "RECURRENCE-ID").is_some() && holding(lines, "DTSTART", day, east));
    let strike = match detached {
        Some((_, _, lines)) => date_of(value_of(lines, "RECURRENCE-ID")?.1, east)?.0,
        None => day,
    };
    let gone = detached.map(|(a, b, _)| (*a, *b));
    let master = held.iter().find(|(a, b, lines)| Some((*a, *b)) != gone && value_of(lines, "RRULE").is_some())?;
    let mut edits: Vec<(usize, usize, String)> = vec![(master.0, master.1, struck(&text[master.0..master.1], strike, east)?)];
    edits.extend(gone.map(|(a, b)| (a, b, String::new())));
    edits.sort_by_key(|(a, _, _)| std::cmp::Reverse(*a));
    let mut out = text.to_string();
    for (a, b, with) in edits {
        out.replace_range(a..b, &with);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::parse::parse_east;
    use super::*;

    fn ymd(year: i32, month: u32, day: u32) -> Ymd {
        Ymd { year, month, day }
    }

    fn days(text: &str, east: i32) -> Vec<u32> {
        let mut out: Vec<u32> = parse_east(text, ymd(2026, 9, 1), ymd(2026, 9, 30), east).into_iter().map(|e| e.day.day).collect();
        out.sort_unstable();
        out
    }

    fn weekly(start: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:gym@home\r\nDTSTART{start}\r\nSUMMARY:Gym\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
    }

    #[test]
    fn the_week_you_called_off_is_struck_out_and_the_rest_of_the_series_stays() {
        let ics = weekly(":20260907T090000");
        assert_eq!(days(&ics, 0), vec![7, 14, 21, 28]);
        let left = without_day_east(&ics, "gym@home", ymd(2026, 9, 14), 0).expect("a repeating event keeps its series");
        assert!(left.contains("EXDATE:20260914T090000\r\n"), "{left}");
        assert_eq!(days(&left, 0), vec![7, 21, 28], "only the one week is gone");
    }

    #[test]
    fn calling_off_the_same_week_twice_writes_one_line() {
        let once = without_day_east(&weekly(":20260907T090000"), "gym@home", ymd(2026, 9, 14), 0).unwrap();
        let twice = without_day_east(&once, "gym@home", ymd(2026, 9, 14), 0).unwrap();
        assert_eq!(twice.matches("EXDATE").count(), 1, "{twice}");
    }

    #[test]
    fn an_event_that_happens_once_is_not_struck_out_at_all() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:lunch@home\r\nDTSTART:20260907T120000\r\nSUMMARY:Lunch\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(without_day_east(ics, "lunch@home", ymd(2026, 9, 7), 0), None, "the caller removes it whole");
        assert_eq!(struck("BEGIN:VEVENT\r\nDTSTART:20260907\r\nEND:VEVENT\r\n", ymd(2026, 9, 7), &East::Fixed(0)), None);
    }

    #[test]
    fn the_struck_day_is_written_the_way_the_start_is_written() {
        let all_day = without_day_east(&weekly(";VALUE=DATE:20260907"), "gym@home", ymd(2026, 9, 21), 0).unwrap();
        assert!(all_day.contains("EXDATE;VALUE=DATE:20260921\r\n"), "{all_day}");
        let zoned = without_day_east(&weekly(";TZID=Europe/Helsinki:20260907T090000"), "gym@home", ymd(2026, 9, 21), 180).unwrap();
        assert!(zoned.contains("EXDATE;TZID=Europe/Helsinki:20260921T090000\r\n"), "{zoned}");
    }

    #[test]
    fn a_day_struck_from_a_utc_series_is_the_utc_day_the_evening_belongs_to() {
        let ics = weekly(":20260907T230000Z");
        assert_eq!(days(&ics, 180), vec![8, 15, 22, 29], "2am local the next morning");
        let left = without_day_east(&ics, "gym@home", ymd(2026, 9, 15), 180).unwrap();
        assert!(left.contains("EXDATE:20260914T230000Z\r\n"), "{left}");
        assert_eq!(days(&left, 180), vec![8, 22, 29]);
    }

    #[test]
    fn calling_off_a_moved_occurrence_takes_the_moved_one_and_its_old_seat() {
        let moved = "BEGIN:VEVENT\r\nUID:gym@home\r\nRECURRENCE-ID:20260914T090000\r\nDTSTART:20260916T090000\r\nSUMMARY:Gym\r\nEND:VEVENT\r\n";
        let ics = weekly(":20260907T090000").replace("END:VCALENDAR", &format!("{moved}END:VCALENDAR"));
        assert_eq!(days(&ics, 0), vec![7, 16, 21, 28], "the moved week sits on the Wednesday");
        let left = without_day_east(&ics, "gym@home", ymd(2026, 9, 16), 0).unwrap();
        assert!(!left.contains("RECURRENCE-ID"), "the moved block goes: {left}");
        assert!(left.contains("EXDATE:20260914T090000\r\n"), "and its old seat stays empty: {left}");
        assert_eq!(days(&left, 0), vec![7, 21, 28]);
    }

    #[test]
    fn rewriting_a_repeating_event_keeps_the_repeat_and_the_days_already_called_off() {
        let ics = without_day_east(&weekly(":20260907T090000"), "gym@home", ymd(2026, 9, 14), 0).unwrap();
        let fresh = "BEGIN:VEVENT\r\nUID:gym@home\r\nDTSTART:20260907T100000\r\nSUMMARY:Gym, later\r\nEND:VEVENT\r\n";
        let out = carrying(&ics, "gym@home", fresh);
        assert!(out.contains("RRULE:FREQ=WEEKLY\r\n"), "{out}");
        assert!(out.contains("EXDATE:20260914T090000\r\n"), "{out}");
        assert!(out.contains("SUMMARY:Gym, later\r\n"), "{out}");
        assert_eq!(out.matches("DTSTART").count(), 1, "the new start is the only start: {out}");
        let whole = format!("BEGIN:VCALENDAR\r\n{out}END:VCALENDAR\r\n");
        assert_eq!(days(&whole, 0), [7, 21, 28], "still weekly, still one week off");
    }

    #[test]
    fn rewriting_a_repeating_event_keeps_the_days_that_were_moved() {
        let moved = "BEGIN:VEVENT\r\nUID:gym@home\r\nRECURRENCE-ID:20260914T090000\r\nDTSTART:20260916T090000\r\nSUMMARY:Gym\r\nEND:VEVENT\r\n";
        let ics = weekly(":20260907T090000").replace("END:VCALENDAR", &format!("{moved}END:VCALENDAR"));
        let out = carrying(&ics, "gym@home", "BEGIN:VEVENT\r\nUID:gym@home\r\nDTSTART:20260907T100000\r\nSUMMARY:Gym\r\nEND:VEVENT\r\n");
        assert!(out.contains("RECURRENCE-ID:20260914T090000"), "the moved week is not lost: {out}");
        assert_eq!(out.matches("BEGIN:VEVENT").count(), 2, "{out}");
    }

    #[test]
    fn rewriting_an_event_that_happens_once_carries_nothing() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:lunch@home\r\nDTSTART:20260907T120000\r\nSUMMARY:Lunch\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let fresh = "BEGIN:VEVENT\r\nUID:lunch@home\r\nDTSTART:20260907T130000\r\nSUMMARY:Lunch\r\nEND:VEVENT\r\n";
        assert_eq!(carrying(ics, "lunch@home", fresh), fresh);
    }

    #[test]
    fn the_other_events_in_the_file_are_left_alone() {
        let other = "BEGIN:VEVENT\r\nUID:lunch@home\r\nDTSTART:20260914T120000\r\nSUMMARY:Lunch\r\nEND:VEVENT\r\n";
        let ics = weekly(":20260907T090000").replace("END:VCALENDAR", &format!("{other}END:VCALENDAR"));
        let left = without_day_east(&ics, "gym@home", ymd(2026, 9, 14), 0).unwrap();
        assert!(left.contains(other), "{left}");
        assert_eq!(left.matches("EXDATE").count(), 1);
        assert_eq!(days(&left, 0), vec![7, 14, 21, 28], "the lunch fills the gym's empty week");
    }
}
