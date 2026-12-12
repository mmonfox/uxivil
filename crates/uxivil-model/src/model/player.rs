use super::*;

pub const TIMES_HOLD_MS: u64 = 1000;
pub const SEEK_DEAF: Duration = Duration::from_millis(600);
pub const SEEK_GUARD: Duration = Duration::from_millis(2000);
pub const SEEK_AGREE: Duration = Duration::from_millis(2000);
pub const ART_MS: u64 = 200;
pub const TITLE_MS: u64 = 200;

#[derive(Debug, Clone, Copy)]
pub struct Seek {
    pub from: Duration,
    pub to: Duration,
    pub at: Instant,
}

#[derive(Debug, Clone)]
pub struct Playback {
    pub preferred: Option<String>,
    pub sampled: Duration,
    pub at: Instant,
    pub shown: Duration,
    pub scrub: Option<f32>,
    pub seek: Option<Seek>,
    pub times: bool,
    pub who: Switch<u64>,
    pub art: Switch<u64>,
    pub prev_art: Option<media::Player>,
    gen: u32,
}

impl Playback {
    pub(super) fn new(a: f32, now: Instant) -> Self {
        Self {
            preferred: None,
            sampled: Duration::ZERO,
            at: now,
            shown: Duration::ZERO,
            scrub: None,
            seek: None,
            times: false,
            who: Switch::new(0, dur(a, TITLE_MS)),
            art: Switch::new(0, dur(a, ART_MS)),
            prev_art: None,
            gen: 0,
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.who.rescale(dur(a, TITLE_MS));
        self.art.rescale(dur(a, ART_MS));
    }

    pub(super) fn active(&self) -> bool {
        self.who.active() || self.art.active()
    }

    pub(super) fn step(&mut self, now: Instant) {
        self.who.step(now);
        self.art.step(now);
        if !self.art.active() {
            self.prev_art = None;
        }
    }
}

pub fn played(sampled: Duration, at: Instant, now: Instant, playing: bool, length: Duration) -> Duration {
    let elapsed = if playing { now.saturating_duration_since(at) } else { Duration::ZERO };
    let played = sampled + elapsed;
    if length.is_zero() {
        played
    } else {
        played.min(length)
    }
}

pub fn gap(a: Duration, b: Duration) -> Duration {
    a.abs_diff(b)
}

pub fn seek_to(frac: f32, length: Duration) -> Duration {
    length.mul_f32(frac.clamp(0.0, 1.0))
}

pub fn fraction(played: Duration, length: Duration) -> f32 {
    if length.is_zero() {
        return 0.0;
    }
    (played.as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0)
}

pub fn time_text(d: Duration) -> String {
    uxivil_core::clock::mmss(d.as_secs())
}

fn art_key(p: &media::Player) -> u64 {
    id_hash(&p.track) ^ id_hash(&p.art_url)
}

impl Model {
    pub fn player(&self) -> Option<&media::Player> {
        media::preferred(&self.media.players, self.playback.preferred.as_deref())
    }

    pub fn player_of(&self, key: u64) -> Option<&media::Player> {
        self.media.players.iter().find(|p| id_hash(&p.bus) == key)
    }

    pub fn art_of(&self, key: u64) -> Option<&media::Player> {
        self.playback.prev_art.as_ref().filter(|p| art_key(p) == key).or_else(|| self.media.players.iter().find(|p| art_key(p) == key))
    }

    pub fn media_seekable(&self) -> bool {
        self.player().is_some_and(|p| p.seekable())
    }

    pub fn media_length(&self) -> Duration {
        self.player().map(|p| p.length).unwrap_or_default()
    }

    pub fn media_played(&self) -> Duration {
        self.playback.shown
    }

    pub fn media_fraction(&self) -> f32 {
        match self.playback.scrub {
            Some(f) => f,
            None => fraction(self.playback.shown, self.media_length()),
        }
    }

    pub fn media_times(&self) -> (String, String) {
        (time_text(self.media_played()), time_text(self.media_length()))
    }

    pub(super) fn media_live(&self) -> bool {
        self.playback.scrub.is_some() || (self.nav.is_open() && self.nav.at_root() && self.media_seekable() && self.player().is_some_and(|p| p.playing))
    }

    pub(super) fn media_play_pause(&mut self, fx: &mut Vec<Effect>) {
        let Some(bus) = self.player().map(|p| p.bus.clone()) else { return };
        if let Some(p) = self.media.players.iter_mut().find(|p| p.bus == bus) {
            p.playing = !p.playing;
        }
        fx.push(Effect::Run(Action::MediaPlayPause(bus)));
    }

    pub(super) fn media_next(&mut self, fx: &mut Vec<Effect>) {
        if let Some(p) = self.player() {
            fx.push(Effect::Run(Action::MediaNext(p.bus.clone())));
        }
    }

    pub(super) fn media_prev(&mut self, fx: &mut Vec<Effect>) {
        if let Some(p) = self.player() {
            fx.push(Effect::Run(Action::MediaPrev(p.bus.clone())));
        }
    }

    pub(super) fn media_next_player(&mut self, now: Instant) {
        if self.media.count() < 2 {
            return;
        }
        let here = self.player().map(|p| p.bus.clone());
        let i = here.and_then(|b| self.media.players.iter().position(|p| p.bus == b)).unwrap_or(0);
        let next = self.media.players[(i + 1) % self.media.count()].bus.clone();
        self.playback.preferred = Some(next);
        self.sync_playback(None, now);
    }

    pub(super) fn media_icon(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.media.count() > 1 {
            self.media_next_player(now);
            return;
        }
        if let Some(p) = self.player() {
            fx.push(Effect::Run(Action::MediaRaise(p.bus.clone())));
        }
    }

    pub(super) fn media_press(&mut self, frac: f32, now: Instant) {
        if !self.media_seekable() {
            return;
        }
        self.playback.scrub = Some(frac.clamp(0.0, 1.0));
        self.playback.times = true;
        self.island.touch(now);
    }

    pub(super) fn media_drag(&mut self, frac: f32) {
        if self.playback.scrub.is_some() {
            self.playback.scrub = Some(frac.clamp(0.0, 1.0));
        }
    }

    pub(super) fn media_release(&mut self, frac: f32, now: Instant, fx: &mut Vec<Effect>) {
        if self.playback.scrub.take().is_none() {
            return;
        }
        let to = seek_to(frac, self.media_length());
        self.media_seek(to, now, fx);
        self.playback.gen = self.playback.gen.wrapping_add(1);
        fx.push(Effect::Timer { after: Duration::from_millis(dur(self.run.anim_scale, TIMES_HOLD_MS)), msg: Msg::MediaTimesEnd(self.playback.gen) });
    }

    pub(super) fn media_times_end(&mut self, g: u32) {
        if g == self.playback.gen && self.playback.scrub.is_none() {
            self.playback.times = false;
        }
    }

    pub(super) fn media_seek_command(&mut self, secs: u64, now: Instant, fx: &mut Vec<Effect>) {
        if !self.player().is_some_and(|p| p.can_seek) {
            return;
        }
        let want = Duration::from_secs(secs);
        let length = self.media_length();
        self.media_seek(if length.is_zero() { want } else { want.min(length) }, now, fx);
    }

    fn media_seek(&mut self, to: Duration, now: Instant, fx: &mut Vec<Effect>) {
        let Some(p) = self.player() else { return };
        let (bus, track) = (p.bus.clone(), p.track.clone());
        self.playback.seek = Some(Seek { from: self.playback.shown, to, at: now });
        self.playback.sampled = to;
        self.playback.at = now;
        self.playback.shown = to;
        fx.push(Effect::Run(Action::MediaSeek(bus, track, to)));
    }

    pub(super) fn media_sample(&mut self, m: media::Media, now: Instant, fx: &mut Vec<Effect>) {
        let before = self.player().map(|p| p.title.clone());
        let before_player = self.player().cloned();
        self.media = m;
        if self.playback.preferred.as_deref().is_some_and(|b| self.media.find(b).is_none()) {
            self.playback.preferred = None;
        }
        let fresh = self.player().map(|p| (p.title.clone(), p.playing, p.position));
        self.sync_playback(before_player, now);
        let Some((title, playing, position)) = fresh else { return };
        if Some(&title) != before.as_ref() {
            self.playback.seek = None;
        }
        if self.playback.scrub.is_none() && position != self.playback.sampled && self.seek_settled(position, playing, now) {
            self.playback.sampled = position;
            self.playback.at = now;
        }
        let new_track = playing && !title.is_empty() && Some(&title) != before.as_ref();
        if new_track && before.is_some() {
            self.peek(Peek::Media, now, fx);
        }
    }

    fn seek_settled(&mut self, position: Duration, playing: bool, now: Instant) -> bool {
        let Some(seek) = self.playback.seek else { return true };
        let since = now.saturating_duration_since(seek.at);
        let target = if playing { seek.to + since } else { seek.to };
        if gap(position, target) <= SEEK_AGREE || since >= SEEK_GUARD {
            self.playback.seek = None;
            return true;
        }
        if since < SEEK_DEAF || gap(position, seek.from) < gap(position, target) {
            return false;
        }
        self.playback.seek = None;
        true
    }

    fn sync_playback(&mut self, before: Option<media::Player>, now: Instant) {
        let keys = self.player().map(|p| (id_hash(&p.bus), art_key(p)));
        let Some((who, art)) = keys else { return };
        if art != self.playback.art.get() {
            self.playback.prev_art = before;
        }
        self.playback.who.go(who, now);
        self.playback.art.go(art, now);
    }

    pub(super) fn media_step(&mut self, now: Instant) {
        self.playback.step(now);
        let Some((playing, length)) = self.player().map(|p| (p.playing, p.length)) else {
            self.playback.shown = Duration::ZERO;
            return;
        };
        self.playback.shown = match self.playback.scrub {
            Some(f) => seek_to(f, length),
            None => played(self.playback.sampled, self.playback.at, now, playing, length),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    const LEN: Duration = Duration::from_secs(200);

    #[test]
    fn a_playing_position_grows_with_the_clock_and_a_paused_one_stands_still() {
        let sampled = Duration::from_secs(10);
        assert_eq!(played(sampled, at(0), at(0), true, LEN), sampled);
        assert_eq!(played(sampled, at(0), at(2500), true, LEN), Duration::from_millis(12500));
        assert_eq!(played(sampled, at(0), at(9000), false, LEN), sampled, "a paused player never moves between samples");
        assert_eq!(played(sampled, at(9000), at(0), true, LEN), sampled, "a sample from the future never runs backwards");
    }

    #[test]
    fn a_position_never_runs_past_the_track_length() {
        assert_eq!(played(Duration::from_secs(199), at(0), at(60_000), true, LEN), LEN);
        assert_eq!(played(Duration::from_secs(199), at(0), at(60_000), true, Duration::ZERO), Duration::from_secs(259), "with no length there is nothing to clamp to");
    }

    #[test]
    fn a_pointer_fraction_becomes_a_position_and_back() {
        assert_eq!(seek_to(0.0, LEN), Duration::ZERO);
        assert_eq!(seek_to(0.25, LEN), Duration::from_secs(50));
        assert_eq!(seek_to(1.0, LEN), LEN);
        assert_eq!(seek_to(-3.0, LEN), Duration::ZERO, "a pointer left of the track lands at the start");
        assert_eq!(seek_to(4.0, LEN), LEN, "a pointer right of it lands at the end");
        assert_eq!(fraction(Duration::from_secs(50), LEN), 0.25);
        assert_eq!(fraction(Duration::from_secs(50), Duration::ZERO), 0.0);
        assert_eq!(fraction(Duration::from_secs(900), LEN), 1.0);
    }

    #[test]
    fn a_time_pair_reads_as_minutes_and_padded_seconds() {
        assert_eq!(time_text(Duration::ZERO), "0:00");
        assert_eq!(time_text(Duration::from_millis(9900)), "0:09", "seconds round down so the elapsed time never overshoots");
        assert_eq!(time_text(Duration::from_secs(61)), "1:01");
        assert_eq!(time_text(Duration::from_secs(3671)), "61:11");
    }
}
