use std::path::PathBuf;
use std::time::Duration;

use tokio::sync::watch;

use crate::calendar::Ymd;
use crate::events::{ord, Event, MINUTES_A_DAY};

pub const EVERY: Duration = Duration::from_secs(30);
pub const KEEP_DAYS: i64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub day: Ymd,
    pub minute: u32,
}

impl Now {
    pub fn at(self) -> i64 {
        ord(self.day) * MINUTES_A_DAY + self.minute as i64
    }
}

pub fn path() -> PathBuf {
    crate::config::state_path("reminded")
}

pub fn key(e: &Event) -> String {
    let id = if e.uid.is_empty() { e.summary.as_str() } else { e.uid.as_str() };
    format!("{id} {}", e.at())
}

pub fn parse(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

pub fn prune(fired: Vec<String>, now: Now) -> Vec<String> {
    let floor = now.at() - KEEP_DAYS * MINUTES_A_DAY;
    fired
        .into_iter()
        .filter(|line| match line.rsplit_once(' ').and_then(|(_, at)| at.parse::<i64>().ok()) {
            Some(at) => at >= floor,
            None => false,
        })
        .collect()
}

pub fn due<'a>(events: &'a [Event], now: Now, fired: &[String]) -> Vec<&'a Event> {
    let at = now.at();
    events
        .iter()
        .filter(|e| match e.lead_minutes() {
            Some(lead) => {
                let start = e.at();
                at >= start - lead as i64 && at <= start && !fired.iter().any(|f| *f == key(e))
            }
            None => false,
        })
        .collect()
}

pub fn body(e: &Event) -> String {
    if e.calendar.is_empty() {
        e.span()
    } else {
        format!("{} · {}", e.span(), e.calendar)
    }
}

fn load() -> Vec<String> {
    parse(&std::fs::read_to_string(path()).unwrap_or_default())
}

async fn save(lines: &[String]) {
    crate::store::write(path(), lines.join("\n") + "\n").await;
}

async fn clock_now() -> Option<Now> {
    let out = crate::poll::cmd("date", &["+%Y-%m-%d%n%H%n%M"]).await?;
    let mut lines = out.lines();
    let day = Ymd::parse(lines.next()?)?;
    let hour: u32 = lines.next()?.trim().parse().ok()?;
    let minute: u32 = lines.next()?.trim().parse().ok()?;
    Some(Now { day, minute: hour * 60 + minute })
}

pub fn spawn() -> watch::Receiver<u32> {
    let (tx, rx) = watch::channel(0);
    tokio::spawn(async move {
        let mut count = 0u32;
        loop {
            if let Some(now) = clock_now().await {
                let (y, m) = (now.day.year, now.day.month);
                let events = tokio::task::spawn_blocking(move || crate::events::month(y, m)).await.unwrap_or_default();
                let mut fired = prune(load(), now);
                let mut posted = Vec::new();
                for e in due(&events, now, &fired) {
                    crate::notify::post(&e.summary, &body(e));
                    posted.push(key(e));
                }
                if !posted.is_empty() {
                    fired.extend(posted);
                    save(&fired).await;
                    count = count.wrapping_add(1);
                    if tx.send(count).is_err() {
                        break;
                    }
                }
            }
            tokio::time::sleep(EVERY).await;
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(year: i32, month: u32, day: u32) -> Ymd {
        Ymd { year, month, day }
    }

    fn event(minute: Option<u32>, lead: Option<u32>) -> Event {
        Event { day: ymd(2026, 9, 11), minute, lead, summary: "Dentist".into(), uid: "a@local".into(), calendar: "Local".into(), ..Default::default() }
    }

    fn now(minute: u32) -> Now {
        Now { day: ymd(2026, 9, 11), minute }
    }

    #[test]
    fn a_reminder_fires_inside_its_lead_and_not_before_or_after() {
        let list = [event(Some(600), None)];
        assert!(due(&list, now(580), &[]).is_empty(), "twenty minutes out is too early");
        assert_eq!(due(&list, now(590), &[]).len(), 1, "exactly at the lead");
        assert_eq!(due(&list, now(595), &[]).len(), 1);
        assert_eq!(due(&list, now(600), &[]).len(), 1, "the start itself still reminds");
        assert!(due(&list, now(601), &[]).is_empty(), "a minute late is a missed reminder");
    }

    #[test]
    fn an_all_day_event_never_reminds_and_an_alarm_sets_its_own_lead() {
        assert!(due(&[event(None, Some(10))], now(0), &[]).is_empty());
        let hour = [event(Some(600), Some(60))];
        assert_eq!(due(&hour, now(545), &[]).len(), 1, "a VALARM of an hour wins over the default");
        assert!(due(&hour, now(539), &[]).is_empty());
    }

    #[test]
    fn a_reminder_recorded_before_a_restart_does_not_fire_again() {
        let list = [event(Some(600), None)];
        let fired = vec![key(&list[0])];
        assert!(due(&list, now(595), &fired).is_empty());
        assert_eq!(fired[0], format!("a@local {}", list[0].at()), "a record is the uid and the exact start");
        let other = [Event { day: ymd(2026, 9, 12), ..event(Some(600), None) }];
        assert_eq!(due(&other, Now { day: ymd(2026, 9, 12), minute: 595 }, &fired).len(), 1, "the same uid on another day is another reminder");
    }

    #[test]
    fn records_older_than_two_days_are_dropped_and_junk_with_them() {
        let fresh = format!("a@local {}", now(600).at());
        let old = format!("b@local {}", now(600).at() - 3 * MINUTES_A_DAY);
        let edge = format!("c@local {}", now(600).at() - 2 * MINUTES_A_DAY);
        let kept = prune(vec![fresh.clone(), old, edge.clone(), "junk".into()], now(600));
        assert_eq!(kept, vec![fresh, edge]);
    }

    #[test]
    fn a_record_file_survives_a_round_trip() {
        let lines = vec!["a@local 1".to_string(), "b@local 2".to_string()];
        assert_eq!(parse(&(lines.join("\n") + "\n")), lines);
        assert!(parse("").is_empty());
    }

    #[test]
    fn the_body_says_when_and_whose_calendar_it_is() {
        assert_eq!(body(&event(Some(870), None)), "14:30 · Local");
        assert_eq!(body(&Event { end: Some(900), ..event(Some(870), None) }), "14:30–15:00 · Local");
        assert_eq!(body(&Event { calendar: String::new(), ..event(None, None) }), "All day");
    }
}
