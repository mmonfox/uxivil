use std::time::{Duration, Instant};

use super::curves::*;

#[derive(Debug, Clone)]
pub struct Anim {
    p: f32,
    target: bool,
    last: Instant,
    fwd: Duration,
    back: Duration,
}

impl Anim {
    pub fn new(fwd_ms: u64, back_ms: u64) -> Self {
        Self { p: 0.0, target: false, last: Instant::now(), fwd: Duration::from_millis(fwd_ms), back: Duration::from_millis(back_ms) }
    }

    pub fn rescale(&mut self, fwd_ms: u64, back_ms: u64) {
        self.fwd = Duration::from_millis(fwd_ms);
        self.back = Duration::from_millis(back_ms);
    }

    pub fn set(&mut self, target: bool, now: Instant) {
        if self.target == target {
            return;
        }
        self.target = target;
        self.last = now;
    }

    pub fn target(&self) -> bool {
        self.target
    }

    pub fn snap(&mut self, on: bool) {
        self.p = if on { 1.0 } else { 0.0 };
        self.target = on;
    }

    pub fn restart(&mut self, now: Instant) {
        self.restart_from(0.0, now);
    }

    pub fn restart_from(&mut self, p: f32, now: Instant) {
        self.p = p.clamp(0.0, 1.0);
        self.target = true;
        self.last = now;
    }

    pub fn active(&self) -> bool {
        (self.target && self.p < 1.0) || (!self.target && self.p > 0.0)
    }

    pub fn settled_off(&self) -> bool {
        !self.target && self.p <= 0.0
    }

    pub fn settled_on(&self) -> bool {
        self.target && self.p >= 1.0
    }

    pub fn step(&mut self, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.last).as_secs_f32();
        self.last = now;
        if self.target {
            self.p = (self.p + dt / self.fwd.as_secs_f32()).min(1.0);
            if self.p > 1.0 - EPS {
                self.p = 1.0;
            }
            false
        } else {
            let was = self.p;
            self.p = (self.p - dt / self.back.as_secs_f32()).max(0.0);
            if self.p < EPS {
                self.p = 0.0;
            }
            was > 0.0 && self.p <= 0.0
        }
    }

    pub fn progress(&self) -> f32 {
        self.p
    }

    pub fn k(&self) -> f32 {
        in_out(self.p)
    }
}
