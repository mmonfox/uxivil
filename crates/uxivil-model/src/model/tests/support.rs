use super::super::*;

pub use std::time::{Duration, Instant};

pub fn at(ms: u64) -> Instant {
    static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
}

pub fn model() -> Model {
    Model::new(Features::default(), at(0))
}

pub fn tuned(f: impl FnOnce(&mut uxivil_core::config::Config)) -> Features {
    let mut config = uxivil_core::config::Config::default();
    f(&mut config);
    Features { config, ..Features::default() }
}

pub fn scaled(a: f32) -> Features {
    tuned(|c| c.anim_scale = a)
}

pub fn typing_model() -> Model {
    Model::new(Features { type_text: true, ..Features::default() }, at(0))
}

pub fn runs(fx: &[Effect]) -> Vec<Action> {
    fx.iter().filter_map(|e| if let Effect::Run(a) = e { Some(a.clone()) } else { None }).collect()
}

pub fn settle(m: &mut Model, ms: u64) {
    for i in 0..=ms / 10 {
        m.update(Msg::Tick, at(ms.saturating_sub((ms / 10 - i) * 10)));
}
}

impl Model {
pub fn probe(&self) -> Vec<(String, f32)> {
    let mut v: Vec<(String, f32)> = Vec::new();
    let mut push = |name: &str, x: f32| v.push((name.to_string(), x));
    push("reveal", self.island.reveal.k());
    push("panel", self.nav.panel.k());
    push("margin", self.edge_margin() as f32);
    if self.island.visible() {
        let (out, into) = self.island.slot.layers(0.0, 0.0);
        if let Some(o) = out {
            push(&format!("slot:{:?}", o.value), o.alpha);
        }
        push(&format!("slot:{:?}", into.value), into.alpha);
        for (k, x) in self.presences.snapshot() {
            if matches!(k, Key::Dots | Key::LayoutBadge | Key::Music | Key::Bluetooth | Key::Vpn | Key::WifiStatus | Key::Battery | Key::Bell) {
                push(&format!("{k:?}"), x);
            }
        }
}
    if self.nav.panel.k() > 0.0 {
        let (out, into) = self.nav.view.layers(1.0, 1.0);
        if let Some(o) = out {
            push(&format!("view:{:?}", o.value), o.alpha);
        }
        push(&format!("view:{:?}", into.value), into.alpha);
            for (k, x) in self.presences.snapshot() {
            if !matches!(k, Key::Dots | Key::LayoutBadge | Key::Music | Key::Bluetooth | Key::Vpn | Key::WifiStatus | Key::Battery | Key::Bell) {
                push(&format!("{k:?}"), x);
            }
        }
        push("sw_wifi", self.radios.sw_wifi.k());
        push("sw_bt", self.radios.sw_bt.k());
        push("sw_dnd", self.radios.sw_dnd.k());
        push("modal", self.prompt.modal.k());
        push("search", self.launcher.search.k());
        push("apps_dot", self.launcher.dot.get());
        push("list", self.paging.list.offset());
        let (out, into) = self.launcher.page.layers(1.0, 1.0);
        if let Some(o) = out {
            push(&format!("apps:{}", o.value), o.alpha);
        }
        push(&format!("apps:{}", into.value), into.alpha);
        let (out, into) = self.cal.page.layers(1.0, 1.0);
        if let Some(o) = out {
            push(&format!("cal:{}", o.value), o.alpha);
        }
        push(&format!("cal:{}", into.value), into.alpha);
}
    push("toast", self.prompt.toast.k());
    push("peek_vol", self.levels.peek_vol.get());
    v
}
}
