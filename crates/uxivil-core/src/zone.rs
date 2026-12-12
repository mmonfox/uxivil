
use crate::calendar::{days_in_month, weekday, Ymd};

type Shift = (i64, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct When {
    month: u32,
    week: u32,
    weekday: u32,
    secs: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Rule {
    east: i32,
    summer: Option<(i32, When, When)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Zone {
    shifts: Vec<Shift>,
    first: i32,
    rule: Option<Rule>,
}

pub fn load() -> Option<Zone> {
    read(&std::fs::read("/etc/localtime").ok()?)
}

pub fn read(bytes: &[u8]) -> Option<Zone> {
    let version = *bytes.get(4)?;
    let block = match version {
        b'2' | b'3' | b'4' => 20 + past(bytes, 20, 4)?,
        _ => 0,
    };
    let wide = block > 0;
    let counts = head(bytes, block)?;
    let [_, _, leapcnt, timecnt, typecnt, _] = counts;
    let size = if wide { 8 } else { 4 };
    let at = block + 44;
    let times: Vec<i64> = (0..timecnt).map(|i| number(bytes, at + i * size, size)).collect::<Option<_>>()?;
    let marks = at + timecnt * size;
    let kinds = bytes.get(marks..marks + timecnt)?;
    let infos = marks + timecnt;
    let kept: Vec<(i32, bool)> = (0..typecnt)
        .map(|i| Some(((number(bytes, infos + i * 6, 4)? / 60) as i32, *bytes.get(infos + i * 6 + 4)? != 0)))
        .collect::<Option<_>>()?;
    let tail = infos + typecnt * 6 + counts[5] + leapcnt * (size + 4) + counts[1] + counts[0];
    let rule = wide.then(|| footer(bytes.get(tail..)?)).flatten();
    let shifts: Vec<Shift> = times.iter().zip(kinds).filter_map(|(at, kind)| Some((*at, kept.get(*kind as usize)?.0))).collect();
    let first = kept.iter().find(|(_, summer)| !summer).or(kept.first()).map(|(east, _)| *east).unwrap_or(0);
    Some(Zone { shifts, first, rule })
}

impl Zone {
    pub fn east_at(&self, unix: i64) -> i32 {
        let last = self.shifts.last();
        if let (Some(rule), true) = (&self.rule, last.is_none_or(|(at, _)| unix >= *at)) {
            return rule.east_at(unix);
        }
        match self.shifts.partition_point(|(at, _)| *at <= unix) {
            0 => self.first,
            i => self.shifts[i - 1].1,
        }
    }

    pub fn shifts(&self) -> bool {
        self.rule.as_ref().is_some_and(|r| r.summer.is_some()) || self.shifts.iter().any(|(_, east)| *east != self.first)
    }
}

impl Rule {
    fn east_at(&self, unix: i64) -> i32 {
        let Some((summer, from, to)) = &self.summer else { return self.east };
        let year = crate::clock::utc_of_unix(unix.max(0) as u64).0.year;
        let (starts, ends) = (from.unix_in(year, self.east), to.unix_in(year, *summer));
        let inside = match starts <= ends {
            true => unix >= starts && unix < ends,
            false => unix >= starts || unix < ends,
        };
        if inside {
            *summer
        } else {
            self.east
        }
    }
}

impl When {
    fn unix_in(&self, year: i32, east: i32) -> i64 {
        let day = self.day_in(year);
        crate::clock::unix_of_utc(day, 0, 0, 0) + self.secs as i64 - east as i64 * 60
    }

    fn day_in(&self, year: i32) -> Ymd {
        let month = self.month.clamp(1, 12);
        let length = days_in_month(year, month);
        let sunday_first = |d: u32| (weekday(year, month, d) + 1) % 7;
        let first = (1..=7).find(|d| sunday_first(*d) == self.weekday).unwrap_or(1);
        let day = first + (self.week.clamp(1, 5) - 1) * 7;
        Ymd { year, month, day: if day > length { day - 7 } else { day } }
    }
}

fn head(bytes: &[u8], at: usize) -> Option<[usize; 6]> {
    if bytes.get(at..at + 4)? != b"TZif" {
        return None;
    }
    let mut out = [0usize; 6];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = number(bytes, at + 20 + i * 4, 4)? as usize;
    }
    Some(out)
}

fn past(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    let [isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt] = head(bytes, at - 20)?;
    Some(24 + timecnt * (size + 1) + typecnt * 6 + charcnt + leapcnt * (size + 4) + isstdcnt + isutcnt)
}

fn number(bytes: &[u8], at: usize, size: usize) -> Option<i64> {
    let slice = bytes.get(at..at + size)?;
    Some(slice.iter().fold(if slice[0] & 0x80 != 0 { -1i64 } else { 0 }, |n, b| (n << 8) | *b as i64))
}

fn footer(bytes: &[u8]) -> Option<Rule> {
    let text = std::str::from_utf8(bytes).ok()?;
    posix(text.trim_matches('\n').trim())
}

fn posix(text: &str) -> Option<Rule> {
    let (_, rest) = name(text)?;
    let (east, rest) = offset(rest)?;
    if rest.is_empty() {
        return Some(Rule { east, summer: None });
    }
    let (_, rest) = name(rest)?;
    let (summer, rest) = match offset(rest) {
        Some((east, rest)) => (east, rest),
        None => (east + 60, rest),
    };
    let mut parts = rest.strip_prefix(',')?.split(',');
    let from = when(parts.next()?)?;
    let to = when(parts.next()?)?;
    Some(Rule { east, summer: Some((summer, from, to)) })
}

fn name(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text.strip_prefix('<') {
        let at = rest.find('>')?;
        return Some((&rest[..at], &rest[at + 1..]));
    }
    let at = text.find(|c: char| !c.is_ascii_alphabetic())?;
    (at >= 3).then(|| text.split_at(at))
}

fn offset(text: &str) -> Option<(i32, &str)> {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (1, rest),
        None => (-1, text.strip_prefix('+').unwrap_or(text)),
    };
    let (secs, rest) = clock_parts(rest)?;
    Some((sign * secs / 60, rest))
}

fn clock_parts(text: &str) -> Option<(i32, &str)> {
    let mut secs = 0;
    let mut rest = text;
    for (i, scale) in [3600, 60, 1].into_iter().enumerate() {
        if i > 0 {
            match rest.strip_prefix(':') {
                Some(more) => rest = more,
                None => break,
            }
        }
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return None;
        }
        secs += digits.parse::<i32>().ok()? * scale;
        rest = &rest[digits.len()..];
    }
    Some((secs, rest))
}

fn when(text: &str) -> Option<When> {
    let (date, time) = text.split_once('/').unwrap_or((text, "2"));
    let mut parts = date.strip_prefix('M')?.split('.');
    let month = parts.next()?.parse().ok()?;
    let week = parts.next()?.parse().ok()?;
    let weekday = parts.next()?.parse().ok()?;
    let (secs, negative) = match time.strip_prefix('-') {
        Some(rest) => (clock_parts(rest)?.0, true),
        None => (clock_parts(time.strip_prefix('+').unwrap_or(time))?.0, false),
    };
    (month <= 12 && weekday <= 6).then_some(When { month, week, weekday, secs: if negative { -secs } else { secs } })
}

#[cfg(test)]
pub(crate) fn zone_file(name: &str) -> Option<Vec<u8>> {
    let dirs = std::env::var("TZDIR").into_iter().chain(["/usr/share/zoneinfo".to_string(), "/etc/zoneinfo".to_string()]);
    dirs.into_iter().find_map(|dir| std::fs::read(std::path::Path::new(&dir).join(name)).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn helsinki() -> Zone {
        read(&zone_file("Europe/Helsinki").expect("a zone database is installed")).expect("a zone file reads")
    }

    #[test]
    fn a_posix_rule_says_which_offsets_a_zone_swaps_between_and_when() {
        let rule = posix("EET-2EEST,M3.5.0/3,M10.5.0/4").expect("Helsinki");
        assert_eq!(rule.east, 120, "EET is two hours east, though POSIX writes it as -2");
        let (summer, from, to) = rule.summer.expect("it keeps summer time");
        assert_eq!(summer, 180, "a summer name with no offset of its own is an hour ahead");
        assert_eq!(from, When { month: 3, week: 5, weekday: 0, secs: 3 * 3600 });
        assert_eq!(to, When { month: 10, week: 5, weekday: 0, secs: 4 * 3600 });
        assert_eq!(posix("UTC0"), Some(Rule { east: 0, summer: None }));
        assert_eq!(posix("<+07>-7"), Some(Rule { east: 420, summer: None }), "a zone with no letters for a name");
        assert_eq!(posix("IST-2IDT,M3.4.4/26,M10.5.0"), posix("IST-2IDT,M3.4.4/26,M10.5.0/2"), "two in the morning is the hour a rule means when it says none");
        assert_eq!(posix("EST5EDT,M3.2.0,M11.1.0").map(|r| r.east), Some(-300), "west of Greenwich is negative here and positive in POSIX");
        assert_eq!(posix("nonsense"), None);
    }

    #[test]
    fn the_last_weekday_of_a_month_is_the_last_one_there_is() {
        let march = When { month: 3, week: 5, weekday: 0, secs: 0 };
        assert_eq!(march.day_in(2026), Ymd { year: 2026, month: 3, day: 29 }, "the last Sunday in March 2026");
        assert_eq!(march.day_in(2027), Ymd { year: 2027, month: 3, day: 28 });
        let second = When { month: 3, week: 2, weekday: 0, secs: 0 };
        assert_eq!(second.day_in(2026), Ymd { year: 2026, month: 3, day: 8 }, "the second Sunday");
        let first_friday = When { month: 5, week: 1, weekday: 5, secs: 0 };
        assert_eq!(first_friday.day_in(2026), Ymd { year: 2026, month: 5, day: 1 });
    }

    #[test]
    fn an_installed_zone_file_reads_back() {
        let zone = helsinki();
        assert!(zone.shifts(), "Helsinki keeps summer time");
        assert_eq!(zone.east_at(1_789_866_000), 180, "September is three hours east");
        assert_eq!(zone.east_at(1_793_000_000), 120, "November is two");
        assert_eq!(zone.east_at(1_772_000_000), 120, "and so is February");
    }

    #[test]
    fn every_offset_matches_what_the_system_says_the_same_zone_was_at_the_same_moment() {
        const WHEN: [i64; 10] = [0, 1_000_000_000, 1_772_000_000, 1_774_400_000, 1_789_866_000, 1_793_000_000, 1_800_000_000, 2_150_000_000, 2_500_000_000, 3_000_000_000];
        const ZONES: [(&str, [i32; 10]); 7] = [
            ("Europe/Helsinki", [120, 180, 120, 120, 180, 120, 120, 120, 120, 120]),
            ("America/New_York", [-300, -240, -300, -240, -240, -240, -300, -300, -240, -300]),
            ("Australia/Sydney", [600, 600, 660, 660, 600, 660, 660, 660, 660, 660]),
            ("Asia/Kolkata", [330; 10]),
            ("Pacific/Chatham", [765, 765, 825, 825, 765, 825, 825, 825, 825, 825]),
            ("Africa/Cairo", [120, 180, 120, 120, 180, 180, 120, 120, 120, 120]),
            ("America/Santiago", [-180, -240, -180, -180, -180, -180, -180, -180, -180, -180]),
        ];
        let mut looked = 0;
        for (zone, expected) in ZONES {
            let Some(bytes) = zone_file(zone) else { continue };
            let held = read(&bytes).unwrap_or_else(|| panic!("{zone} reads"));
            looked += 1;
            let got: Vec<i32> = WHEN.iter().map(|unix| held.east_at(*unix)).collect();
            assert_eq!(got, expected.to_vec(), "{zone}");
        }
        assert!(looked > 0, "this machine keeps no zone database to check against");
    }

    #[test]
    fn a_zone_that_never_changes_answers_the_same_for_every_moment() {
        let Some(bytes) = zone_file("UTC") else { return };
        let zone = read(&bytes).expect("UTC reads");
        assert!(!zone.shifts());
        assert_eq!(zone.east_at(0), 0);
        assert_eq!(zone.east_at(1_793_000_000), 0);
    }

    #[test]
    fn what_is_not_a_zone_file_is_refused_rather_than_read_as_one() {
        assert_eq!(read(b""), None);
        assert_eq!(read(b"TZif"), None);
        assert_eq!(read(&[0u8; 200]), None);
        assert_eq!(read(b"TZif2"), None, "a header that stops before its counts");
        assert_eq!(read(b"tzif2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0"), None, "and something that is not one at all");
    }

    #[test]
    fn a_file_from_before_the_second_version_is_still_a_file() {
        let Some(bytes) = zone_file("Europe/Helsinki") else { return };
        let head = past(&bytes, 20, 4).expect("the first block is measurable");
        let mut old = bytes[..20 + head].to_vec();
        old[4] = b'\0';
        let zone = read(&old).expect("a version one file reads");
        assert_eq!(zone.east_at(1_789_866_000), 180, "September, from the four-byte table");
        assert_eq!(zone.east_at(1_793_000_000), 120, "and November");
        assert!(zone.shifts());
    }
}
