use super::*;

use uxivil_core::polkit;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuthPrompt {
    pub id: u64,
    pub message: String,
    pub user: String,
    pub label: Option<String>,
    pub echo: bool,
    pub asked: u32,
    pub text: String,
    pub show: bool,
    pub info: Option<String>,
    pub error: Option<String>,
    pub busy: bool,
}

impl AuthPrompt {
    fn heard(&mut self, ask: polkit::Ask) -> bool {
        let fresh = ask.asked != self.asked;
        self.asked = ask.asked;
        self.label = ask.question.as_ref().map(|q| q.label.trim().trim_end_matches(':').trim().to_string());
        self.echo = ask.question.is_some_and(|q| q.echo);
        self.info = ask.info;
        self.error = ask.error;
        if fresh {
            self.text.clear();
            self.busy = false;
        }
        fresh && self.label.is_some()
    }

    pub fn can_answer(&self) -> bool {
        self.label.is_some() && !self.busy
    }
}

impl Model {
    pub(super) fn auth_sample(&mut self, feed: polkit::Auth, now: Instant, fx: &mut Vec<Effect>) {
        let done = self.prompt.auth_done;
        let Some(ask) = feed.asks.into_iter().find(|a| a.id > done) else {
            if self.prompt.auth().is_some() {
                self.auth_close(now, fx);
            }
            return;
        };
        if self.prompt.auth().map(|p| p.id) != Some(ask.id) {
            if !self.nav.is_open() {
                self.open_root(now, fx);
                self.prompt.auth_opened = true;
            }
            self.prompt.ask(Dialog::Auth(AuthPrompt { id: ask.id, message: ask.message.clone(), user: ask.user.clone(), ..Default::default() }), now);
        }
        self.island.touch(now);
        if self.prompt.auth_mut().is_some_and(|p| p.heard(ask)) {
            self.run.focus_want = Some(Field::Auth);
        }
    }

    pub(super) fn auth_input(&mut self, s: String, now: Instant) {
        self.island.touch(now);
        if let Some(p) = self.prompt.auth_mut().filter(|p| p.can_answer()) {
            p.text = s;
        }
    }

    pub(super) fn auth_toggle_show(&mut self) {
        if let Some(p) = self.prompt.auth_mut() {
            p.show = !p.show;
        }
    }

    pub(super) fn auth_submit(&mut self, fx: &mut Vec<Effect>) {
        let Some(p) = self.prompt.auth_mut().filter(|p| p.can_answer()) else { return };
        p.busy = true;
        fx.push(Effect::Run(Action::AuthAnswer(p.id, p.text.clone())));
    }

    pub(super) fn auth_cancel(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(id) = self.prompt.auth().map(|p| p.id) else { return };
        self.prompt.auth_done = id;
        fx.push(Effect::Run(Action::AuthCancel(id)));
        self.auth_close(now, fx);
    }

    fn auth_close(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.prompt.settle(now);
        if std::mem::take(&mut self.prompt.auth_opened) && self.nav.is_open() {
            let n = self.nav.close(now);
            self.apply(n, now, fx);
        }
    }
}
