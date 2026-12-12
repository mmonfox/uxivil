use super::*;

impl Model {
    pub(super) fn stream_mute(&mut self, id: u32, fx: &mut Vec<Effect>) {
        if let Some(s) = self.audio.streams.iter_mut().find(|s| s.id == id) {
            s.muted = !s.muted;
        }
        fx.push(Effect::Run(Action::ToggleStreamMute(id)));
    }

    pub(super) fn toggle_mute(&mut self, fx: &mut Vec<Effect>) {
        self.audio.muted = !self.audio.muted;
        fx.push(Effect::Run(Action::ToggleMute));
    }

    pub(super) fn toggle_mic_mute(&mut self, fx: &mut Vec<Effect>) {
        if let Some(m) = &mut self.audio.mic {
            m.muted = !m.muted;
        }
        fx.push(Effect::Run(Action::ToggleMicMute));
    }

    pub(super) fn set_default_node(&mut self, id: u32, fx: &mut Vec<Effect>) {
        let is_sink = self.audio.sinks.iter().any(|n| n.id == id);
        let list = if is_sink { &mut self.audio.sinks } else { &mut self.audio.sources };
        for n in list.iter_mut() {
            n.default = n.id == id;
        }
        fx.push(Effect::Run(Action::SetDefaultNode(id)));
    }
}

impl Model {
    pub(super) fn backlight_sample(&mut self, b: session::Backlight, now: Instant, fx: &mut Vec<Effect>) {
        if self.push.bright.busy() {
            return;
        }
        let external = self.seen.backlight && b.percent != self.backlight.percent;
        self.seen.backlight = true;
        self.backlight = b;
        if external {
            self.peek(Peek::Brightness, now, fx);
        }
    }
}

impl Model {
    pub fn peek_vol_target(&self) -> f32 {
        if self.audio.muted {
            0.0
        } else {
            self.audio.volume as f32 / 100.0
        }
    }
}
