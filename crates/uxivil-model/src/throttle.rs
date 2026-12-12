use std::time::{Duration, Instant};

pub const THROTTLE: Duration = Duration::from_millis(45);

#[derive(Debug, Clone)]
#[derive(Default)]
pub struct Throttle {
    sent: Option<Instant>,
    pending: Option<u8>,
    gen: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Push {
    Send(u8),
    Wait,
    Queued,
}

impl Throttle {
    pub fn gen(&self) -> u32 {
        self.gen
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn push(&mut self, v: u8, now: Instant) -> Push {
        let free = self.sent.map(|s| now.saturating_duration_since(s) >= THROTTLE).unwrap_or(true);
        if free {
            self.sent = Some(now);
            self.pending = None;
            Push::Send(v)
        } else if self.pending.is_none() {
            self.pending = Some(v);
            Push::Wait
        } else {
            self.pending = Some(v);
            Push::Queued
        }
    }

    pub fn flush(&mut self, now: Instant) -> Option<u8> {
        self.gen = self.gen.wrapping_add(1);
        self.sent = Some(now);
        self.pending.take()
    }

    pub fn finish(&mut self, now: Instant) {
        self.gen = self.gen.wrapping_add(1);
        self.sent = Some(now);
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_push_sends_then_queues_until_flushed() {
        let t0 = Instant::now();
        let mut t = Throttle::default();
        assert_eq!(t.push(10, t0), Push::Send(10));
        assert_eq!(t.push(20, t0 + Duration::from_millis(10)), Push::Wait);
        assert_eq!(t.push(30, t0 + Duration::from_millis(20)), Push::Queued);
        assert!(t.busy());
        assert_eq!(t.flush(t0 + THROTTLE), Some(30));
        assert!(!t.busy());
        assert_eq!(t.flush(t0 + THROTTLE), None);
    }

    #[test]
    fn a_push_after_the_window_sends_directly() {
        let t0 = Instant::now();
        let mut t = Throttle::default();
        t.push(1, t0);
        assert_eq!(t.push(2, t0 + THROTTLE), Push::Send(2));
    }

    #[test]
    fn the_generation_moves_on_every_flush_and_finish() {
        let t0 = Instant::now();
        let mut t = Throttle::default();
        let g = t.gen();
        t.push(1, t0);
        assert_eq!(t.gen(), g);
        t.push(2, t0);
        t.flush(t0);
        assert_ne!(t.gen(), g);
        let g = t.gen();
        t.finish(t0);
        assert_ne!(t.gen(), g);
    }

    #[test]
    fn finish_drops_the_queue() {
        let t0 = Instant::now();
        let mut t = Throttle::default();
        t.push(1, t0);
        t.push(2, t0);
        t.finish(t0);
        assert!(!t.busy());
        assert_eq!(t.flush(t0), None);
    }
}
