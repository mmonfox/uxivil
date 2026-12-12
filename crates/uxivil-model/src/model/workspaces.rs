use super::*;

#[derive(Debug, Clone, Default)]
pub struct Spaces {
    pub(super) on: Vec<(i32, Anim)>,
    pub(super) leaving: Leaving<i32, hyprland::Workspace>,
}

impl Model {
    pub(super) fn ws_sample(&mut self, w: hyprland::State) {
        let gone: Vec<hyprland::Workspace> = self.ws.workspaces.iter().filter(|old| !w.workspaces.iter().any(|x| x.id == old.id)).cloned().collect();
        self.spaces.leaving.sweep(|id| w.workspaces.iter().any(|x| x.id == *id));
        for old in gone {
            self.spaces.leaving.enter(old.id, old);
        }
        self.ws = w;
        if self.nav.showing(Page::Apps) {
            self.refresh_hits();
        }
    }

    pub(super) fn ws_scroll(&mut self, dy: f32, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        let n = self.notches(dy);
        if n == 0 {
            return;
        }
        let ids: Vec<i32> = self.ws.workspaces.iter().map(|w| w.id).collect();
        let Some(at) = ids.iter().position(|id| *id == self.ws.active) else { return };
        let to = (at as i32 - n).clamp(0, ids.len().saturating_sub(1) as i32) as usize;
        if ids[to] != self.ws.active {
            self.handle(Msg::SwitchWs(ids[to]), now, fx);
        }
    }
}

impl Model {
    pub(super) fn switch_ws(&mut self, id: i32, fx: &mut Vec<Effect>) {
        self.ws.active = id;
        fx.push(Effect::Run(Action::SwitchWorkspace(id)));
    }
}

impl Model {
    pub(super) fn sync_ws_dots(&mut self, now: Instant) {
        let live: Vec<i32> = self.ws_dots().iter().map(|w| w.id).collect();
        let leaving: Vec<i32> = self.spaces.leaving.keys().copied().collect();
        let active = self.ws.active;
        let ms = dur(self.run.anim_scale, PRESENCE_MS);
        self.spaces.on.retain(|(id, _)| live.contains(id));
        for id in live {
            if !self.spaces.on.iter().any(|(x, _)| *x == id) {
                let mut a = Anim::new(ms, ms);
                a.snap(id == active);
                self.spaces.on.push((id, a));
            }
        }
        for (id, a) in &mut self.spaces.on {
            if !leaving.contains(id) {
                a.set(*id == active, now);
            }
        }
    }

    pub fn ws_k(&self, id: i32) -> f32 {
        self.spaces.on.iter().find(|(x, _)| *x == id).map(|(_, a)| a.k()).unwrap_or(f32::from(id == self.ws.active))
    }

    pub fn ws_dots(&self) -> Vec<&hyprland::Workspace> {
        let mut all: Vec<&hyprland::Workspace> = self.ws.workspaces.iter().chain(self.spaces.leaving.values()).collect();
        all.sort_by_key(|w| w.id);
        all
    }

    pub fn ws_index(&self) -> usize {
        self.ws_dots().iter().position(|w| w.id == self.ws.active).unwrap_or(0)
    }
}
