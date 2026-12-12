use crate::calendar::{add_days, days_in_month, shift_month, weekday, Ymd};
use crate::events::{Every, Repeat, DEFAULT_LEAD};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub day: Ymd,
    pub minute: Option<u32>,
    pub end: Option<u32>,
    pub lead: Option<u32>,
    pub calendar: String,
    pub repeat: Repeat,
}

const WEEKDAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

fn weekday_index(word: &str) -> Option<u32> {
    let w = word.to_ascii_lowercase();
    WEEKDAYS.iter().position(|name| *name == w || (w.len() >= 3 && name.starts_with(&w))).map(|i| i as u32)
}

fn month_index(word: &str) -> Option<u32> {
    let w = word.to_ascii_lowercase();
    MONTHS.iter().position(|name| *name == w || (w.len() >= 3 && name.starts_with(&w))).map(|i| i as u32 + 1)
}

fn after(a: Ymd, base: Ymd) -> bool {
    (a.year, a.month, a.day) > (base.year, base.month, base.day)
}

fn valid_date(year: i32, month: u32, day: u32) -> bool {
    (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)
}

fn future_first(base: Ymd, start: Ymd, step: impl Fn(Ymd) -> Ymd, valid: impl Fn(Ymd) -> bool) -> Option<Ymd> {
    let mut candidate = start;
    for _ in 0..40 {
        if valid(candidate) && after(candidate, base) {
            return Some(candidate);
        }
        candidate = step(candidate);
    }
    None
}

fn on_or_after(base: Ymd, want: u32) -> Ymd {
    future_first(base, base, |d| add_days(d, 1), |d| weekday(d.year, d.month, d.day) == want).unwrap_or(base)
}

fn next_week(base: Ymd) -> Ymd {
    let monday = add_days(base, -(weekday(base.year, base.month, base.day) as i32));
    add_days(monday, 7)
}

fn year_for(base: Ymd, month: u32, day: u32) -> Option<Ymd> {
    let step = |d: Ymd| Ymd { year: d.year + 1, ..d };
    future_first(base, Ymd { year: base.year, month, day }, step, |d| valid_date(d.year, d.month, d.day))
}

fn absolute_date(word: &str, base: Ymd) -> Option<Ymd> {
    if let Some(d) = Ymd::parse(word) {
        return valid_date(d.year, d.month, d.day).then_some(d);
    }
    if let Some((d, rest)) = word.split_once('.') {
        let day: u32 = d.parse().ok()?;
        if let Some((m, y)) = rest.split_once('.') {
            let month: u32 = m.parse().ok()?;
            let year: i32 = y.parse().ok()?;
            return valid_date(year, month, day).then_some(Ymd { year, month, day });
        }
        let month: u32 = rest.parse().ok()?;
        return year_for(base, month, day);
    }
    if let Some((d, m)) = word.split_once('/') {
        let day: u32 = d.parse().ok()?;
        let month: u32 = m.parse().ok()?;
        return year_for(base, month, day);
    }
    None
}

fn ordinal_suffix(n: u32) -> &'static str {
    if (11..=13).contains(&(n % 100)) {
        return "th";
    }
    match n % 10 {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

fn parse_ordinal(word: &str) -> Option<u32> {
    let w = word.to_ascii_lowercase();
    for suffix in ["st", "nd", "rd", "th"] {
        if let Some(digits) = w.strip_suffix(suffix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let n: u32 = digits.parse().ok()?;
            if ordinal_suffix(n) == suffix {
                return Some(n);
            }
        }
    }
    None
}

fn next_ordinal(base: Ymd, day: u32) -> Option<Ymd> {
    if !(1..=31).contains(&day) {
        return None;
    }
    let step = |d: Ymd| {
        let (year, month) = shift_month(d.year, d.month, 1);
        Ymd { year, month, day: d.day }
    };
    future_first(base, Ymd { year: base.year, month: base.month, day }, step, |d| valid_date(d.year, d.month, d.day))
}

fn clock(word: &str) -> Option<u32> {
    let raw = word.to_ascii_lowercase();
    let (body, shift) = match (raw.strip_suffix("am"), raw.strip_suffix("pm")) {
        (Some(b), _) => (b.trim().to_string(), Some(false)),
        (_, Some(b)) => (b.trim().to_string(), Some(true)),
        _ => (raw, None),
    };
    let (h, m) = match body.split_once(':') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None if shift.is_some() => (body.parse::<u32>().ok()?, 0),
        None => return None,
    };
    if m > 59 {
        return None;
    }
    let hour = match shift {
        Some(true) if h < 12 => h + 12,
        Some(false) if h == 12 => 0,
        _ => h,
    };
    (hour < 24).then_some(hour * 60 + m)
}

fn named_time(word: &str) -> Option<u32> {
    match word.to_ascii_lowercase().as_str() {
        "noon" => Some(720),
        "midnight" => Some(0),
        "morning" => Some(540),
        "evening" => Some(1080),
        _ => None,
    }
}

fn bare_hour(word: &str) -> Option<u32> {
    let w = word.strip_suffix('h').unwrap_or(word);
    if w.is_empty() || !w.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let h: u32 = w.parse().ok()?;
    (h < 24).then_some(h * 60)
}

fn try_time(words: &[&str], i: usize) -> Option<(u32, usize)> {
    let word = *words.get(i)?;
    named_time(word).or_else(|| clock(word)).or_else(|| bare_hour(word)).map(|m| (m, 1))
}

fn unit_of(word: &str) -> Option<Every> {
    let one = word.to_ascii_lowercase();
    let one = one.strip_suffix('s').unwrap_or(&one);
    Every::ALL.into_iter().find(|every| every.word() == one)
}

fn try_repeat(words: &[&str], i: usize) -> Option<(Repeat, usize)> {
    let word = *words.get(i)?;
    if let Some(every) = Every::ALL.into_iter().find(|every| every.plainly().eq_ignore_ascii_case(word)) {
        return Some((Repeat::Every(every, 1), 1));
    }
    if word.eq_ignore_ascii_case("annually") {
        return Some((Repeat::Every(Every::Year, 1), 1));
    }
    if word.eq_ignore_ascii_case("fortnightly") {
        return Some((Repeat::Every(Every::Week, 2), 1));
    }
    if !word.eq_ignore_ascii_case("every") {
        return None;
    }
    let next = *words.get(i + 1)?;
    if let Some(every) = unit_of(next) {
        return Some((Repeat::Every(every, 1), 2));
    }
    if next.eq_ignore_ascii_case("fortnight") {
        return Some((Repeat::Every(Every::Week, 2), 2));
    }
    if next.eq_ignore_ascii_case("other") {
        let after = *words.get(i + 2)?;
        return match unit_of(after) {
            Some(every) => Some((Repeat::Every(every, 2), 3)),
            None => weekday_index(after).map(|_| (Repeat::Every(Every::Week, 2), 2)),
        };
    }
    if let Some(n) = next.parse::<u32>().ok().filter(|n| (1..=520).contains(n)) {
        return Some((Repeat::Every(unit_of(words.get(i + 2)?)?, n), 3));
    }
    weekday_index(next).map(|_| (Repeat::Every(Every::Week, 1), 1))
}

fn try_date(words: &[&str], i: usize, base: Ymd) -> Option<(Ymd, usize)> {
    let word = *words.get(i)?;
    let lower = word.to_ascii_lowercase();
    if lower == "at" || lower == "on" || word == "@" {
        if let Some((d, n)) = try_date(words, i + 1, base) {
            return Some((d, n + 1));
        }
    }
    if lower == "today" {
        return Some((base, 1));
    }
    if lower == "tomorrow" {
        return Some((add_days(base, 1), 1));
    }
    if lower == "day" && words.get(i + 1).is_some_and(|w| w.eq_ignore_ascii_case("after")) && words.get(i + 2).is_some_and(|w| w.eq_ignore_ascii_case("tomorrow")) {
        return Some((add_days(base, 2), 3));
    }
    if lower == "in" {
        if let (Some(n_word), Some(unit_word)) = (words.get(i + 1), words.get(i + 2)) {
            let unit = unit_word.to_ascii_lowercase();
            if n_word.eq_ignore_ascii_case("a") && (unit == "week" || unit == "weeks") {
                return Some((add_days(base, 7), 3));
            }
            if let Ok(n) = n_word.parse::<u32>() {
                if (unit == "day" || unit == "days") && (1..=3650).contains(&n) {
                    return Some((add_days(base, n as i32), 3));
                }
                if (unit == "week" || unit == "weeks") && (1..=520).contains(&n) {
                    return Some((add_days(base, (n * 7) as i32), 3));
                }
            }
        }
    }
    if lower == "next" {
        if let Some(next_word) = words.get(i + 1) {
            if next_word.eq_ignore_ascii_case("week") {
                return Some((next_week(base), 2));
            }
            if let Some(wi) = weekday_index(next_word) {
                return Some((on_or_after(base, wi), 2));
            }
        }
    }
    if lower == "this" {
        if let Some(wi) = words.get(i + 1).and_then(|w| weekday_index(w)) {
            return Some((on_or_after(base, wi), 2));
        }
    }
    if let Some(wi) = weekday_index(&lower) {
        return Some((on_or_after(base, wi), 1));
    }
    if lower == "the" {
        if let Some(day) = words.get(i + 1).and_then(|w| parse_ordinal(w)) {
            if let Some(mi) = words.get(i + 2).and_then(|w| month_index(w)) {
                if let Some(d) = year_for(base, mi, day) {
                    return Some((d, 3));
                }
            }
            if let Some(d) = next_ordinal(base, day) {
                return Some((d, 2));
            }
        }
    }
    if let Some(day) = parse_ordinal(word) {
        if let Some(mi) = words.get(i + 1).and_then(|w| month_index(w)) {
            if let Some(d) = year_for(base, mi, day) {
                return Some((d, 2));
            }
        }
        if let Some(d) = next_ordinal(base, day) {
            return Some((d, 1));
        }
    }
    if let Some(d) = absolute_date(word, base) {
        return Some((d, 1));
    }
    if let Some(mi) = month_index(word) {
        if let Some(next_word) = words.get(i + 1) {
            if let Ok(day) = next_word.parse::<u32>() {
                if let Some(d) = year_for(base, mi, day) {
                    return Some((d, 2));
                }
            }
            if let Some(day) = parse_ordinal(next_word) {
                if let Some(d) = year_for(base, mi, day) {
                    return Some((d, 2));
                }
            }
        }
    }
    if let Ok(day) = word.parse::<u32>() {
        if let Some(mi) = words.get(i + 1).and_then(|w| month_index(w)) {
            if let Some(d) = year_for(base, mi, day) {
                return Some((d, 2));
            }
        }
    }
    None
}

pub const MAX_MINUTES: u32 = 365 * 24 * 60;

fn duration(word: &str) -> Option<u32> {
    let raw = word.to_ascii_lowercase();
    let mut total = 0u32;
    let mut digits = String::new();
    let mut any = false;
    for c in raw.chars() {
        let per = match c {
            '0'..='9' => {
                digits.push(c);
                continue;
            }
            'h' if !digits.is_empty() => 60,
            'm' if !digits.is_empty() => 1,
            _ => return None,
        };
        total = digits.parse::<u32>().ok()?.checked_mul(per).and_then(|v| total.checked_add(v)).filter(|t| *t <= MAX_MINUTES)?;
        digits.clear();
        any = true;
    }
    (any && digits.is_empty() && total > 0).then_some(total)
}

pub fn parse(text: &str, base: Ymd) -> Option<Draft> {
    let spaced = text.replace('@', " @ ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let mut day = base;
    let mut minute = None;
    let mut end = None;
    let mut lead = None;
    let mut title_words = Vec::new();
    let mut calendar = String::new();
    let mut repeat = Repeat::Never;
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        let lower = word.to_ascii_lowercase();

        if let Some(rest) = word.strip_prefix('#') {
            if !rest.is_empty() {
                calendar = rest.to_string();
                i += 1;
                continue;
            }
        }

        if let Some(rest) = word.strip_prefix('!') {
            if let Some(m) = duration(rest) {
                lead = Some(m);
                i += 1;
                continue;
            }
        }

        if let Some((r, n)) = try_repeat(&words, i) {
            repeat = r;
            i += n;
            continue;
        }

        if let Some((d, n)) = try_date(&words, i, base) {
            day = d;
            i += n;
            continue;
        }

        if (lower == "at" || word == "@") && i + 1 < words.len() {
            if let Some((m, n)) = try_time(&words, i + 1) {
                minute = Some(m);
                i += 1 + n;
                continue;
            }
        }

        if lower == "from" {
            if let Some((s, ns)) = try_time(&words, i + 1) {
                let after = i + 1 + ns;
                if words.get(after).is_some_and(|w| w.eq_ignore_ascii_case("to")) {
                    if let Some((e, ne)) = try_time(&words, after + 1) {
                        minute = Some(s);
                        end = Some(e);
                        i = after + 1 + ne;
                        continue;
                    }
                }
            }
        }

        if let Some(rest) = word.strip_prefix('-') {
            if let Some(m) = clock(rest).or_else(|| duration(rest).and_then(|d| minute.map(|s: u32| s + d))) {
                if minute.is_some() {
                    end = Some(m);
                    i += 1;
                    continue;
                }
            }
        }
        if let Some((a, b)) = word.split_once('-') {
            if let (Some(s), Some(e)) = (clock(a).or_else(|| bare_hour(a)), clock(b).or_else(|| bare_hour(b))) {
                minute = Some(s);
                end = Some(e);
                i += 1;
                continue;
            }
        }
        if let Some(m) = clock(word).or_else(|| named_time(word)) {
            minute = Some(m);
            i += 1;
            continue;
        }
        if let Some(d) = duration(word).filter(|_| minute.is_some() && end.is_none()) {
            end = minute.map(|s| s + d);
            i += 1;
            continue;
        }

        title_words.push(word);
        i += 1;
    }
    let title = title_words.join(" ");
    if title.is_empty() {
        return None;
    }
    Some(Draft { title, day, minute, end, lead: lead.or_else(|| minute.map(|_| DEFAULT_LEAD)), calendar, repeat })
}

pub fn of(e: &crate::events::Event) -> Draft {
    Draft {
        title: e.summary.clone(),
        day: e.day,
        minute: e.minute,
        end: e.end.filter(|x| Some(*x) != e.minute),
        lead: e.lead.or_else(|| e.minute.map(|_| DEFAULT_LEAD)),
        calendar: e.calendar.clone(),
        repeat: e.repeat,
    }
}

pub fn said(d: &Draft) -> String {
    let mut out = d.title.clone();
    if let Some(m) = d.minute {
        out.push(' ');
        out.push_str(&crate::clock::hhmm(m));
        if let Some(end) = d.end.filter(|e| *e != m) {
            out.push('-');
            out.push_str(&crate::clock::hhmm(end));
        }
    }
    if let Some(said) = d.repeat.said() {
        out.push(' ');
        out.push_str(&said);
    }
    if !d.calendar.trim().is_empty() && !d.calendar.contains(char::is_whitespace) {
        out.push_str(&format!(" #{}", d.calendar));
    }
    if let Some(lead) = d.lead.filter(|l| *l != DEFAULT_LEAD && *l > 0) {
        out.push_str(&format!(" !{lead}m"));
    }
    out
}

pub fn matching(prefix: &str, names: &[String]) -> Option<String> {
    let want = prefix.trim();
    if want.is_empty() {
        return None;
    }
    names
        .iter()
        .find(|n| n.eq_ignore_ascii_case(want))
        .or_else(|| names.iter().find(|n| n.to_ascii_lowercase().starts_with(&want.to_ascii_lowercase())))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_is_written_back_into_words_the_reader_hands_back_unchanged() {
        let day = Ymd { year: 2026, month: 9, day: 20 };
        for e in [
            crate::events::Event { day, minute: Some(600), end: Some(660), summary: "Brunch".into(), calendar: "Home".into(), lead: Some(10), ..Default::default() },
            crate::events::Event { day, minute: Some(9 * 60 + 30), end: None, summary: "Stand up".into(), calendar: "Work".into(), lead: Some(30), ..Default::default() },
            crate::events::Event { day, minute: None, end: None, summary: "Bank holiday".into(), calendar: String::new(), ..Default::default() },
            crate::events::Event { day, minute: Some(0), end: Some(0), summary: "Fireworks".into(), calendar: "Home".into(), lead: Some(10), ..Default::default() },
            crate::events::Event { day, minute: Some(14 * 60), end: Some(15 * 60), summary: "Dentist".into(), calendar: "Work".into(), lead: Some(120), ..Default::default() },
        ] {
            let was = of(&e);
            let text = said(&was);
            let back = parse(&text, day).unwrap_or_else(|| panic!("{text:?} reads back"));
            assert_eq!(back, was, "{text:?}");
        }
    }

    #[test]
    fn an_event_that_comes_round_again_can_be_typed_and_is_written_back_the_same_way() {
        let day = Ymd { year: 2026, month: 9, day: 20 };
        let how = |text: &str| parse(text, day).unwrap_or_else(|| panic!("{text:?} reads")).repeat;
        assert_eq!(how("Bins weekly"), Repeat::Every(Every::Week, 1));
        assert_eq!(how("Bins every week"), Repeat::Every(Every::Week, 1));
        assert_eq!(how("Rent monthly"), Repeat::Every(Every::Month, 1));
        assert_eq!(how("Standup daily at 9:30"), Repeat::Every(Every::Day, 1));
        assert_eq!(how("Birthday yearly"), Repeat::Every(Every::Year, 1));
        assert_eq!(how("Birthday annually"), Repeat::Every(Every::Year, 1));
        assert_eq!(how("Bins every other week"), Repeat::Every(Every::Week, 2));
        assert_eq!(how("Bins fortnightly"), Repeat::Every(Every::Week, 2));
        assert_eq!(how("Bins every 3 weeks"), Repeat::Every(Every::Week, 3));
        assert_eq!(how("Lunch"), Repeat::Never);
        for text in ["Bins weekly", "Bins every 3 weeks", "Rent monthly at 9:00", "Standup daily 09:30-09:45 #Work"] {
            let was = parse(text, day).unwrap_or_else(|| panic!("{text:?} reads"));
            let back = parse(&said(&was), day).unwrap_or_else(|| panic!("{:?} reads back", said(&was)));
            assert_eq!(back, was, "{:?}", said(&was));
        }
    }

    #[test]
    fn the_words_that_say_how_often_are_not_left_in_the_title() {
        let day = Ymd { year: 2026, month: 9, day: 20 };
        let title = |text: &str| parse(text, day).unwrap_or_else(|| panic!("{text:?} reads")).title;
        assert_eq!(title("Bins every other week at 7:00"), "Bins");
        assert_eq!(title("Take the bins out weekly"), "Take the bins out");
        assert_eq!(title("Every Man for Himself"), "Every Man for Himself", "a title that starts with the word is still a title");
    }

    #[test]
    fn every_weekday_means_this_coming_one_and_then_the_same_day_each_week() {
        let day = Ymd { year: 2026, month: 9, day: 20 };
        let got = parse("Gym every tuesday at 18:00", day).expect("it reads");
        assert_eq!(got.repeat, Repeat::Every(Every::Week, 1));
        assert_eq!(got.day, Ymd { year: 2026, month: 9, day: 22 }, "the next Tuesday after the 20th");
        assert_eq!(got.title, "Gym");
    }

    #[test]
    fn a_title_that_is_itself_a_time_word_is_a_known_limit_of_the_reader() {
        let day = Ymd { year: 2026, month: 9, day: 20 };
        assert_eq!(parse("Midnight", day), None, "the reader takes the whole title for a time and is left with nothing to name");
        assert!(parse("Midnight party", day).is_some_and(|d| d.minute == Some(0) && d.title == "party"));
    }

    #[test]
    fn a_calendar_nobody_could_type_back_is_left_out_of_the_words() {
        let day = Ymd { year: 2026, month: 9, day: 20 };
        let spaced = Draft { title: "Lunch".into(), day, minute: Some(720), end: None, lead: Some(DEFAULT_LEAD), calendar: "My Calendar".into(), repeat: Repeat::Never };
        assert_eq!(said(&spaced), "Lunch 12:00", "a calendar with a space in it would be read as part of the title");
        assert_eq!(parse(&said(&spaced), day).map(|d| d.title), Some("Lunch".to_string()));
    }

    fn ymd(year: i32, month: u32, day: u32) -> Ymd {
        Ymd { year, month, day }
    }

    fn draft(text: &str) -> Option<Draft> {
        parse(text, ymd(2026, 9, 11))
    }

    #[test]
    fn a_table_of_lines_becomes_drafts() {
        let base = ymd(2026, 9, 11);
        let cases: [(&str, Option<Draft>); 14] = [
            ("Dentist", Some(Draft { title: "Dentist".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 14:30", Some(Draft { title: "Dentist".into(), day: base, minute: Some(870), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 2:30pm", Some(Draft { title: "Dentist".into(), day: base, minute: Some(870), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Coffee 9am", Some(Draft { title: "Coffee".into(), day: base, minute: Some(540), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Late 12am", Some(Draft { title: "Late".into(), day: base, minute: Some(0), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Stand up 9:15 -9:30", Some(Draft { title: "Stand up".into(), day: base, minute: Some(555), end: Some(570), lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Gym 18:00-19:30", Some(Draft { title: "Gym".into(), day: base, minute: Some(1080), end: Some(1170), lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Call 10:00 1h", Some(Draft { title: "Call".into(), day: base, minute: Some(600), end: Some(660), lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Review 10:00 30m", Some(Draft { title: "Review".into(), day: base, minute: Some(600), end: Some(630), lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 14:30 tomorrow", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 12), minute: Some(870), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Ship it friday", Some(Draft { title: "Ship it".into(), day: ymd(2026, 9, 18), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Party sat 20:00 !1h", Some(Draft { title: "Party".into(), day: ymd(2026, 9, 12), minute: Some(1200), end: None, lead: Some(60), calendar: String::new(), repeat: Repeat::Never })),
            ("Pills 8:00 !10m", Some(Draft { title: "Pills".into(), day: base, minute: Some(480), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("14:30", None),
        ];
        for (line, want) in cases {
            assert_eq!(draft(line), want, "{line}");
        }
    }

    #[test]
    fn an_empty_or_nonsense_line_is_no_event() {
        assert_eq!(draft(""), None);
        assert_eq!(draft("   "), None);
        assert_eq!(draft("tomorrow"), None);
    }

    #[test]
    fn a_weekday_word_always_lands_after_the_selected_day() {
        let friday = ymd(2026, 9, 11);
        assert_eq!(weekday(friday.year, friday.month, friday.day), 4);
        let same = parse("Gym friday", friday).expect("draft");
        assert_eq!(same.day, ymd(2026, 9, 18), "the same weekday means the next one, never today");
        let over = parse("Gym monday", ymd(2026, 12, 31)).expect("draft");
        assert_eq!(over.day, ymd(2027, 1, 4), "a weekday crosses the year end");
    }

    #[test]
    fn an_absurd_length_is_words_in_the_title_and_never_overflows() {
        assert_eq!(duration("30m"), Some(30));
        assert_eq!(duration("2h30m"), Some(150));
        assert_eq!(duration(&format!("{}h", MAX_MINUTES / 60)), Some(MAX_MINUTES / 60 * 60));
        assert_eq!(duration("9000h"), None, "a year and more is not a length anyone means");
        assert_eq!(duration("71582789h"), None, "a number that would overflow the minutes is refused");
        assert_eq!(duration("4294967296m"), None, "a number too big to parse is refused");
        assert_eq!(duration("999999999h999999999m"), None);
        let d = draft("Wait 71582789h").expect("draft");
        assert_eq!(d.title, "Wait 71582789h");
        assert_eq!(d.end, None);
        let d = draft("Wait 10:00 !99999999999m").expect("draft");
        assert_eq!(d.title, "Wait !99999999999m");
        assert_eq!(d.lead, Some(DEFAULT_LEAD), "a refused lead falls back to the default");
    }

    #[test]
    fn a_length_never_pushes_an_end_past_what_a_clock_can_hold() {
        let d = draft("Long 23:59 525000m").expect("draft");
        assert_eq!(d.minute, Some(1439));
        assert_eq!(d.end, Some(1439 + 525_000));
    }

    #[test]
    fn a_bad_clock_stays_part_of_the_title() {
        let d = draft("Build 25:00").expect("draft");
        assert_eq!(d.title, "Build 25:00");
        assert_eq!(d.minute, None);
        let d = draft("Talk 10:75").expect("draft");
        assert_eq!(d.title, "Talk 10:75");
    }

    #[test]
    fn extended_absolute_relative_and_prepositional_forms() {
        let base = ymd(2026, 9, 11);
        let cases: [(&str, Option<Draft>); 47] = [
            ("Dentist 2026-09-25", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 25.09.2026", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 25.09", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 1.09", Some(Draft { title: "Dentist".into(), day: ymd(2027, 9, 1), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 25/09", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist sep 25", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 25 sep", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist september 25", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 32.09", Some(Draft { title: "Dentist 32.09".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist feb 30", Some(Draft { title: "Dentist feb 30".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist today", Some(Draft { title: "Dentist".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist day after tomorrow", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 13), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist in 2 days", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 13), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist in 2 weeks", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist in a week", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 18), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist in 0 days", Some(Draft { title: "Dentist in 0 days".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist in -1 days", Some(Draft { title: "Dentist in -1 days".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist next week", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist next monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist@monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist @monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist at monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist on monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist this monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist on 25.09", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist at tomorrow", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 12), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist at next friday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 18), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist on sep 25 @ noon", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 25), minute: Some(720), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist in 2 days at 3pm", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 13), minute: Some(900), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Meet at the cafe", Some(Draft { title: "Meet at the cafe".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Call at 3pm", Some(Draft { title: "Call".into(), day: base, minute: Some(900), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Call at 15", Some(Draft { title: "Call".into(), day: base, minute: Some(900), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Call at 15h", Some(Draft { title: "Call".into(), day: base, minute: Some(900), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Call @ 15:00", Some(Draft { title: "Call".into(), day: base, minute: Some(900), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Call @15:00", Some(Draft { title: "Call".into(), day: base, minute: Some(900), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Call at 25", Some(Draft { title: "Call at 25".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Lunch from 10 to 11", Some(Draft { title: "Lunch".into(), day: base, minute: Some(600), end: Some(660), lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Lunch 10-11", Some(Draft { title: "Lunch".into(), day: base, minute: Some(600), end: Some(660), lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Lunch noon", Some(Draft { title: "Lunch".into(), day: base, minute: Some(720), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Lunch midnight", Some(Draft { title: "Lunch".into(), day: base, minute: Some(0), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Run morning", Some(Draft { title: "Run".into(), day: base, minute: Some(540), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Run evening", Some(Draft { title: "Run".into(), day: base, minute: Some(1080), end: None, lead: Some(10), calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist nextfriday", Some(Draft { title: "Dentist nextfriday".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 26th", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 26), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 31st", Some(Draft { title: "Dentist".into(), day: ymd(2026, 10, 31), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist the 26th", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 26), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
        ];
        for (line, want) in cases {
            assert_eq!(draft(line), want, "{line}");
        }
    }

    #[test]
    fn ordinal_and_composite_forms() {
        let base = ymd(2026, 9, 11);
        let cases: [(&str, Option<Draft>); 12] = [
            ("Dentist 1st", Some(Draft { title: "Dentist".into(), day: ymd(2026, 10, 1), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 2nd", Some(Draft { title: "Dentist".into(), day: ymd(2026, 10, 2), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 3rd", Some(Draft { title: "Dentist".into(), day: ymd(2026, 10, 3), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 22nd", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 22), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist on the 26th", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 26), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist @26th", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 26), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 26th sep", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 26), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist sep 26th", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 26), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 0th", Some(Draft { title: "Dentist 0th".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 32nd", Some(Draft { title: "Dentist 32nd".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist 26nd", Some(Draft { title: "Dentist 26nd".into(), day: base, minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
            ("Dentist next monday", Some(Draft { title: "Dentist".into(), day: ymd(2026, 9, 14), minute: None, end: None, lead: None, calendar: String::new(), repeat: Repeat::Never })),
        ];
        for (line, want) in cases {
            assert_eq!(draft(line), want, "{line}");
        }
    }

    #[test]
    fn every_underspecified_form_lands_strictly_in_the_future() {
        let cases: [(&str, Ymd, Ymd); 6] = [
            ("Dentist 8th", ymd(2026, 9, 9), ymd(2026, 10, 8)),
            ("Dentist 25.09", ymd(2026, 9, 26), ymd(2027, 9, 25)),
            ("Dentist sep 25", ymd(2026, 9, 26), ymd(2027, 9, 25)),
            ("Dentist monday", ymd(2026, 9, 14), ymd(2026, 9, 21)),
            ("Dentist on monday", ymd(2026, 9, 14), ymd(2026, 9, 21)),
            ("Dentist today", ymd(2026, 9, 14), ymd(2026, 9, 14)),
        ];
        for (line, base, want_day) in cases {
            let d = parse(line, base).expect(line);
            assert_eq!(d.day, want_day, "{line}");
        }
        let past = parse("Party 2026-09-01", ymd(2026, 9, 9)).expect("draft");
        assert_eq!(past.day, ymd(2026, 9, 1), "a fully specified date is kept as written even when past");
    }

    #[test]
    fn a_hash_word_names_the_calendar_and_leaves_the_title() {
        let d = draft("Standup 9:30 #work").expect("draft");
        assert_eq!(d.title, "Standup", "the target is not part of the title");
        assert_eq!(d.calendar, "work");
        assert_eq!(d.minute, Some(570), "the rest of the line still parses");
        assert_eq!(draft("#home Groceries").expect("draft").calendar, "home", "the target may lead");
        assert_eq!(draft("Lunch").expect("draft").calendar, "", "no hash means the default calendar");
        assert_eq!(draft("Read # 3").expect("draft").title, "Read # 3", "a lone hash is just text");
        assert!(draft("#work").is_none(), "a target without a title adds nothing");
    }

    #[test]
    fn a_target_matches_a_calendar_by_prefix_without_case() {
        let names = vec!["Local".to_string(), "Work".to_string(), "Work travel".to_string()];
        assert_eq!(matching("work", &names).as_deref(), Some("Work"), "an exact name wins over a longer prefix");
        assert_eq!(matching("wo", &names).as_deref(), Some("Work"));
        assert_eq!(matching("Work t", &names).as_deref(), Some("Work travel"));
        assert_eq!(matching("lo", &names).as_deref(), Some("Local"));
        assert_eq!(matching("nope", &names), None);
        assert_eq!(matching("", &names), None);
    }
}

#[cfg(test)]
mod rough_input {
    use super::*;

    fn base() -> Ymd {
        Ymd { year: 2026, month: 9, day: 12 }
    }

    fn pieces() -> Vec<&'static str> {
        vec![
            "", " ", "\t", "\n", "0", "99", "999999999999", "-1", "1e9", ":", "::", "-", "--", "/", "@", "@@", "#", "##", "st", "th", "0th", "1st", "32nd",
            "am", "pm", "AM", "24:00", "25:61", "00:00", "0:0", "12:", ":30", "1h", "1h30", "90m", "0m", "tomorrow", "yesterday", "mon", "monday", "sept",
            "february", "feb 30", "2026-02-30", "2026-13-01", "9999-99-99", "next", "next next", "in", "in 3", "in 3 days", "every", "every day",
            "for", "for 2h", "until", "to", "at", "on", "Dentist", "Dentist 4:30", "#work", "#", "@ 5", "🎉", "Ünïcødé", "a".repeat(600).leak(),
        ]
    }

    #[test]
    fn nothing_typed_into_quick_add_can_bring_the_shell_down() {
        let parts = pieces();
        let mut parsed = 0;
        for a in &parts {
            for b in &parts {
                for text in [a.to_string(), format!("{a} {b}"), format!("{a}{b}"), format!("{b} {a} {b}")] {
                    if let Some(draft) = parse(&text, base()) {
                        parsed += 1;
                        assert!((1..=12).contains(&draft.day.month), "{text:?} landed on month {}", draft.day.month);
                        assert!((1..=31).contains(&draft.day.day), "{text:?} landed on day {}", draft.day.day);
                        assert!(draft.minute.is_none_or(|m| m < 24 * 60), "{text:?} starts at minute {:?}", draft.minute);
                        assert!(draft.end.is_none_or(|e| e < 48 * 60), "{text:?} ends at minute {:?}", draft.end);
                        assert!(!draft.title.is_empty(), "{text:?} made an event with no title");
                    }
                }
            }
        }
        assert!(parsed > 500, "the rough input really does reach the parser: {parsed} drafts");
    }
}
