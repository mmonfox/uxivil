use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    Power(PowerAction),
    Auth(AuthPrompt),
}

#[derive(Debug, Clone)]
pub struct Prompt {
    pub modal: Anim,
    pub toast: Anim,
    pub toast_text: String,
    pub dialog: Option<Dialog>,
    pub(super) dialog_last: Dialog,
    pub(super) auth_opened: bool,
    pub(super) auth_done: u64,
    pub pw: Option<PwPrompt>,
    pub pw_last: PwPrompt,
}

pub const MODAL_IN_MS: u64 = 200;
pub const MODAL_OUT_MS: u64 = 150;
pub const TOAST_IN_MS: u64 = 200;
pub const TOAST_OUT_MS: u64 = 160;

impl Prompt {
    pub(super) fn new(a: f32) -> Self {
        Self {
            modal: Anim::new(dur(a, MODAL_IN_MS), dur(a, MODAL_OUT_MS)),
            toast: Anim::new(dur(a, TOAST_IN_MS), dur(a, TOAST_OUT_MS)),
            toast_text: String::new(),
            dialog: None,
            dialog_last: Dialog::Power(PowerAction::PowerOff),
            auth_opened: false,
            auth_done: 0,
            pw: None,
            pw_last: PwPrompt::default(),
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.modal.rescale(dur(a, MODAL_IN_MS), dur(a, MODAL_OUT_MS));
        self.toast.rescale(dur(a, TOAST_IN_MS), dur(a, TOAST_OUT_MS));
    }

    pub(super) fn ask(&mut self, d: Dialog, now: Instant) {
        self.dialog_last = d.clone();
        self.dialog = Some(d);
        self.modal.set(true, now);
    }

    pub(super) fn settle(&mut self, now: Instant) {
        if let Some(d) = self.dialog.take() {
            self.dialog_last = d;
        }
        self.modal.set(false, now);
    }

    pub fn power(&self) -> Option<PowerAction> {
        match self.dialog {
            Some(Dialog::Power(a)) => Some(a),
            _ => None,
        }
    }

    pub fn auth(&self) -> Option<&AuthPrompt> {
        match &self.dialog {
            Some(Dialog::Auth(p)) => Some(p),
            _ => None,
        }
    }

    pub(super) fn auth_mut(&mut self) -> Option<&mut AuthPrompt> {
        match &mut self.dialog {
            Some(Dialog::Auth(p)) => Some(p),
            _ => None,
        }
    }
}

impl Model {
    pub fn power_available(&self, a: PowerAction) -> bool {
        match a {
            PowerAction::Lock => self.caps.lock,
            _ => true,
        }
    }
}

impl Model {
    pub(super) fn power(&mut self, a: PowerAction, now: Instant, fx: &mut Vec<Effect>) {
        match a {
            PowerAction::Lock => {
                self.dismiss(now, fx);
                fx.push(Effect::Run(Action::Lock));
            }
            PowerAction::Sleep => {
                self.dismiss(now, fx);
                fx.push(Effect::Run(Action::Suspend));
            }
            _ if self.prompt.auth().is_some() => {}
            _ => self.prompt.ask(Dialog::Power(a), now),
        }
    }

    pub(super) fn confirm_no(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        match self.prompt.dialog {
            Some(Dialog::Auth(_)) => self.auth_cancel(now, fx),
            _ => self.prompt.settle(now),
        }
    }

    pub(super) fn confirm_yes(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        match self.prompt.dialog {
            Some(Dialog::Power(PowerAction::Restart)) => fx.push(Effect::Run(Action::Reboot)),
            Some(Dialog::Power(PowerAction::PowerOff)) => fx.push(Effect::Run(Action::PowerOff)),
            Some(Dialog::Auth(_)) => return self.auth_submit(fx),
            _ => {}
        }
        self.prompt.settle(now);
    }
}

impl Model {
    pub fn dialog(&self) -> &Dialog {
        self.prompt.dialog.as_ref().unwrap_or(&self.prompt.dialog_last)
    }
}

impl Model {
    pub fn idle_timeouts(&self) -> Vec<u32> {
        let c = &self.settings.cfg;
        let mut out: Vec<u32> = [c.lock_after_min, c.suspend_after_min].into_iter().filter(|m| *m > 0).map(|m| (m * 60) as u32).collect();
        out.dedup();
        out
    }

    pub(super) fn idle_sample(&mut self, i: uxivil_core::idle::Idle, now: Instant, fx: &mut Vec<Effect>) {
        let fresh: Vec<u32> = i.idle.iter().copied().filter(|s| !self.idle.idle.contains(s)).collect();
        self.idle = i;
        if self.caffeine.on || fresh.is_empty() {
            return;
        }
        let c = &self.settings.cfg;
        let due = |min: u64| min > 0 && fresh.contains(&((min * 60) as u32));
        let (lock, suspend) = (due(c.lock_after_min), due(c.suspend_after_min));
        if lock || suspend {
            self.dismiss(now, fx);
            fx.push(Effect::Run(Action::Lock));
        }
        if suspend {
            fx.push(Effect::Run(Action::Suspend));
        }
    }
}
