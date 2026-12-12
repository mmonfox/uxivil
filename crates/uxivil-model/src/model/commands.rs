use super::*;

impl Model {
    pub(super) fn ipc(&mut self, cmd: Command, now: Instant, fx: &mut Vec<Effect>) {
        let was_open = self.nav.is_open();
        match cmd {
            Command::TogglePanel => self.handle(Msg::TogglePanel, now, fx),
            Command::ToggleCal => self.handle(Msg::ToggleCal, now, fx),
            Command::TogglePage(p) => self.toggle_page(p, now, fx),
            Command::OpenPanel => self.open_root(now, fx),
            Command::OpenPage(p) => self.show(p, now, fx),
            Command::Close => self.dismiss(now, fx),
            Command::VolumeUp | Command::VolumeDown => {
                let step = if cmd == Command::VolumeUp { VOL_STEP } else { -VOL_STEP };
                let pct = (self.audio.volume as i16 + step).clamp(0, 100) as u8;
                self.audio.volume = pct;
                self.push(Which::Vol, pct, now, fx);
                self.peek(Peek::Volume, now, fx);
            }
            Command::BrightnessUp | Command::BrightnessDown if self.backlight.available => {
                let step = if cmd == Command::BrightnessUp { VOL_STEP } else { -VOL_STEP };
                let pct = (self.backlight.percent as i16 + step).clamp(0, 100) as u8;
                self.backlight.percent = pct;
                self.push(Which::Bright, pct, now, fx);
                self.peek(Peek::Brightness, now, fx);
            }
            Command::BrightnessUp | Command::BrightnessDown => {}
            Command::Mute => {
                self.handle(Msg::ToggleMute, now, fx);
                self.peek(Peek::Volume, now, fx);
            }
            Command::MicMute => self.handle(Msg::ToggleMicMute, now, fx),
            Command::MediaPlayPause => {
                self.handle(Msg::MediaPlayPause, now, fx);
                self.peek(Peek::Media, now, fx);
            }
            Command::MediaNext => {
                self.handle(Msg::MediaNext, now, fx);
                self.peek(Peek::Media, now, fx);
            }
            Command::MediaPrev => {
                self.handle(Msg::MediaPrev, now, fx);
                self.peek(Peek::Media, now, fx);
            }
            Command::MediaSeek(secs) => self.media_seek_command(secs, now, fx),
            Command::MediaNextPlayer => self.media_next_player(now),
            Command::Edit(on) => {
                self.open_root(now, fx);
                let want = on.unwrap_or(!self.drag.live);
                self.grid_edit(want, now, fx);
            }
            Command::EditGrab(x, y) => self.edit_grab(x as f32, y as f32, now),
            Command::EditMove(x, y) => self.edit_move(x as f32, y as f32, now),
            Command::EditDrop => self.edit_drop(now, fx),
            Command::Peek(Peek::Copy) => {
                if self.clip.last.is_none() {
                    self.clip.last = match self.color.recents.first() {
                        Some(hex) => Some(Copied::Color { swatch: hex.clone(), value: hex.clone() }),
                        None => self.emoji_recents().first().map(|item| Copied::Emoji { item, typed: false }),
                    };
                }
                self.peek(Peek::Copy, now, fx);
            }
            Command::Peek(p) => self.peek(p, now, fx),
            Command::ScrollUp => self.handle(Msg::Wheel(WHEEL_PX, self.paging.list.content()), now, fx),
            Command::ScrollDown => self.handle(Msg::Wheel(-WHEEL_PX, self.paging.list.content()), now, fx),
            Command::Toast(s) => self.toast(&s, now, fx),
            Command::CalAdd(text) => {
                self.show(Page::Cal, now, fx);
                self.cal_add_text(&text, now, fx);
            }
            Command::Emoji(q) => {
                self.show(Page::Emoji, now, fx);
                self.handle(Msg::EmojiQuery(q), now, fx);
                self.run.focus_want = Some(Field::Emoji);
            }
            Command::Screenshot => self.handle(Msg::Screenshot, now, fx),
            Command::Record if self.caps.record => self.record(!self.rec.on, now, fx),
            Command::Record => {}
            Command::Pick => self.handle(Msg::PickColor, now, fx),
            Command::Lock => self.handle(Msg::Power(PowerAction::Lock), now, fx),
            Command::Timer(spec) => {
                self.show(Page::Timer, now, fx);
                match spec {
                    Some(text) => {
                        self.timer.draft = text;
                        self.timer_submit(now);
                    }
                    None => self.timer_cancel_all(now),
                }
            }
            Command::NotifDismiss(id) => self.handle(Msg::NotifRemove(id), now, fx),
            Command::NotifAct(id, key) => self.handle(Msg::NotifAct(id, key), now, fx),
            Command::AppsQuery(q) => {
                self.show(Page::Apps, now, fx);
                self.handle(Msg::AppsQuery(q), now, fx);
                self.run.focus_want = Some(Field::Search);
            }
            Command::FilesCd(path) => {
                self.show(Page::Files, now, fx);
                self.files_enter(path, now, fx);
            }
        }
        if !was_open && self.nav.is_open() {
            self.idle_close(now, fx);
        }
    }
}

pub(super) fn sync_anim(anim: &mut Anim, on: bool, seen: bool, now: Instant) {
    if seen {
        anim.set(on, now);
    } else {
        anim.snap(on);
    }
}

pub(super) fn level(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 100.0).round() as u8
}

impl Model {
    pub(super) fn hidden_action(&mut self, a: Action, now: Instant, fx: &mut Vec<Effect>) {
        self.dismiss(now, fx);
        self.run_hidden(a, fx);
    }

}

impl Model {
    pub(super) fn dev_open(&mut self, what: &str, now: Instant, fx: &mut Vec<Effect>) {
        self.island.show(now);
        self.island.motion(true, now);
        match what {
            "panel" => self.open_root(now, fx),
            "power" => {
                self.open_root(now, fx);
                self.power(PowerAction::PowerOff, now, fx);
            }
            "toast" => {
                self.open_root(now, fx);
                self.toast("Connected to wifi'); DROP TABLE Networks;--", now, fx);
            }
            p => {
                if let Some(page) = Page::parse(p) {
                    self.show(page, now, fx);
                }
            }
        }
    }

    pub(super) fn picked(&mut self, hex: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        let Some(hex) = hex else { return };
        self.color.recents = uxivil_core::color::history();
        self.show(Page::Color, now, fx);
        self.idle_close(now, fx);
        self.clip.last = Some(Copied::Color { swatch: hex.clone(), value: hex });
    }

    pub(super) fn toast_hide(&mut self, g: u32, now: Instant) {
        if g == self.gens.toast {
            self.prompt.toast.set(false, now);
        }
    }

    pub(super) fn ipc_idle(&mut self, g: u32, now: Instant, fx: &mut Vec<Effect>) {
        if g == self.gens.ipc && !self.island.live(now, IDLE_LIVE) && !self.drag.live && self.prompt.pw.is_none() && self.prompt.dialog.is_none() {
            self.dismiss(now, fx);
        }
    }
    pub(super) fn toast(&mut self, s: &str, now: Instant, fx: &mut Vec<Effect>) {
        self.island.show(now);
        self.idle_close(now, fx);
        self.prompt.toast_text = s.to_string();
        self.gens.toast = self.gens.toast.wrapping_add(1);
        self.prompt.toast.set(true, now);
        fx.push(Effect::Timer { after: Duration::from_millis(dur(self.run.anim_scale, TOAST_MS)), msg: Msg::ToastHide(self.gens.toast) });
    }

}
