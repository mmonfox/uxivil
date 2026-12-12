mod edit;
mod load;
mod parse;
mod stamp;

pub use edit::{carrying, without_day, without_day_east};
pub use load::{load, month, month_range, order};
pub use parse::parse;
pub use stamp::{only, stamped, stamped_at, tag_at, unwrapped, without, CALENDAR, ETAG, HREF};

use crate::calendar::Ymd;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Never,
    Every(Every, u32),
    Other,
}

impl Every {
    pub const ALL: [Every; 4] = [Every::Day, Every::Week, Every::Month, Every::Year];

    pub fn freq(self) -> &'static str {
        match self {
            Every::Day => "DAILY",
            Every::Week => "WEEKLY",
            Every::Month => "MONTHLY",
            Every::Year => "YEARLY",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Every::Day => "day",
            Every::Week => "week",
            Every::Month => "month",
            Every::Year => "year",
        }
    }

    pub fn plainly(self) -> &'static str {
        match self {
            Every::Day => "daily",
            Every::Week => "weekly",
            Every::Month => "monthly",
            Every::Year => "yearly",
        }
    }
}

impl Repeat {
    pub fn rule(self) -> Option<String> {
        match self {
            Repeat::Every(every, 1) => Some(format!("FREQ={}", every.freq())),
            Repeat::Every(every, n) => Some(format!("FREQ={};INTERVAL={n}", every.freq())),
            _ => None,
        }
    }

    pub fn said(self) -> Option<String> {
        match self {
            Repeat::Every(every, 1) => Some(every.plainly().to_string()),
            Repeat::Every(every, n) => Some(format!("every {n} {}s", every.word())),
            _ => None,
        }
    }

    pub fn ever(self) -> bool {
        self != Repeat::Never
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Event {
    pub day: Ymd,
    pub minute: Option<u32>,
    pub end: Option<u32>,
    pub summary: String,
    pub uid: String,
    pub lead: Option<u32>,
    pub calendar: String,
    pub local: bool,
    pub href: Option<String>,
    pub repeat: Repeat,
}

pub const DEFAULT_LEAD: u32 = 10;
pub const MINUTES_A_DAY: i64 = 24 * 60;

impl Event {
    pub fn at(&self) -> i64 {
        ord(self.day) * MINUTES_A_DAY + self.minute.unwrap_or(0) as i64
    }

    pub fn lead_minutes(&self) -> Option<u32> {
        self.minute?;
        Some(self.lead.unwrap_or(DEFAULT_LEAD))
    }

    pub fn repeats(&self) -> bool {
        self.repeat.ever()
    }

    pub fn removable(&self) -> bool {
        self.local || self.href.is_some()
    }

    pub fn span(&self) -> String {
        let Some(start) = self.minute else { return "All day".to_string() };
        match self.end.filter(|e| *e != start) {
            Some(end) => format!("{}–{}", crate::clock::hhmm(start), crate::clock::hhmm(end)),
            None => crate::clock::hhmm(start),
        }
    }
}

pub fn ord(d: Ymd) -> i64 {
    let (y, m) = if d.month <= 2 { (d.year - 1, d.month + 12) } else { (d.year, d.month) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m as i32 - 3) + 2) / 5 + d.day as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era as i64 * 146_097 + doe as i64
}
