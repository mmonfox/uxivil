use super::*;

impl Model {
    pub(super) fn pick_ap(&mut self, i: usize, now: Instant, fx: &mut Vec<Effect>) {
        let Some(ap) = self.net.aps.get(i).cloned() else { return };
        if ap.active {
            return;
        }
        if ap.known.is_some() || !ap.secured {
            self.radios.wifi_busy = Some(ap.ssid.clone());
            self.prompt.pw = None;
            fx.push(Effect::Run(Action::Connect(ap, None)));
            return;
        }
        self.prompt.pw = Some(PwPrompt { ssid: ap.ssid, ..Default::default() });
        self.island.touch(now);
        fx.push(Effect::Focus(Field::Password));
    }

    pub(super) fn pw_input(&mut self, s: String, now: Instant) {
        self.island.touch(now);
        if let Some(p) = &mut self.prompt.pw {
            p.text = s;
            p.error = None;
        }
    }

    pub(super) fn pw_toggle_show(&mut self) {
        if let Some(p) = &mut self.prompt.pw {
            p.show = !p.show;
        }
    }

    pub(super) fn pw_submit(&mut self, fx: &mut Vec<Effect>) {
        let Some(p) = &mut self.prompt.pw else { return };
        if p.text.is_empty() || p.busy {
            return;
        }
        p.busy = true;
        let Some(ap) = self.net.aps.iter().find(|a| a.ssid == p.ssid).cloned() else { return };
        self.radios.wifi_busy = Some(ap.ssid.clone());
        fx.push(Effect::Run(Action::Connect(ap, Some(p.text.clone()))));
    }

    pub(super) fn wifi_result(&mut self, ssid: String, err: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        self.radios.wifi_busy = None;
        match err {
            None => {
                self.prompt.pw = None;
                self.toast(&format!("Connected to {ssid}"), now, fx);
            }
            Some(e) => {
                if let Some(p) = &mut self.prompt.pw {
                    p.busy = false;
                    p.error = Some(e);
                    fx.push(Effect::Focus(Field::Password));
                } else {
                    self.toast(&e, now, fx);
                }
            }
        }
    }

    pub(super) fn wifi_forget(&mut self, profile: String, now: Instant, fx: &mut Vec<Effect>) {
        fx.push(Effect::Run(Action::Forget(profile)));
        self.toast("Network forgotten", now, fx);
    }
}
