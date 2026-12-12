use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::calendar::Ymd;
use crate::quickadd::Draft;

pub const NAME: &str = "Local";
const MINUTES_A_DAY: u32 = 24 * 60;

const HEAD: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//uxivil//calendar//EN\r\nCALSCALE:GREGORIAN\r\n";
const TAIL: &str = "END:VCALENDAR\r\n";

pub fn path() -> PathBuf {
    crate::config::state_path("local.ics")
}

pub fn zone() -> Option<String> {
    if let Some(tz) = std::env::var("TZ").ok().filter(|t| t.contains('/')) {
        return Some(tz);
    }
    let link = std::fs::read_link("/etc/localtime").ok()?;
    let text = link.to_string_lossy().to_string();
    let (_, rest) = text.split_once("zoneinfo/")?;
    (!rest.is_empty()).then(|| rest.to_string())
}

pub fn uid(unix: u64, nth: usize) -> String {
    format!("uxivil-{unix}-{nth}@local")
}

fn date(d: Ymd) -> String {
    format!("{:04}{:02}{:02}", d.year, d.month, d.day)
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}

fn stamp(unix: u64) -> String {
    let (day, h, m, s) = crate::clock::utc_of_unix(unix);
    crate::clock::stamp_utc(day, h, m, s)
}

pub fn vevent(d: &Draft, uid: &str, unix: u64, zone: Option<&str>) -> String {
    let tz = zone.map(|z| format!(";TZID={z}")).unwrap_or_default();
    let mut out = String::from("BEGIN:VEVENT\r\n");
    out.push_str(&format!("UID:{uid}\r\n"));
    out.push_str(&format!("DTSTAMP:{}\r\n", stamp(unix)));
    match d.minute {
        Some(start) => {
            out.push_str(&format!("DTSTART{tz}:{}T{:02}{:02}00\r\n", date(d.day), start / 60, start % 60));
            let end = match d.end {
                Some(e) if e > start => e,
                Some(e) if e < start => e + MINUTES_A_DAY,
                _ => start + 60,
            };
            let (day, end) = if end >= MINUTES_A_DAY { (crate::calendar::add_days(d.day, 1), end - MINUTES_A_DAY) } else { (d.day, end) };
            out.push_str(&format!("DTEND{tz}:{}T{:02}{:02}00\r\n", date(day), end / 60, end % 60));
        }
        None => {
            out.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", date(d.day)));
        }
    }
    out.push_str(&format!("SUMMARY:{}\r\n", escape(&d.title)));
    if let Some(rule) = d.repeat.rule() {
        out.push_str(&format!("RRULE:{rule}\r\n"));
    }
    if let Some(lead) = d.lead.filter(|_| d.minute.is_some()) {
        out.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\n");
        out.push_str(&format!("DESCRIPTION:{}\r\n", escape(&d.title)));
        out.push_str(&format!("TRIGGER:-PT{lead}M\r\n"));
        out.push_str("END:VALARM\r\n");
    }
    out.push_str("END:VEVENT\r\n");
    out
}

fn body(text: &str) -> String {
    let start = text.find("BEGIN:VEVENT").unwrap_or(text.len());
    let end = text.rfind("END:VCALENDAR").unwrap_or(text.len());
    if start >= end {
        String::new()
    } else {
        text[start..end].to_string()
    }
}

pub fn with(text: &str, block: &str) -> String {
    format!("{HEAD}{}{block}{TAIL}", body(text))
}

pub fn without(text: &str, uid: &str) -> String {
    let kept: String = blocks(&body(text)).into_iter().filter(|b| !holds(b, uid)).collect();
    format!("{HEAD}{kept}{TAIL}")
}

fn blocks(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in body.lines() {
        if line.trim_end().starts_with("BEGIN:VEVENT") && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        current.push_str(line.trim_end());
        current.push_str("\r\n");
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

fn holds(block: &str, uid: &str) -> bool {
    block.lines().any(|l| l.trim_end().strip_prefix("UID:").is_some_and(|v| v.trim() == uid))
}

pub async fn add_at(file: PathBuf, d: &Draft) -> Result<String, String> {
    let draft = d.clone();
    let zone = zone();
    let taken: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let slot = taken.clone();
    crate::store::update(file, move |text| {
        let unix = crate::clock::now_unix();
        let mut nth = 0;
        let mut id = uid(unix, nth);
        while holds(&text, &id) {
            nth += 1;
            id = uid(unix, nth);
        }
        let out = with(&text, &vevent(&draft, &id, unix, zone.as_deref()));
        *crate::lock::held(&slot) = id;
        Some(out)
    })
    .await;
    let id = crate::lock::held(&taken).clone();
    if id.is_empty() {
        return Err("the calendar file cannot be written".to_string());
    }
    Ok(id)
}

pub async fn put_at(file: PathBuf, d: &Draft, uid: &str) -> Result<(), String> {
    let draft = d.clone();
    let uid = uid.to_string();
    let zone = zone();
    crate::store::update(file, move |text| {
        let block = vevent(&draft, &uid, crate::clock::now_unix(), zone.as_deref());
        let block = match draft.repeat {
            crate::events::Repeat::Never => block,
            _ => crate::events::carrying(&text, &uid, &block),
        };
        Some(with(&without(&text, &uid), &block))
    })
    .await;
    Ok(())
}

pub async fn delete_at(file: PathBuf, uid: &str) -> Result<(), String> {
    let uid = uid.to_string();
    crate::store::update(file, move |text| (!text.is_empty()).then(|| without(&text, &uid))).await;
    Ok(())
}

pub async fn add(d: &Draft) -> Result<String, String> {
    add_at(path(), d).await
}

pub async fn delete_on_at(file: PathBuf, uid: &str, day: Ymd) -> Result<(), String> {
    let uid = uid.to_string();
    crate::store::update(file, move |text| {
        (!text.is_empty()).then(|| crate::events::without_day(&text, &uid, day).unwrap_or_else(|| without(&text, &uid)))
    })
    .await;
    Ok(())
}

pub async fn delete_on(uid: &str, day: Ymd) -> Result<(), String> {
    delete_on_at(path(), uid, day).await
}

pub async fn delete(uid: &str) -> Result<(), String> {
    delete_at(path(), uid).await
}

pub async fn put(d: &Draft, uid: &str) -> Result<(), String> {
    put_at(path(), d, uid).await
}

pub fn source() -> Option<crate::calendars::Source> {
    let p = path();
    p.is_file().then(|| crate::calendars::Source::new(NAME, p, crate::calendars::Kind::Ics))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events;
    use crate::events::Repeat;

    fn ymd(year: i32, month: u32, day: u32) -> Ymd {
        Ymd { year, month, day }
    }

    #[test]
    fn a_timed_draft_round_trips_through_the_event_parser() {
        let d = Draft { title: "Dentist, at last".into(), day: ymd(2026, 9, 12), minute: Some(14 * 60 + 30), end: Some(15 * 60), lead: Some(10), calendar: String::new(), repeat: Repeat::Never };
        let text = with("", &vevent(&d, &uid(1_757_000_000, 0), 1_757_000_000, Some("Europe/Helsinki")));
        assert!(text.contains("DTSTART;TZID=Europe/Helsinki:20260912T143000"), "{text}");
        assert!(text.contains("TRIGGER:-PT10M"));
        let (from, to) = events::month_range(2026, 9);
        let got = events::parse(&text, from, to);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].day, ymd(2026, 9, 12));
        assert_eq!(got[0].minute, Some(870));
        assert_eq!(got[0].end, Some(900));
        assert_eq!(got[0].summary, "Dentist, at last", "a comma survives escaping");
        assert_eq!(got[0].lead, Some(10));
        assert_eq!(got[0].uid, uid(1_757_000_000, 0));
    }

    #[test]
    fn a_late_event_ends_on_the_next_day_instead_of_before_it_started() {
        let d = Draft { title: "Night shift".into(), day: ymd(2026, 9, 30), minute: Some(23 * 60 + 30), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let text = with("", &vevent(&d, "n@local", 0, None));
        assert!(text.contains("DTSTART:20260930T233000"), "{text}");
        assert!(text.contains("DTEND:20261001T003000"), "an hour past 23:30 is half past midnight the next day: {text}");
    }

    #[test]
    fn an_end_before_the_start_is_read_as_the_next_morning() {
        let d = Draft { title: "Party".into(), day: ymd(2026, 12, 31), minute: Some(22 * 60), end: Some(2 * 60), lead: None, calendar: String::new(), repeat: Repeat::Never };
        let text = with("", &vevent(&d, "p@local", 0, None));
        assert!(text.contains("DTSTART:20261231T220000"), "{text}");
        assert!(text.contains("DTEND:20270101T020000"), "{text}");
    }

    #[test]
    fn an_all_day_draft_has_a_date_start_and_no_alarm() {
        let d = Draft { title: "Holiday".into(), day: ymd(2026, 9, 3), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let text = with("", &vevent(&d, "x@local", 0, None));
        assert!(text.contains("DTSTART;VALUE=DATE:20260903"), "{text}");
        assert!(!text.contains("VALARM"));
        let (from, to) = events::month_range(2026, 9);
        let got = events::parse(&text, from, to);
        assert_eq!(got[0].minute, None);
        assert_eq!(got[0].lead, None);
    }

    #[test]
    fn events_stack_up_and_one_can_be_taken_out_again() {
        let one = Draft { title: "One".into(), day: ymd(2026, 9, 4), minute: Some(600), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let two = Draft { title: "Two".into(), day: ymd(2026, 9, 5), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let text = with("", &vevent(&one, "a@local", 0, None));
        let text = with(&text, &vevent(&two, "b@local", 0, None));
        let (from, to) = events::month_range(2026, 9);
        assert_eq!(events::parse(&text, from, to).len(), 2);
        assert_eq!(text.matches("BEGIN:VCALENDAR").count(), 1, "one wrapper only");
        let left = without(&text, "a@local");
        let got = events::parse(&left, from, to);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].summary, "Two");
        let empty = without(&left, "b@local");
        assert!(events::parse(&empty, from, to).is_empty());
        assert_eq!(without(&empty, "nobody"), empty, "deleting what is not there changes nothing");
    }

    #[test]
    fn a_unix_stamp_becomes_a_utc_timestamp() {
        assert_eq!(stamp(0), "19700101T000000Z");
        assert_eq!(stamp(1_757_592_000), "20250911T120000Z");
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uxivil-local-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("local.ics")
    }

    fn kept(file: &PathBuf) -> Vec<String> {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let (from, to) = events::month_range(2026, 9);
        let mut out: Vec<String> = events::parse(&text, from, to).into_iter().map(|e| e.summary).collect();
        out.sort();
        out
    }

    #[test]
    fn an_event_typed_as_every_week_is_written_as_a_rule_and_read_back_as_a_term() {
        let typed = crate::quickadd::parse("Gym every tuesday at 18:00", ymd(2026, 9, 1)).expect("it reads");
        let text = with("", &vevent(&typed, "gym@home", 1_757_000_000, Some("Europe/Helsinki")));
        assert!(text.contains("RRULE:FREQ=WEEKLY\r\n"), "{text}");
        let (from, to) = events::month_range(2026, 9);
        let got = events::parse(&text, from, to);
        assert_eq!(got.iter().map(|e| e.day.day).collect::<Vec<_>>(), [8, 15, 22, 29], "every Tuesday of the month");
        assert_eq!(got[0].repeat, Repeat::Every(crate::events::Every::Week, 1), "and the rows say so in the same words");
        let fortnight = crate::quickadd::parse("Gym every other tuesday at 18:00", ymd(2026, 9, 1)).expect("it reads");
        let text = with("", &vevent(&fortnight, "gym@home", 1_757_000_000, None));
        assert!(text.contains("RRULE:FREQ=WEEKLY;INTERVAL=2\r\n"), "{text}");
        assert_eq!(events::parse(&text, from, to).iter().map(|e| e.day.day).collect::<Vec<_>>(), [8, 22]);
    }

    #[tokio::test]
    async fn calling_off_one_gym_night_leaves_the_rest_of_the_term() {
        let file = scratch("series");
        let gym = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:gym@home\r\nDTSTART:20260901T180000\r\nSUMMARY:Gym\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::create_dir_all(file.parent().expect("a parent")).expect("a scratch directory");
        std::fs::write(&file, gym).expect("a calendar to start from");
        let days = |file: &PathBuf| {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            let (from, to) = events::month_range(2026, 9);
            let mut out: Vec<u32> = events::parse(&text, from, to).into_iter().map(|e| e.day.day).collect();
            out.sort_unstable();
            out
        };
        assert_eq!(days(&file), [1, 8, 15, 22, 29]);
        delete_on_at(file.clone(), "gym@home", ymd(2026, 9, 15)).await.expect("the night is called off");
        assert_eq!(days(&file), [1, 8, 22, 29], "one night off, the term stays");
        delete_at(file.clone(), "gym@home").await.expect("the series is dropped");
        assert_eq!(days(&file), [] as [u32; 0], "and the whole series can still go");
        let _ = std::fs::remove_dir_all(file.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn a_rewrite_keeps_the_repeat_the_field_could_not_say_and_drops_the_one_it_could() {
        let file = scratch("edited-series");
        let term = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:gym@home\r\nDTSTART:20260901T180000\r\nSUMMARY:Gym\r\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH\r\nEXDATE:20260903T180000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let rewrite = |repeat| Draft { title: "Gym, later".into(), day: ymd(2026, 9, 1), minute: Some(19 * 60), end: None, lead: None, calendar: String::new(), repeat };
        let start_over = |text: &str| {
            std::fs::create_dir_all(file.parent().expect("a parent")).expect("a scratch directory");
            std::fs::write(&file, text).expect("a calendar to start from");
        };
        let read_back = || {
            let text = std::fs::read_to_string(&file).expect("the calendar exists");
            (text.clone(), events::parse(&text, ymd(2026, 9, 1), ymd(2026, 9, 30)))
        };

        start_over(term);
        put_at(file.clone(), &rewrite(Repeat::Other), "gym@home").await.expect("the edit lands");
        let (text, got) = read_back();
        assert!(text.contains("RRULE:FREQ=WEEKLY;BYDAY=TU,TH"), "a rule the field has no words for is left as it was: {text}");
        assert!(text.contains("EXDATE:20260903T180000"), "and so is the night already called off: {text}");
        assert_eq!(got.len(), 8, "four Tuesdays and four Thursdays, less the one struck out: {text}");
        assert!(got.iter().all(|e| e.summary == "Gym, later" && e.minute == Some(19 * 60)), "every one of them moved: {got:?}");
        assert!(got.iter().all(|e| e.repeats()), "the rows know they belong to a series");

        start_over(term);
        put_at(file.clone(), &rewrite(Repeat::Every(crate::events::Every::Week, 1)), "gym@home").await.expect("the edit lands");
        let (text, got) = read_back();
        assert!(text.contains("RRULE:FREQ=WEEKLY\r\n"), "what the field says is what the file says: {text}");
        assert!(!text.contains("BYDAY"), "the old rule is gone rather than doubled: {text}");
        assert!(text.contains("EXDATE:20260903T180000"), "a night called off stays called off: {text}");
        assert_eq!(got.len(), 5, "every Tuesday of the month");

        start_over(term);
        put_at(file.clone(), &rewrite(Repeat::Never), "gym@home").await.expect("the edit lands");
        let (text, got) = read_back();
        assert!(!text.contains("RRULE"), "a field emptied of its repeat takes the repeat away: {text}");
        assert_eq!(got.len(), 1, "one night, the one it starts on");
        let _ = std::fs::remove_dir_all(file.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn an_event_that_happens_once_goes_whole_when_its_day_is_called_off() {
        let file = scratch("once");
        let lunch = Draft { title: "Lunch".into(), day: ymd(2026, 9, 4), minute: Some(720), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let uid = add_at(file.clone(), &lunch).await.expect("the add lands");
        delete_on_at(file.clone(), &uid, ymd(2026, 9, 4)).await.expect("the day is called off");
        assert_eq!(kept(&file), [] as [String; 0], "nothing is left behind");
        let _ = std::fs::remove_dir_all(file.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn two_quick_adds_in_flight_both_keep_their_event() {
        let file = scratch("race");
        let one = Draft { title: "One".into(), day: ymd(2026, 9, 4), minute: Some(600), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let two = Draft { title: "Two".into(), day: ymd(2026, 9, 5), minute: Some(660), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let (a, b) = tokio::join!(add_at(file.clone(), &one), add_at(file.clone(), &two));
        let (a, b) = (a.expect("the first add lands"), b.expect("the second add lands"));
        assert_ne!(a, b, "two events in the same second still get their own uid");
        assert_eq!(kept(&file), ["One", "Two"], "neither quick-add overwrote the other");
        let text = std::fs::read_to_string(&file).expect("the calendar exists");
        assert_eq!(text.matches("BEGIN:VCALENDAR").count(), 1, "one wrapper only");
        let _ = std::fs::remove_dir_all(file.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn an_add_and_a_delete_in_flight_leave_the_file_whole() {
        let file = scratch("mixed");
        let one = Draft { title: "One".into(), day: ymd(2026, 9, 4), minute: Some(600), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let two = Draft { title: "Two".into(), day: ymd(2026, 9, 5), minute: Some(660), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let first = add_at(file.clone(), &one).await.expect("the first add lands");
        let (_, second) = tokio::join!(delete_at(file.clone(), &first), add_at(file.clone(), &two));
        second.expect("the second add lands");
        assert_eq!(kept(&file), ["Two"], "the delete and the add both applied, in order");
        assert!(!crate::store::tmp_of(&file).exists(), "no half written scratch file is left behind");
        let _ = std::fs::remove_dir_all(file.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn writing_an_event_back_keeps_its_uid_and_replaces_only_itself() {
        let file = scratch("edit");
        let one = Draft { title: "One".into(), day: ymd(2026, 9, 4), minute: Some(600), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let two = Draft { title: "Two".into(), day: ymd(2026, 9, 5), minute: Some(660), end: None, lead: None, calendar: String::new(), repeat: Repeat::Never };
        let id = add_at(file.clone(), &one).await.expect("the first add lands");
        add_at(file.clone(), &two).await.expect("the second add lands");
        let moved = Draft { title: "One again".into(), day: ymd(2026, 9, 6), minute: Some(780), end: Some(840), lead: Some(30), calendar: String::new(), repeat: Repeat::Never };
        put_at(file.clone(), &moved, &id).await.expect("the edit lands");
        assert_eq!(kept(&file), ["One again", "Two"], "the event is rewritten and its neighbour is untouched");
        let text = std::fs::read_to_string(&file).expect("the calendar exists");
        assert_eq!(text.matches(&format!("UID:{id}")).count(), 1, "the event keeps the one uid it had");
        assert_eq!(text.matches("BEGIN:VCALENDAR").count(), 1, "one wrapper only");
        let (from, to) = events::month_range(2026, 9);
        let back = events::parse(&text, from, to).into_iter().find(|e| e.uid == id).expect("the edited event");
        assert_eq!(back.day, ymd(2026, 9, 6));
        assert_eq!(back.minute, Some(780));
        assert_eq!(back.end, Some(840));
        let _ = std::fs::remove_dir_all(file.parent().expect("a parent"));
    }
}
