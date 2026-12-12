use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Copied {
    Emoji { item: &'static emoji::Emoji, typed: bool },
    Color { swatch: String, value: String },
}

#[derive(Debug, Clone, Default)]
pub struct Clip {
    pub last: Option<Copied>,
}

impl Model {
    pub(super) fn copied(&mut self, what: Copied, now: Instant, fx: &mut Vec<Effect>) {
        self.clip.last = Some(what);
        self.peek(Peek::Copy, now, fx);
    }

    pub(super) fn copy_color(&mut self, swatch: String, value: String, now: Instant, fx: &mut Vec<Effect>) {
        fx.push(Effect::Run(Action::Copy(value.clone())));
        self.copied(Copied::Color { swatch, value }, now, fx);
    }
}
