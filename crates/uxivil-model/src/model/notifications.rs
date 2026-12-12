use super::*;

#[derive(Debug, Clone, Default)]
pub struct Notices {
    pub leaving: Leaving<u32, (usize, notify::Notif)>,
    pub hover: Option<u32>,
    pub reply: Option<(u32, String)>,
    pub(super) swipe: Swipe<u32>,
    pub(super) removed: Vec<u32>,
    pub muted: Vec<String>,
}

pub fn should_pop(paused: bool, muted: &[String], app: &str) -> bool {
    !paused && !muted.iter().any(|m| m == app)
}

impl Model {
    pub(super) fn notif_sample(&mut self, n: notify::Notifications, now: Instant, fx: &mut Vec<Effect>) {
        self.notif = n;
        let removed = &self.notices.removed;
        self.notif.items.retain(|it| !removed.contains(&it.id));
        let present: Vec<u32> = self.notif.items.iter().map(|n| n.id).collect();
        self.notices.removed.retain(|id| present.contains(id));
        self.sync_switches(now);
        self.seen.notif = true;
        self.popups_sample(now, fx);
    }

    pub(super) fn drag_start(&mut self, id: u32, x: f32) {
        self.notices.swipe.start(id, x);
    }

    pub(super) fn drag_move(&mut self, x: f32, now: Instant) {
        self.notices.swipe.moved(x);
        self.island.touch(now);
    }

    pub(super) fn drag_end(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some((id, gone)) = self.notices.swipe.end(self.run.anim_scale, NOTIF_DRAG_PX, NOTIF_FLY_PX) else { return };
        if gone {
            self.handle(Msg::NotifRemove(id), now, fx);
        }
    }

    pub(super) fn notif_remove(&mut self, id: u32, fx: &mut Vec<Effect>) {
        self.drop_notif(id);
        fx.push(Effect::Run(Action::NotifRemove(id)));
    }

    pub(super) fn notif_act(&mut self, id: u32, key: String, now: Instant, fx: &mut Vec<Effect>) {
        if !self.notif.items.iter().any(|n| n.id == id) {
            return;
        }
        fx.push(Effect::Run(Action::NotifActivate(id, key)));
        self.drop_notif(id);
        self.popup_leave(id, now);
        self.popups_admit(now, fx);
    }

    pub(super) fn notif_clear(&mut self, fx: &mut Vec<Effect>) {
        for id in self.notif.items.iter().map(|n| n.id).collect::<Vec<_>>() {
            self.drop_notif(id);
        }
        fx.push(Effect::Run(Action::NotifClear));
    }

    pub(super) fn notif_reply(&mut self, id: u32, now: Instant) {
        if !self.notif.items.iter().any(|n| n.id == id && n.reply.is_some()) {
            return;
        }
        self.notices.reply = Some((id, String::new()));
        self.run.focus_want = Some(Field::Reply);
        self.island.touch(now);
    }

    pub(super) fn notif_reply_input(&mut self, text: String, now: Instant) {
        if let Some((_, draft)) = &mut self.notices.reply {
            *draft = text;
            self.island.touch(now);
        }
    }

    pub(super) fn notif_reply_submit(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some((id, text)) = self.notices.reply.clone() else { return };
        if text.trim().is_empty() {
            return;
        }
        self.notices.reply = None;
        fx.push(Effect::Run(Action::NotifReply(id, text)));
        self.drop_notif(id);
        self.popup_leave(id, now);
        self.popups_admit(now, fx);
    }

    pub fn replying_to(&self, id: u32) -> Option<&str> {
        self.notices.reply.as_ref().filter(|(i, _)| *i == id).map(|(_, text)| text.as_str())
    }

    pub fn app_muted(&self, app: &str) -> bool {
        self.notices.muted.iter().any(|m| m == app)
    }

    pub fn notified_apps(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for it in &self.notif.items {
            if it.app.is_empty() || out.iter().any(|a| a == &it.app) {
                continue;
            }
            out.push(it.app.clone());
        }
        for app in &self.notices.muted {
            if !out.contains(app) {
                out.push(app.clone());
            }
        }
        out
    }

    pub(super) fn notif_mute_toggle(&mut self, app: String, now: Instant, fx: &mut Vec<Effect>) {
        if app.is_empty() {
            return;
        }
        match self.notices.muted.iter().position(|m| *m == app) {
            Some(i) => {
                self.notices.muted.remove(i);
            }
            None => self.notices.muted.push(app),
        }
        self.island.touch(now);
        fx.push(Effect::Run(Action::SaveMuted(self.notices.muted.clone())));
    }
}

impl Model {
    pub fn notif_dx(&self, id: u32) -> f32 {
        self.notices.swipe.dx(&id)
    }
}

pub const PILL_ICONS: usize = 3;

impl Model {
    pub fn notif_badges(&self) -> (Vec<&notify::Notif>, bool) {
        let mut seen: Vec<&str> = Vec::new();
        let mut out: Vec<&notify::Notif> = Vec::new();
        for it in &self.notif.items {
            let key = it.entry.as_deref().unwrap_or(&it.app);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if out.len() < PILL_ICONS {
                out.push(it);
            } else {
                return (out, true);
            }
        }
        (out, false)
    }
}
