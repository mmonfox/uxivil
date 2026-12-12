use super::*;

pub const POPUP_MAX: usize = 3;
pub const POPUP_IN_MS: u64 = 220;
pub const POPUP_OUT_MS: u64 = 180;
pub const POPUP_HOLD_MS: u64 = 5000;
pub const POPUP_MIN_MS: u64 = 1200;
pub const POPUP_MAX_MS: u64 = 30_000;

#[derive(Debug, Clone)]
pub struct Popup {
    pub id: u32,
    pub anim: Anim,
    pub dx: f32,
    pub slide: Option<Chase>,
    pub(super) gen: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Popups {
    pub live: Vec<Popup>,
    pub queued: Vec<u32>,
    pub hover: Option<u32>,
    pub(super) drag: Option<(u32, f32)>,
    pub(super) seen: Vec<(u32, u32)>,
}

impl Popups {
    pub(super) fn targeted(&self) -> bool {
        self.live.iter().any(|p| p.anim.target())
    }
}

pub fn hold(urgent: bool, timeout_ms: Option<u64>, scale: f32) -> Option<Duration> {
    if urgent {
        return None;
    }
    let held = match timeout_ms {
        Some(0) => return None,
        Some(ms) => ms.clamp(POPUP_MIN_MS, POPUP_MAX_MS),
        None => POPUP_HOLD_MS,
    };
    Some(Duration::from_millis(dur(scale, held)))
}

impl Model {
    pub(super) fn popups_sample(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let had_target = self.popups.targeted();
        let live: Vec<u32> = self.popups.live.iter().map(|p| p.id).collect();
        let arrived: Vec<u32> = self
            .notif
            .items
            .iter()
            .rev()
            .filter(|n| n.fresh && !self.popups.seen.contains(&(n.id, n.serial)))
            .map(|n| n.id)
            .collect();
        let here: Vec<u32> = self.notif.items.iter().map(|n| n.id).collect();
        for id in arrived {
            let found = self.notif.items.iter().find(|n| n.id == id).map(|n| (n.serial, n.app.clone()));
            let Some((serial, app)) = found else { continue };
            self.popups.seen.push((id, serial));
            if !should_pop(self.notif.paused, &self.notices.muted, &app) {
                continue;
            }
            if live.contains(&id) {
                self.popup_restart(id, now, fx);
            } else if !self.popups.queued.contains(&id) {
                self.popups.queued.push(id);
            }
        }
        let silenced: Vec<u32> = self.notif.items.iter().filter(|n| !should_pop(self.notif.paused, &self.notices.muted, &n.app)).map(|n| n.id).collect();
        self.popups.queued.retain(|id| here.contains(id) && !silenced.contains(id));
        for gone in live.iter().filter(|id| !here.contains(id)) {
            self.popup_leave(*gone, now);
        }
        for id in live.iter().filter(|id| silenced.contains(id)) {
            self.popup_leave(*id, now);
        }
        self.popups.seen.retain(|(id, _)| here.contains(id));
        self.popups_admit(now, fx);
        self.arm_hide_when_idle(had_target, fx);
    }

    pub(super) fn popups_admit(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        while self.popups.live.iter().filter(|p| p.anim.target()).count() < POPUP_MAX {
            let Some(id) = self.popups.queued.first().copied() else { break };
            self.popups.queued.remove(0);
            let Some(item) = self.notif.items.iter().find(|n| n.id == id) else { continue };
            let (urgent, timeout) = (item.urgent, item.timeout_ms);
            let mut anim = Anim::new(dur(self.run.anim_scale, POPUP_IN_MS), dur(self.run.anim_scale, POPUP_OUT_MS));
            anim.set(true, now);
            self.gens.popup = self.gens.popup.wrapping_add(1);
            let gen = self.gens.popup;
            self.popups.live.push(Popup { id, anim, dx: 0.0, slide: None, gen });
            if let Some(after) = hold(urgent, timeout, self.run.anim_scale) {
                fx.push(Effect::Timer { after, msg: Msg::PopupExpire(id, gen) });
            }
        }
        if self.popups.targeted() {
            self.island.show(now);
        }
    }

    pub(super) fn popup_expire(&mut self, id: u32, gen: u32, now: Instant, fx: &mut Vec<Effect>) {
        if !self.popups.live.iter().any(|p| p.id == id && p.gen == gen && p.anim.target()) {
            return;
        }
        if self.popups.hover == Some(id) || self.popups.drag.is_some_and(|(d, _)| d == id) {
            if let Some(after) = hold(false, None, self.run.anim_scale) {
                fx.push(Effect::Timer { after, msg: Msg::PopupExpire(id, gen) });
            }
            return;
        }
        let had_target = self.popups.targeted();
        self.popup_leave(id, now);
        if self.notif.items.iter().any(|n| n.id == id && n.transient) {
            fx.push(Effect::Run(Action::NotifExpire(id)));
        }
        self.popups_admit(now, fx);
        self.arm_hide_when_idle(had_target, fx);
    }

    pub(super) fn popup_restart(&mut self, id: u32, now: Instant, fx: &mut Vec<Effect>) {
        let Some(item) = self.notif.items.iter().find(|n| n.id == id) else { return };
        let (urgent, timeout) = (item.urgent, item.timeout_ms);
        self.gens.popup = self.gens.popup.wrapping_add(1);
        let gen = self.gens.popup;
        let Some(p) = self.popups.live.iter_mut().find(|p| p.id == id) else { return };
        p.anim.set(true, now);
        p.gen = gen;
        p.dx = 0.0;
        p.slide = None;
        if let Some(after) = hold(urgent, timeout, self.run.anim_scale) {
            fx.push(Effect::Timer { after, msg: Msg::PopupExpire(id, gen) });
        }
    }

    pub(super) fn popup_leave(&mut self, id: u32, now: Instant) {
        if let Some(p) = self.popups.live.iter_mut().find(|p| p.id == id) {
            p.anim.set(false, now);
        }
    }

    pub(super) fn popup_activate(&mut self, id: u32, now: Instant, fx: &mut Vec<Effect>) {
        let Some(item) = self.notif.items.iter().find(|n| n.id == id) else { return };
        if item.default_action {
            fx.push(Effect::Run(Action::NotifActivate(id, "default".to_string())));
        } else {
            fx.push(Effect::Run(Action::NotifRemove(id)));
        }
        self.drop_notif(id);
        self.popup_gone(id, now, fx);
    }

    pub(super) fn popup_dismiss(&mut self, id: u32, now: Instant, fx: &mut Vec<Effect>) {
        self.popup_gone(id, now, fx);
        fx.push(Effect::Run(Action::NotifRemove(id)));
    }

    fn popup_gone(&mut self, id: u32, now: Instant, fx: &mut Vec<Effect>) {
        let had_target = self.popups.targeted();
        self.popup_leave(id, now);
        self.popups_admit(now, fx);
        self.arm_hide_when_idle(had_target, fx);
    }

    fn arm_hide_when_idle(&mut self, had_target: bool, fx: &mut Vec<Effect>) {
        if had_target && !self.popups.targeted() && self.popups.queued.is_empty() {
            self.arm_hide(fx);
        }
    }

    pub(super) fn popup_hover(&mut self, id: u32, over: bool, now: Instant) {
        if over {
            self.popups.hover = Some(id);
            self.island.touch(now);
        } else if self.popups.hover == Some(id) {
            self.popups.hover = None;
        }
    }

    pub(super) fn popup_drag_start(&mut self, id: u32, x: f32) {
        self.popups.drag = Some((id, x));
        if let Some(p) = self.popups.live.iter_mut().find(|p| p.id == id) {
            p.slide = None;
        }
    }

    pub(super) fn popup_drag_move(&mut self, x: f32, now: Instant) {
        let Some((id, press)) = self.popups.drag else { return };
        if let Some(p) = self.popups.live.iter_mut().find(|p| p.id == id) {
            p.dx = x - press;
        }
        self.island.touch(now);
    }

    pub(super) fn popup_drag_end(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some((id, _)) = self.popups.drag.take() else { return };
        let Some(p) = self.popups.live.iter_mut().find(|p| p.id == id) else { return };
        let dx = p.dx;
        if dx.abs() >= NOTIF_DRAG_PX {
            p.slide = Some(Chase::new(dx, tau(self.run.anim_scale, 0.05)));
            p.dx = dx.signum() * POPUP_FLY_PX;
            self.popup_dismiss(id, now, fx);
        } else if dx != 0.0 {
            p.slide = Some(Chase::new(dx, tau(self.run.anim_scale, 0.05)));
            p.dx = 0.0;
        }
    }

    pub(super) fn popups_step(&mut self, now: Instant, dt: f32) {
        for p in &mut self.popups.live {
            p.anim.step(now);
            if let Some(c) = &mut p.slide {
                c.step(p.dx, dt);
                if !c.moving(p.dx) {
                    p.slide = None;
                }
            }
        }
        let hover = self.popups.hover;
        self.popups.live.retain(|p| p.anim.target() || p.anim.active() || Some(p.id) == hover);
    }

    pub fn popups(&self) -> Vec<(&notify::Notif, f32, f32)> {
        self.popups
            .live
            .iter()
            .filter_map(|p| {
                let item = self.notif.items.iter().find(|n| n.id == p.id)?;
                let dx = p.slide.as_ref().map(|c| c.get()).unwrap_or(p.dx);
                Some((item, p.anim.k(), dx))
            })
            .collect()
    }

    pub fn popups_more(&self) -> usize {
        self.popups.queued.len()
    }

    pub fn popups_active(&self) -> bool {
        self.popups.live.iter().any(|p| p.anim.active() || p.slide.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_urgent_notification_never_expires_on_its_own() {
        assert_eq!(hold(true, None, 1.0), None);
        assert_eq!(hold(true, Some(1500), 1.0), None, "urgency wins over the sender's timeout");
        assert_eq!(hold(false, Some(0), 1.0), None, "an explicit zero means sticky");
        assert_eq!(hold(false, None, 1.0), Some(Duration::from_millis(POPUP_HOLD_MS)));
        assert_eq!(hold(false, Some(1500), 1.0), Some(Duration::from_millis(1500)));
        assert_eq!(hold(false, Some(10), 1.0), Some(Duration::from_millis(POPUP_MIN_MS)), "a blink is held long enough to read");
        assert_eq!(hold(false, Some(600_000), 1.0), Some(Duration::from_millis(POPUP_MAX_MS)), "and nothing camps forever");
    }
}
