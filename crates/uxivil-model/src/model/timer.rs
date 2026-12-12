use super::*;

pub const PRESETS: [u64; 4] = [5, 10, 25, 60];
pub const SLOT_MS: u64 = 180;
pub const DONE_TITLE: &str = "Timer done";
pub const MAX_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub id: u32,
    pub name: String,
    pub total: Duration,
    pub left: Duration,
    pub deadline: Option<Instant>,
}

impl Running {
    pub fn running(&self) -> bool {
        self.deadline.is_some()
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        match self.deadline {
            Some(d) => d.saturating_duration_since(now),
            None => self.left,
        }
    }

    pub fn progress(&self) -> f32 {
        if self.total.is_zero() {
            return 0.0;
        }
        (1.0 - self.left.as_secs_f32() / self.total.as_secs_f32()).clamp(0.0, 1.0)
    }

    pub fn label(&self) -> String {
        if self.name.is_empty() {
            spoken(self.total)
        } else {
            self.name.clone()
        }
    }

    pub fn title(&self) -> String {
        if self.name.is_empty() {
            DONE_TITLE.to_string()
        } else {
            format!("{} done", self.name)
        }
    }
}

#[derive(Debug, Clone)]
pub struct Timers {
    pub list: Vec<Running>,
    pub draft: String,
    next: u32,
    pub slot: Switch<bool>,
}

impl Timers {
    pub(super) fn new(a: f32) -> Self {
        Self { list: Vec::new(), draft: String::new(), next: 0, slot: Switch::new(false, dur(a, SLOT_MS)) }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.slot.rescale(dur(a, SLOT_MS));
    }

    pub fn armed(&self) -> bool {
        !self.list.is_empty()
    }

    pub fn soonest(&self) -> Option<&Running> {
        self.list.iter().min_by_key(|r| r.left)
    }

    pub fn get(&self, id: u32) -> Option<&Running> {
        self.list.iter().find(|r| r.id == id)
    }

    pub(super) fn start(&mut self, name: String, total: Duration, now: Instant) -> u32 {
        let id = self.next;
        self.next = self.next.wrapping_add(1);
        self.list.push(Running { id, name, total, left: total, deadline: Some(now + total) });
        self.slot.go(true, now);
        id
    }

    pub(super) fn toggle(&mut self, id: u32, now: Instant) {
        let Some(r) = self.list.iter_mut().find(|r| r.id == id) else { return };
        match r.deadline.take() {
            Some(d) => r.left = d.saturating_duration_since(now),
            None if !r.left.is_zero() => r.deadline = Some(now + r.left),
            None => {}
        }
    }

    pub(super) fn cancel(&mut self, id: u32, now: Instant) {
        self.list.retain(|r| r.id != id);
        if self.list.is_empty() {
            self.slot.go(false, now);
        }
    }

    pub(super) fn cancel_all(&mut self, now: Instant) {
        self.list.clear();
        self.slot.go(false, now);
    }
}

pub fn clock_text(left: Duration) -> String {
    let secs = left.as_secs_f32().ceil() as u64;
    match secs / 3600 {
        0 => uxivil_core::clock::mmss(secs),
        h => format!("{h}:{:02}:{:02}", (secs % 3600) / 60, secs % 60),
    }
}

pub fn spoken(total: Duration) -> String {
    let secs = total.as_secs();
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    let mut out = String::new();
    for (n, unit) in [(h, "h"), (m, "min"), (s, "s")] {
        if n == 0 {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&format!("{n}{unit}"));
    }
    if out.is_empty() {
        out.push_str("0s");
    }
    out
}

fn unit_letter(word: &str) -> Option<char> {
    match word.trim_end_matches('.').to_ascii_lowercase().as_str() {
        "h" | "hr" | "hrs" | "hour" | "hours" => Some('h'),
        "m" | "min" | "mins" | "minute" | "minutes" => Some('m'),
        "s" | "sec" | "secs" | "second" | "seconds" => Some('s'),
        _ => None,
    }
}

fn glued(input: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in input.split_whitespace() {
        let after_number = out.last().is_some_and(|p| p.chars().last().is_some_and(|c| c.is_ascii_digit()));
        match unit_letter(w).filter(|_| after_number) {
            Some(letter) => out.last_mut().expect("a word to glue onto").push(letter),
            None => out.push(w.to_string()),
        }
    }
    out
}

fn clock_secs(word: &str) -> Option<u64> {
    let parts: Vec<&str> = word.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let mut secs = 0u64;
    for p in parts {
        secs = secs.checked_mul(60)?.checked_add(p.parse::<u64>().ok()?)?;
    }
    Some(secs)
}

fn spelled_secs(word: &str) -> Option<u64> {
    let mut total = 0u64;
    let mut num: Option<u64> = None;
    let mut last: Option<u64> = None;
    for c in word.chars() {
        if let Some(d) = c.to_digit(10) {
            num = Some(num.unwrap_or(0).checked_mul(10)?.checked_add(d as u64)?);
            continue;
        }
        let unit = match c.to_ascii_lowercase() {
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        total = total.checked_add(num.take()?.checked_mul(unit)?)?;
        last = Some(unit);
    }
    if let Some(n) = num {
        let unit = match last {
            Some(3600) => 60,
            Some(60) => 1,
            Some(_) => return None,
            None => 60,
        };
        total = total.checked_add(n.checked_mul(unit)?)?;
    }
    Some(total)
}

fn word_secs(word: &str) -> Option<u64> {
    let w = word.trim().to_ascii_lowercase();
    if w.is_empty() || !w.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let secs = if w.contains(':') { clock_secs(&w)? } else { spelled_secs(&w)? };
    (secs > 0).then_some(secs)
}

pub fn parse(input: &str) -> Option<(String, Duration)> {
    let mut secs = 0u64;
    let mut words: Vec<String> = Vec::new();
    for w in glued(input) {
        match word_secs(&w) {
            Some(s) => secs = secs.saturating_add(s),
            None => words.push(w),
        }
    }
    (secs > 0 && secs <= MAX_SECS).then(|| (words.join(" "), Duration::from_secs(secs)))
}

impl Model {
    pub(super) fn timer_preset(&mut self, minutes: u64, now: Instant) {
        let name = self.timer.draft.trim().to_string();
        self.timer.draft.clear();
        self.timer.start(name, Duration::from_secs(minutes * 60), now);
        self.island.touch(now);
    }

    pub(super) fn timer_draft(&mut self, text: String, now: Instant) {
        self.timer.draft = text;
        self.island.touch(now);
    }

    pub(super) fn timer_submit(&mut self, now: Instant) {
        let Some((name, total)) = parse(&self.timer.draft) else { return };
        self.timer.draft.clear();
        self.timer.start(name, total, now);
        self.island.touch(now);
    }

    pub(super) fn timer_toggle(&mut self, id: u32, now: Instant) {
        self.timer.toggle(id, now);
        self.island.touch(now);
    }

    pub(super) fn timer_cancel(&mut self, id: u32, now: Instant) {
        self.timer.cancel(id, now);
    }

    pub(super) fn timer_cancel_all(&mut self, now: Instant) {
        self.timer.cancel_all(now);
    }

    pub(super) fn timer_step(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.timer.slot.step(now);
        let mut done: Vec<String> = Vec::new();
        for r in &mut self.timer.list {
            r.left = r.remaining(now);
            if r.left.is_zero() && r.deadline.is_some() {
                done.push(r.title());
            }
        }
        if done.is_empty() {
            return;
        }
        self.timer.list.retain(|r| !(r.left.is_zero() && r.deadline.is_some()));
        if self.timer.list.is_empty() {
            self.timer.slot.go(false, now);
        }
        for title in done {
            fx.push(Effect::Run(Action::Notify(title, String::new())));
        }
    }

    pub fn timer_rows(&self) -> Vec<&Running> {
        self.timer.list.iter().collect()
    }

    pub fn timer_left(&self, now: Instant) -> Duration {
        self.timer.soonest().map(|r| r.remaining(now)).unwrap_or_default()
    }

    pub fn timer_text(&self) -> String {
        clock_text(self.timer.soonest().map(|r| r.left).unwrap_or_default())
    }

    pub fn timer_progress(&self) -> f32 {
        self.timer.soonest().map(|r| r.progress()).unwrap_or(0.0)
    }
}
