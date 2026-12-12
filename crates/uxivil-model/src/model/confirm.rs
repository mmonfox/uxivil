use super::*;

pub const CONFIRM_MS: u64 = 3000;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Confirm {
    armed: bool,
    gen: u32,
}

impl Confirm {
    pub fn armed(&self) -> bool {
        self.armed
    }

    pub fn disarm(&mut self) {
        self.armed = false;
    }

    pub fn tap(&mut self, scale: f32, idle: fn(u32) -> Msg, fx: &mut Vec<Effect>) -> bool {
        if self.armed {
            self.armed = false;
            return true;
        }
        self.armed = true;
        self.gen = self.gen.wrapping_add(1);
        fx.push(Effect::Timer { after: Duration::from_millis(dur(scale, CONFIRM_MS)), msg: idle(self.gen) });
        false
    }

    pub fn expire(&mut self, g: u32) {
        if g == self.gen {
            self.armed = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_tap_arms_and_the_second_confirms() {
        let mut c = Confirm::default();
        let mut fx = Vec::new();
        assert!(!c.tap(1.0, Msg::ClipClearIdle, &mut fx), "the first tap only asks");
        assert!(c.armed());
        assert!(matches!(fx.as_slice(), [Effect::Timer { after, msg: Msg::ClipClearIdle(_) }] if *after == Duration::from_millis(CONFIRM_MS)));
        assert!(c.tap(1.0, Msg::ClipClearIdle, &mut fx), "the second tap answers");
        assert!(!c.armed());
    }

    #[test]
    fn a_stale_expiry_leaves_a_fresh_question_standing() {
        let mut c = Confirm::default();
        let mut fx = Vec::new();
        c.tap(1.0, Msg::ClipClearIdle, &mut fx);
        c.tap(1.0, Msg::ClipClearIdle, &mut fx);
        c.tap(1.0, Msg::ClipClearIdle, &mut fx);
        let Some(Effect::Timer { msg: Msg::ClipClearIdle(g), .. }) = fx.last().cloned() else {
            panic!("no timer armed");
        };
        c.expire(g.wrapping_sub(1));
        assert!(c.armed());
        c.expire(g);
        assert!(!c.armed());
    }
}
