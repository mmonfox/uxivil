use std::path::Path;

use super::{ord, parse, Event};
use crate::calendar::{add_days, days_in_month, weekday, Ymd};
use crate::calendars::{self, Kind, Source};

fn read(path: &Path, from: Ymd, to: Ymd, source: &Source, out: &mut Vec<Event>) {
    let Ok(text) = std::fs::read_to_string(path) else { return };
    let local = source.app == crate::local::NAME;
    for mut e in parse(&text, from, to) {
        e.calendar = source.app.clone();
        e.local = local;
        out.push(e);
    }
}

pub fn month_range(year: i32, month: u32) -> (Ymd, Ymd) {
    let first = Ymd { year, month, day: 1 };
    let last = Ymd { year, month, day: days_in_month(year, month) };
    let lead = weekday(year, month, 1);
    let from = if lead == 0 { first } else { back_days(first, lead) };
    (from, add_days(last, (6 - weekday(year, month, last.day)) as i32))
}

fn back_days(d: Ymd, n: u32) -> Ymd {
    let mut out = d;
    for _ in 0..n {
        if out.day > 1 {
            out.day -= 1;
        } else if out.month > 1 {
            out = Ymd { year: out.year, month: out.month - 1, day: days_in_month(out.year, out.month - 1) };
        } else {
            out = Ymd { year: out.year - 1, month: 12, day: 31 };
        }
    }
    out
}

pub fn load(sources: &[Source], year: i32, month: u32) -> Vec<Event> {
    let (from, to) = month_range(year, month);
    let mut out = Vec::new();
    for s in sources {
        match s.kind {
            Kind::Ics => read(&s.path, from, to, s, &mut out),
            Kind::Vdir => {
                if let Ok(entries) = std::fs::read_dir(&s.path) {
                    for e in entries.flatten() {
                        let p = e.path();
                        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ics")) {
                            read(&p, from, to, s, &mut out);
                        }
                    }
                }
            }
            Kind::Sqlite => {}
        }
    }
    order(&mut out);
    out
}

pub fn order(list: &mut Vec<Event>) {
    list.sort_by_key(|e| (ord(e.day), e.minute.is_some(), e.minute.unwrap_or(0), e.summary.clone(), e.uid.clone()));
    list.dedup();
}

pub fn month(year: i32, month: u32) -> Vec<Event> {
    let mut out = load(&calendars::detect(), year, month);
    out.extend(crate::caldav::cached(year, month));
    order(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(year: i32, month: u32, day: u32) -> Ymd {
        Ymd { year, month, day }
    }

    #[test]
    fn a_month_window_covers_the_leading_and_trailing_week_days() {
        let (from, to) = month_range(2026, 9);
        assert_eq!(weekday(from.year, from.month, from.day), 0);
        assert_eq!(weekday(to.year, to.month, to.day), 6);
        assert!(ord(from) <= ord(ymd(2026, 9, 1)));
        assert!(ord(to) >= ord(ymd(2026, 9, 30)));
    }
}
