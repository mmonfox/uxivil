
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ymd {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Ymd {
    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.trim().split('-');
        Some(Self { year: it.next()?.parse().ok()?, month: it.next()?.parse().ok()?, day: it.next()?.parse().ok()? })
    }
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if is_leap(y) { 29 } else { 28 },
    }
}

pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let m = m.clamp(1, 12);
    let y = if m < 3 { y - 1 } else { y };
    let sun0 = (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7);
    ((sun0 + 6) % 7) as u32
}

pub fn shift_month(y: i32, m: u32, delta: i32) -> (i32, u32) {
    let idx = y * 12 + (m as i32 - 1) + delta;
    (idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32)
}

pub fn add_days(date: Ymd, delta: i32) -> Ymd {
    let mut y = date.year;
    let mut m = date.month;
    let mut day = date.day as i32 + delta;
    loop {
        if day < 1 {
            let (py, pm) = shift_month(y, m, -1);
            y = py;
            m = pm;
            day += days_in_month(y, m) as i32;
        } else {
            let len = days_in_month(y, m) as i32;
            if day > len {
                day -= len;
                let (ny, nm) = shift_month(y, m, 1);
                y = ny;
                m = nm;
            } else {
                break;
            }
        }
    }
    Ymd { year: y, month: m, day: day as u32 }
}

pub fn counted(n: usize, singular: &str, plural: &str) -> String {
    if n == 1 { format!("1 {singular}") } else { format!("{n} {plural}") }
}

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
pub const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub date: Ymd,
    pub day: u32,
    pub outside: bool,
    pub today: bool,
    pub weekend: bool,
}

pub fn grid(y: i32, m: u32, today: Option<Ymd>) -> Vec<Cell> {
    let first = weekday(y, m, 1);
    let n = days_in_month(y, m);
    let (py, pm) = shift_month(y, m, -1);
    let (ny, nm) = shift_month(y, m, 1);
    let pn = days_in_month(py, pm);
    let mut cells = Vec::with_capacity(42);
    for i in 0..first {
        let day = pn - first + 1 + i;
        cells.push(Cell { date: Ymd { year: py, month: pm, day }, day, outside: true, today: false, weekend: i >= 5 });
    }
    for d in 1..=n {
        let wd = (first + d - 1) % 7;
        let is_today = today.map(|t| t.year == y && t.month == m && t.day == d).unwrap_or(false);
        cells.push(Cell { date: Ymd { year: y, month: m, day: d }, day: d, outside: false, today: is_today, weekend: wd >= 5 });
    }
    let mut d = 1;
    while cells.len() < 42 {
        let wd = (cells.len() % 7) as u32;
        cells.push(Cell { date: Ymd { year: ny, month: nm, day: d }, day: d, outside: true, today: false, weekend: wd >= 5 });
        d += 1;
    }
    cells
}

pub fn iso_week(y: i32, m: u32, d: u32) -> u32 {
    let doy = (1..m).map(|mm| days_in_month(y, mm)).sum::<u32>() + d;
    let wd = weekday(y, m, d) + 1;
    let w = (doy as i32 - wd as i32 + 10) / 7;
    if w < 1 {
        iso_week(y - 1, 12, 31)
    } else if w == 53 && weekday(y, 1, 1) != 3 && !(is_leap(y) && weekday(y, 1, 1) == 2) {
        1
    } else {
        w as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sept_2026_starts_tuesday() {
        assert_eq!(weekday(2026, 9, 1), 1);
        assert_eq!(weekday(2026, 9, 5), 5);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(iso_week(2026, 9, 5), 36);
    }

    #[test]
    fn add_days_crosses_month_and_year_boundaries() {
        assert_eq!(add_days(Ymd { year: 2026, month: 1, day: 31 }, 1), Ymd { year: 2026, month: 2, day: 1 });
        assert_eq!(add_days(Ymd { year: 2026, month: 3, day: 1 }, -1), Ymd { year: 2026, month: 2, day: 28 });
        assert_eq!(add_days(Ymd { year: 2026, month: 12, day: 31 }, 1), Ymd { year: 2027, month: 1, day: 1 });
        assert_eq!(add_days(Ymd { year: 2027, month: 1, day: 1 }, -1), Ymd { year: 2026, month: 12, day: 31 });
        assert_eq!(add_days(Ymd { year: 2024, month: 2, day: 28 }, 1), Ymd { year: 2024, month: 2, day: 29 }, "leap day");
        assert_eq!(add_days(Ymd { year: 2026, month: 6, day: 15 }, 40), Ymd { year: 2026, month: 7, day: 25 });
        assert_eq!(add_days(Ymd { year: 2026, month: 6, day: 15 }, 0), Ymd { year: 2026, month: 6, day: 15 });
    }

    #[test]
    fn counted_picks_singular_or_plural() {
        assert_eq!(counted(0, "event found", "events found"), "0 events found");
        assert_eq!(counted(1, "event found", "events found"), "1 event found");
        assert_eq!(counted(3, "event found", "events found"), "3 events found");
    }
}
