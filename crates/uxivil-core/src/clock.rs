use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

use crate::calendar::Ymd;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Clock {
    pub time: String,
    pub date: String,
    pub today: Option<Ymd>,
    pub minute: Option<u32>,
    pub times: Vec<String>,
    pub dates: Vec<String>,
}

const MMSS_CAP: u64 = 99 * 60 + 59;
const OFFSET_UNKNOWN: i32 = i32::MIN;
static OFFSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(OFFSET_UNKNOWN);

pub fn minutes_east(z: &str) -> Option<i32> {
    let z = z.trim();
    let (sign, rest) = match z.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, z.strip_prefix('+').unwrap_or(z)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() < 4 {
        return None;
    }
    let (h, m) = (digits[0..2].parse::<i32>().ok()?, digits[2..4].parse::<i32>().ok()?);
    (h < 24 && m < 60).then_some(sign * (h * 60 + m))
}

pub fn local_offset() -> Option<i32> {
    match OFFSET.load(std::sync::atomic::Ordering::Relaxed) {
        OFFSET_UNKNOWN => None,
        minutes => Some(minutes),
    }
}

static ZONE: std::sync::Mutex<Option<crate::zone::Zone>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone)]
pub enum East {
    Fixed(i32),
    Zone(crate::zone::Zone),
}

impl Default for East {
    fn default() -> Self {
        East::Fixed(0)
    }
}

impl East {
    pub fn at_utc(&self, day: Ymd, minute: u32) -> i32 {
        match self {
            East::Fixed(minutes) => *minutes,
            East::Zone(zone) => zone.east_at(unix_of_utc(day, minute / 60, minute % 60, 0)),
        }
    }
}

pub fn east() -> East {
    match ZONE.lock().ok().and_then(|held| held.clone()) {
        Some(zone) if zone.shifts() => East::Zone(zone),
        _ => East::Fixed(local_offset().unwrap_or(0)),
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn local_day(unix: u64, east: &East) -> Ymd {
    let (day, hour, minute, _) = utc_of_unix(unix);
    let shifted = unix as i64 + 60 * east.at_utc(day, hour * 60 + minute) as i64;
    utc_of_unix(shifted.max(0) as u64).0
}

pub fn mmss(secs: u64) -> String {
    let secs = secs.min(MMSS_CAP);
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub fn age(secs: u64) -> String {
    if secs < 60 {
        "now".into()
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86_400 {
        format!("{}h", secs / 3600)
    } else {
        format!("{}d", secs / 86_400)
    }
}

pub fn uptime_text(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, (secs / 3600) % 24, (secs / 60) % 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else {
        format!("{h}h {m:02}m")
    }
}

pub fn hhmm(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60 % 24, minute % 60)
}

pub fn secs_short(ms: u64) -> String {
    format!("{}.{}s", ms / 1000, (ms % 1000) / 100)
}

pub fn utc_of_unix(unix: u64) -> (Ymd, u32, u32, u32) {
    let secs = unix % 86_400;
    let mut left = unix / 86_400;
    let mut year = 1970;
    loop {
        let len = if crate::calendar::is_leap(year) { 366 } else { 365 };
        if left < len {
            break;
        }
        left -= len;
        year += 1;
    }
    let mut month = 1;
    while left >= crate::calendar::days_in_month(year, month) as u64 {
        left -= crate::calendar::days_in_month(year, month) as u64;
        month += 1;
    }
    (Ymd { year, month, day: left as u32 + 1 }, (secs / 3600) as u32, (secs % 3600 / 60) as u32, (secs % 60) as u32)
}

pub fn unix_of_utc(day: Ymd, hour: u32, minute: u32, second: u32) -> i64 {
    let year = day.year - i32::from(day.month <= 2);
    let era = year.div_euclid(400);
    let yoe = (year - era * 400) as i64;
    let month = day.month as i64;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day.day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era as i64 * 146_097 + doe - 719_468;
    days * 86_400 + hour as i64 * 3600 + minute as i64 * 60 + second as i64
}

pub fn stamp_utc(day: Ymd, hour: u32, minute: u32, second: u32) -> String {
    format!("{:04}{:02}{:02}T{hour:02}{minute:02}{second:02}Z", day.year, day.month, day.day)
}

async fn probe(time_fmt: &str, date_fmt: &str) -> Clock {
    let mut parts: Vec<&str> = vec![time_fmt, date_fmt, "%Y-%m-%d"];
    parts.extend(crate::config::TIME_FORMATS);
    parts.extend(crate::config::DATE_FORMATS);
    parts.push("%H %M");
    parts.push("%z");
    let arg = format!("+{}", parts.join("%n"));
    let s = crate::poll::cmd("date", &[&arg]).await.unwrap_or_default();
    let lines: Vec<String> = s.lines().map(str::to_string).collect();
    let at = |i: usize| lines.get(i).cloned().unwrap_or_default();
    let n = crate::config::TIME_FORMATS.len();
    if let Some(minutes) = lines.last().and_then(|z| minutes_east(z)) {
        OFFSET.store(minutes, std::sync::atomic::Ordering::Relaxed);
    }
    if let Ok(mut held) = ZONE.lock() {
        *held = crate::zone::load();
    }
    Clock {
        time: at(0),
        date: at(1),
        today: lines.get(2).and_then(|d| Ymd::parse(d)),
        times: (0..n).map(|i| at(3 + i)).collect(),
        dates: (0..crate::config::DATE_FORMATS.len()).map(|i| at(3 + n + i)).collect(),
        minute: minute_of_day(&at(3 + n + crate::config::DATE_FORMATS.len())),
    }
}

pub fn minute_of_day(hm: &str) -> Option<u32> {
    let mut it = hm.split_whitespace().map(|p| p.parse::<u32>().ok());
    let (h, m) = (it.next()??, it.next()??);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn until_next_minute() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let into_minute = now.as_secs() % 60;
    Duration::from_secs(60 - into_minute) - Duration::from_millis(now.subsec_millis() as u64) + Duration::from_millis(150)
}

pub fn spawn() -> watch::Receiver<Clock> {
    let (tx, rx) = watch::channel(Clock::default());
    tokio::spawn(async move {
        loop {
            let cfg = crate::config::load();
            let ticking = cfg.time_format.contains("%S");
            let c = probe(&cfg.time_format, &cfg.date_format).await;
            if tx.send(c).is_err() {
                break;
            }
            tokio::time::sleep(if ticking { Duration::from_secs(1) } else { until_next_minute() }).await;
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_written_the_way_date_prints_it_becomes_minutes_east_of_utc() {
        assert_eq!(minutes_east("+0300"), Some(180));
        assert_eq!(minutes_east("-0500"), Some(-300));
        assert_eq!(minutes_east("+0000"), Some(0));
        assert_eq!(minutes_east("+0545"), Some(345), "half-hour and quarter-hour zones are real places");
        assert_eq!(minutes_east(" +0200\n"), Some(120));
        assert_eq!(minutes_east("+2500"), None, "and what is not an offset is refused rather than guessed");
        assert_eq!(minutes_east("+03"), None);
        assert_eq!(minutes_east(""), None);
        assert_eq!(minutes_east("CEST"), None);
    }

    #[test]
    fn the_local_day_turns_at_local_midnight_not_at_utc_midnight() {
        let oct = |day| Ymd { year: 2026, month: 10, day };
        let at = |day, hour, minute| unix_of_utc(oct(day), hour, minute, 0) as u64;
        assert_eq!(local_day(at(4, 20, 59), &East::Fixed(180)), oct(4));
        assert_eq!(local_day(at(4, 21, 0), &East::Fixed(180)), oct(5), "Helsinki is past midnight while UTC is not");
        assert_eq!(local_day(at(4, 2, 0), &East::Fixed(-300)), oct(3), "and a place west of UTC is still on yesterday");
        assert_eq!(local_day(at(4, 12, 0), &East::Fixed(0)), oct(4));
    }

    #[test]
    fn a_duration_reads_as_minutes_and_seconds_and_stops_at_the_cap() {
        assert_eq!(mmss(0), "0:00");
        assert_eq!(mmss(59), "0:59");
        assert_eq!(mmss(300), "5:00");
        assert_eq!(mmss(MMSS_CAP), "99:59");
        assert_eq!(mmss(MMSS_CAP + 1_000), "99:59", "a runaway duration never widens the field");
    }

    #[test]
    fn an_age_climbs_one_unit_at_a_time() {
        assert_eq!(age(0), "now");
        assert_eq!(age(59), "now");
        assert_eq!(age(60), "1m");
        assert_eq!(age(3_599), "59m");
        assert_eq!(age(3_600), "1h");
        assert_eq!(age(86_399), "23h");
        assert_eq!(age(86_400), "1d");
    }

    #[test]
    fn an_uptime_drops_the_minutes_once_it_has_days() {
        assert_eq!(uptime_text(0), "0h 00m");
        assert_eq!(uptime_text(3_660), "1h 01m");
        assert_eq!(uptime_text(90_000), "1d 1h");
    }

    #[test]
    fn a_minute_of_the_day_reads_as_a_wall_clock_and_wraps_past_midnight() {
        assert_eq!(hhmm(0), "00:00");
        assert_eq!(hhmm(9 * 60 + 5), "09:05");
        assert_eq!(hhmm(24 * 60 + 30), "00:30");
    }

    #[test]
    fn a_millisecond_setting_reads_to_one_decimal() {
        assert_eq!(secs_short(2_200), "2.2s");
        assert_eq!(secs_short(0), "0.0s");
        assert_eq!(secs_short(10_050), "10.0s");
    }

    #[test]
    fn a_unix_second_splits_into_a_utc_date_and_a_time() {
        assert_eq!(utc_of_unix(0), (Ymd { year: 1970, month: 1, day: 1 }, 0, 0, 0));
        assert_eq!(utc_of_unix(1_757_592_000), (Ymd { year: 2025, month: 9, day: 11 }, 12, 0, 0));
        let (day, h, m, s) = utc_of_unix(1_757_592_000);
        assert_eq!(stamp_utc(day, h, m, s), "20250911T120000Z");
    }

    #[test]
    fn a_stamp_is_the_one_ics_utc_spelling() {
        let day = Ymd { year: 2026, month: 8, day: 31 };
        assert_eq!(stamp_utc(day, 0, 0, 0), "20260831T000000Z");
        assert_eq!(stamp_utc(day, 23, 59, 59), "20260831T235959Z");
    }
}
