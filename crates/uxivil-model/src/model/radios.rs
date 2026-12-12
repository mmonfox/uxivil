use super::*;

const SWITCH_MS: u64 = 170;

#[derive(Debug, Clone)]
pub struct Radios {
    pub sw_wifi: Anim,
    pub sw_bt: Anim,
    pub sw_dnd: Anim,
    pub night: bool,
    pub(super) night_due: Option<bool>,
    pub(super) quiet_due: Option<bool>,
    pub wifi_busy: Option<String>,
    pub bt_busy: Option<String>,
}

pub(super) fn window_due(from: u64, until: u64, minute: u32) -> Option<bool> {
    if from >= HOUR_NEVER {
        return None;
    }
    let (start, end, now) = (from * 60, (until % 24) * 60, u64::from(minute));
    Some(if start <= end { (start..end).contains(&now) } else { now >= start || now < end })
}

fn edge(last: &mut Option<bool>, due: Option<bool>) -> Option<bool> {
    if *last == due {
        return None;
    }
    *last = due;
    due
}

impl Radios {
    pub(super) fn new(a: f32) -> Self {
        Self {
            sw_wifi: Anim::new(dur(a, SWITCH_MS), dur(a, SWITCH_MS)),
            sw_bt: Anim::new(dur(a, SWITCH_MS), dur(a, SWITCH_MS)),
            sw_dnd: Anim::new(dur(a, SWITCH_MS), dur(a, SWITCH_MS)),
            night: false,
            night_due: None,
            quiet_due: None,
            wifi_busy: None,
            bt_busy: None,
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        for x in [&mut self.sw_wifi, &mut self.sw_bt, &mut self.sw_dnd] {
            x.rescale(dur(a, SWITCH_MS), dur(a, SWITCH_MS));
        }
    }
}

impl Model {
    pub(super) fn set_bt(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.bt.powered = on;
        self.radios.sw_bt.set(on, now);
        fx.push(Effect::Run(Action::SetBt(on)));
    }

    pub(super) fn bt_connect(&mut self, path: String, fx: &mut Vec<Effect>) {
        self.radios.bt_busy = Some(path.clone());
        fx.push(Effect::Run(Action::BtConnect(path)));
    }

    pub(super) fn bt_forget(&mut self, path: String, now: Instant, fx: &mut Vec<Effect>) {
        fx.push(Effect::Run(Action::BtForget(path)));
        self.toast("Device forgotten", now, fx);
    }

    pub(super) fn bt_result(&mut self, err: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        self.radios.bt_busy = None;
        if let Some(e) = err {
            self.toast(&e, now, fx);
        }
    }

    pub(super) fn set_vpn(&mut self, name: String, on: bool, fx: &mut Vec<Effect>) {
        if let Some(v) = self.net.vpns.iter_mut().find(|v| v.name == name) {
            v.active = on;
        }
        fx.push(Effect::Run(Action::SetVpn(name, on)));
    }
}

impl Model {
    pub(super) fn set_wifi(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.net.wifi_enabled = on;
        self.radios.sw_wifi.set(on, now);
        fx.push(Effect::Run(Action::SetWifi(on)));
        self.toast(if on { "Wi-Fi on" } else { "Wi-Fi off" }, now, fx);
    }

    pub(super) fn set_air(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.air.on = on;
        fx.push(Effect::Run(Action::SetAirplane(on)));
        self.toast(if on { "Airplane mode on" } else { "Airplane mode off" }, now, fx);
    }

    pub(super) fn set_dnd(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.notif.paused = on;
        self.radios.sw_dnd.set(on, now);
        fx.push(Effect::Run(Action::SetDnd(on)));
    }

    pub(super) fn set_night(&mut self, on: bool, fx: &mut Vec<Effect>) {
        self.radios.night = on;
        fx.push(Effect::Run(Action::SetNight(on)));
    }

    pub(super) fn clock_sample(&mut self, c: clock::Clock, now: Instant, fx: &mut Vec<Effect>) {
        self.clock = c;
        self.schedules(now, fx);
    }

    pub(super) fn schedules(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let (cfg, minute) = (&self.settings.cfg, self.clock.minute);
        let night = minute.filter(|_| self.caps.night).and_then(|m| window_due(cfg.night_from, cfg.night_until, m));
        let quiet = minute.and_then(|m| window_due(cfg.quiet_from, cfg.quiet_until, m));
        if let Some(on) = edge(&mut self.radios.night_due, night).filter(|on| *on != self.radios.night) {
            self.set_night(on, fx);
        }
        if let Some(on) = edge(&mut self.radios.quiet_due, quiet).filter(|on| *on != self.notif.paused) {
            self.set_dnd(on, now, fx);
        }
    }

    pub(super) fn net_sample(&mut self, n: network::Network, now: Instant) {
        let enabled = self.net.wifi_enabled;
        self.net = n;
        if self.radios.wifi_busy.is_some() {
            self.net.wifi_enabled = enabled;
        }
        self.sync_switches(now);
        self.seen.net = true;
    }

    pub(super) fn bt_sample(&mut self, b: bluetooth::Bluetooth, now: Instant) {
        self.bt = b;
        self.sync_switches(now);
        self.seen.bt = true;
    }
}

impl Model {
    pub(super) fn profile_cycle(&mut self, fx: &mut Vec<Effect>) {
        let Some(next) = profiles::next(&self.profiles.list, &self.profiles.active) else { return };
        self.profiles.active = next.clone();
        fx.push(Effect::Run(Action::SetProfile(next)));
    }

    pub fn profile_label(&self) -> String {
        profiles::label(&self.profiles.active)
    }
}
