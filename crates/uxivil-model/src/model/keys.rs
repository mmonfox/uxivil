use super::*;

impl Model {
    pub(super) fn kb_cycle(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.kb.layouts.len() <= 1 {
            self.show(Page::Kb, now, fx);
            return;
        }
        self.kb.index = (self.kb.index + 1) % self.kb.layouts.len();
        let name = self.kb.layouts[self.kb.index].name();
        fx.push(Effect::Run(Action::KbSwitch(self.kb.index)));
        self.toast(&name, now, fx);
    }

    pub(super) fn kb_switch(&mut self, i: usize, fx: &mut Vec<Effect>) {
        if i < self.kb.layouts.len() {
            self.kb.index = i;
            fx.push(Effect::Run(Action::KbSwitch(i)));
        }
    }

    pub(super) fn kb_sample(&mut self, k: keyboard::Keyboard, now: Instant, fx: &mut Vec<Effect>) {
        let changed = self.seen.kb && k.active != self.kb.active;
        self.seen.kb = true;
        self.kb = k;
        if changed {
            self.peek(Peek::Layout, now, fx);
        }
    }
}
