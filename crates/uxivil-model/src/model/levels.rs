use super::*;
use uxivil_core::sysmon::Load;

#[derive(Debug, Clone, Default)]
pub struct Pushes {
    pub(super) vol: Throttle,
    pub(super) mic: Throttle,
    pub(super) bright: Throttle,
    pub(super) stream: Throttle,
    pub(super) stream_id: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub(super) audio: bool,
    pub(super) backlight: bool,
    pub(super) kb: bool,
    pub(super) net: bool,
    pub(super) bt: bool,
    pub(super) notif: bool,
}

const VOL_CHASE_TAU: f32 = 0.07;
const METER_TAU: f32 = 0.12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Meter {
    Cpu,
    Memory,
    Disk,
    Heat,
}

impl Meter {
    pub const ALL: [Meter; 4] = [Meter::Cpu, Meter::Memory, Meter::Disk, Meter::Heat];

    pub fn label(self) -> &'static str {
        match self {
            Meter::Cpu => "Processor",
            Meter::Memory => "Memory",
            Meter::Disk => "Disk",
            Meter::Heat => "Temperature",
        }
    }

    fn reading(self, l: &Load) -> Option<u8> {
        if !l.available {
            return None;
        }
        match self {
            Meter::Cpu => Some(l.cpu),
            Meter::Memory => Some(l.mem),
            Meter::Disk => l.disk,
            Meter::Heat => l.temp,
        }
    }

    fn fill(self, l: &Load) -> f32 {
        self.reading(l).map_or(0.0, |v| v.min(100) as f32 / 100.0)
    }

    fn warns_at(self) -> u8 {
        match self {
            Meter::Heat => 85,
            _ => 90,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Levels {
    pub peek_vol: Chase,
    pub peek_bright: Chase,
    pub vol_shown: Chase,
    pub meters: Bank<Meter, Chase>,
}

impl Levels {
    pub(super) fn new(a: f32) -> Self {
        Self {
            peek_vol: Chase::new(0.0, tau(a, VOL_CHASE_TAU)),
            peek_bright: Chase::new(0.0, tau(a, VOL_CHASE_TAU)),
            vol_shown: Chase::new(0.0, tau(a, VOL_CHASE_TAU)),
            meters: Bank::from_keys(Meter::ALL, |_| Chase::new(0.0, tau(a, METER_TAU))),
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.peek_vol.set_tau(tau(a, VOL_CHASE_TAU));
        self.peek_bright.set_tau(tau(a, VOL_CHASE_TAU));
        self.vol_shown.set_tau(tau(a, VOL_CHASE_TAU));
        self.meters.rescale(|c| c.set_tau(tau(a, METER_TAU)));
    }
}

use super::commands::level;

impl Model {
    pub fn meter_text(&self, m: Meter) -> String {
        match (m.reading(&self.load), m) {
            (None, _) => "–".to_string(),
            (Some(v), Meter::Heat) => format!("{v}°"),
            (Some(v), _) => format!("{v}%"),
        }
    }

    pub fn meter_warns(&self, m: Meter) -> bool {
        m.reading(&self.load).is_some_and(|v| v >= m.warns_at())
    }

    pub fn meter_shown(&self, m: Meter) -> f32 {
        self.levels.meters.get(m).map_or(0.0, Chase::get)
    }

    pub(super) fn meters_step(&mut self, dt: f32) {
        let load = &self.load;
        self.levels.meters.step(|m, c| c.step(m.fill(load), dt));
    }

    pub(super) fn meters_moving(&self) -> bool {
        self.levels.meters.iter().any(|(m, c)| c.moving(m.fill(&self.load)))
    }

    fn took(&mut self, which: Which, id: u32, v: f32) -> u8 {
        let pct = level(v);
        self.set_level(which, id, pct);
        if which == Which::Vol {
            self.levels.vol_shown.snap(pct as f32 / 100.0);
        }
        pct
    }

    pub(super) fn drag_level(&mut self, which: Which, id: u32, v: f32, now: Instant, fx: &mut Vec<Effect>) {
        let pct = self.took(which, id, v);
        if which == Which::Stream && self.push.stream_id != id {
            if let Some(p) = self.push.stream.flush(now) {
                fx.push(Effect::Run(Action::SetStreamVolume(self.push.stream_id, p)));
            }
            self.push.stream_id = id;
        }
        self.push(which, pct, now, fx);
    }

    pub(super) fn release_level(&mut self, which: Which, id: u32, v: f32, now: Instant, fx: &mut Vec<Effect>) {
        let pct = self.took(which, id, v);
        self.throttle(which).finish(now);
        fx.push(Effect::Run(self.write(which, id, pct)));
    }

    pub(super) fn flush_level(&mut self, which: Which, gen: u32, now: Instant, fx: &mut Vec<Effect>) {
        let id = self.push.stream_id;
        if self.throttle(which).gen() != gen {
            return;
        }
        if let Some(v) = self.throttle(which).flush(now) {
            fx.push(Effect::Run(self.write(which, id, v)));
        }
    }

    pub(super) fn audio_sample(&mut self, a: audio::Audio, now: Instant, fx: &mut Vec<Effect>) {
        let external = self.seen.audio && (a.volume != self.audio.volume || a.muted != self.audio.muted) && !self.push.vol.busy();
        self.seen.audio = true;
        self.audio = a;
        if external {
            self.peek(Peek::Volume, now, fx);
        }
    }
    pub(super) fn set_level(&mut self, which: Which, id: u32, pct: u8) {
        match which {
            Which::Vol => self.audio.volume = pct,
            Which::Mic => {
                if let Some(m) = &mut self.audio.mic {
                    m.volume = pct;
                }
            }
            Which::Bright => self.backlight.percent = pct,
            Which::Stream => {
                if let Some(s) = self.audio.streams.iter_mut().find(|s| s.id == id) {
                    s.volume = pct;
                }
            }
        }
    }

    pub(super) fn write(&self, which: Which, id: u32, pct: u8) -> Action {
        match which {
            Which::Vol => Action::SetVolume(pct),
            Which::Mic => Action::SetMicVolume(pct),
            Which::Bright => Action::SetBacklight(pct),
            Which::Stream => Action::SetStreamVolume(id, pct),
        }
    }

    pub(super) fn throttle(&mut self, which: Which) -> &mut Throttle {
        match which {
            Which::Vol => &mut self.push.vol,
            Which::Mic => &mut self.push.mic,
            Which::Bright => &mut self.push.bright,
            Which::Stream => &mut self.push.stream,
        }
    }

    pub(super) fn push(&mut self, which: Which, pct: u8, now: Instant, fx: &mut Vec<Effect>) {
        let id = self.push.stream_id;
        match self.throttle(which).push(pct, now) {
            Push::Send(v) => fx.push(Effect::Run(self.write(which, id, v))),
            Push::Wait => {
                let gen = self.throttle(which).gen();
                fx.push(Effect::Timer { after: THROTTLE, msg: Msg::Flush(which, gen) });
            }
            Push::Queued => {}
        }
    }
}
