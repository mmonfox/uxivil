use std::time::Instant;

use super::anim::Anim;
use super::curves::*;

#[derive(Debug, Clone)]
pub struct Switch<T> {
    cur: T,
    prev: Option<T>,
    pending: Option<T>,
    pub(super) anim: Anim,
    held: bool,
}

pub struct Layer<T> {
    pub value: T,
    pub alpha: f32,
    pub shift: f32,
}

impl<T: Copy + PartialEq> Switch<T> {
    pub fn new(v: T, ms: u64) -> Self {
        let mut anim = Anim::new(ms, ms);
        anim.snap(true);
        Self { cur: v, prev: None, pending: None, anim, held: false }
    }

    pub fn get(&self) -> T {
        self.cur
    }

    pub fn rescale(&mut self, ms: u64) {
        self.anim.rescale(ms, ms);
    }

    pub fn prev(&self) -> Option<T> {
        self.prev
    }

    pub fn go(&mut self, v: T, now: Instant) {
        if v == self.cur {
            self.pending = None;
            return;
        }
        if self.prev == Some(v) {
            let from = 1.0 - self.anim.progress();
            self.prev = Some(self.cur);
            self.cur = v;
            self.pending = None;
            self.anim.restart_from(from, now);
            return;
        }
        if self.prev.is_some() {
            let p = self.anim.progress();
            if p < HANDOVER {
                self.pending = Some(v);
                return;
            }
            let from = 1.0 - p;
            self.prev = Some(self.cur);
            self.cur = v;
            self.pending = None;
            self.anim.restart_from(from, now);
            return;
        }
        self.prev = Some(self.cur);
        self.cur = v;
        self.anim.restart(now);
    }

    pub fn nudge(&mut self, f: impl FnOnce(T) -> T, now: Instant) {
        let v = f(self.target());
        self.go(v, now);
    }

    pub fn target(&self) -> T {
        self.pending.unwrap_or(self.cur)
    }

    pub fn snap(&mut self, v: T) {
        self.cur = v;
        self.prev = None;
        self.pending = None;
        self.anim.snap(true);
    }

    pub fn hold(&mut self, from: T, to: T, p: f32, now: Instant) {
        self.pending = None;
        self.held = true;
        if from == to || p <= 0.0 {
            self.cur = from;
            self.prev = None;
            self.anim.snap(true);
            return;
        }
        self.prev = Some(from);
        self.cur = to;
        self.anim.restart_from(p.clamp(0.0, 1.0), now);
    }

    pub fn release(&mut self, commit: bool, now: Instant) {
        if !self.held {
            return;
        }
        self.held = false;
        if self.prev.is_none() {
            return;
        }
        let p = self.anim.progress();
        if commit {
            self.anim.restart_from(p, now);
            return;
        }
        match self.prev.take() {
            Some(prev) => {
                self.prev = Some(self.cur);
                self.cur = prev;
                self.anim.restart_from(1.0 - p, now);
            }
            None => self.anim.restart_from(1.0, now),
        }
    }

    pub fn step(&mut self, now: Instant) {
        if self.held {
            return;
        }
        self.anim.step(now);
        if self.anim.settled_on() {
            self.prev = None;
            if let Some(v) = self.pending.take() {
                self.go(v, now);
            }
        }
    }

    pub fn active(&self) -> bool {
        self.prev.is_some()
    }

    pub fn progress(&self) -> f32 {
        if self.prev.is_some() { self.anim.progress() } else { 1.0 }
    }

    pub fn k(&self) -> f32 {
        if self.prev.is_some() { in_out(ramp(self.anim.progress(), SIZE_START, SIZE_END)) } else { 1.0 }
    }

    pub fn layers(&self, dir: f32, travel: f32) -> (Option<Layer<T>>, Layer<T>) {
        let p = if self.prev.is_some() { self.anim.progress() } else { 1.0 };
        let out = self.prev.map(|value| Layer { value, alpha: fade_out(p), shift: -dir * travel * in_out(p) });
        let into = Layer { value: self.cur, alpha: fade_in(p), shift: dir * travel * (1.0 - in_out(p)) };
        (out, into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settled_switch_reports_exactly_one_full_alpha_layer() {
        use std::time::Duration;
        let now = Instant::now();
        let mut s = Switch::new(0u32, 100);
        s.go(1, now);
        for i in 0..200 {
            s.step(now + Duration::from_millis(i * 10));
        }
        assert!(!s.active(), "a switch given far more than its duration must settle");
        assert_eq!(s.progress(), 1.0);
        assert_eq!(s.k(), 1.0);
        let (out, into) = s.layers(1.0, 40.0);
        assert!(out.is_none(), "a settled switch must not keep drawing the outgoing value");
        assert_eq!(into.alpha, 1.0, "the incoming value must be exactly opaque at rest, not epsilon short");
        assert_eq!(into.shift, 0.0, "the incoming value must be exactly in place at rest");
    }
}

