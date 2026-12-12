use super::*;

pub const EMOJI_MAX: usize = 64;

#[derive(Debug, Clone)]
pub struct EmojiPick {
    pub recents: Vec<String>,
    pub query: String,
    pub search: Anim,
    pub sel: usize,
    pub(super) hits: Vec<&'static emoji::Emoji>,
}

impl EmojiPick {
    pub(super) fn new(a: f32, recents: Vec<String>) -> Self {
        Self { recents, query: String::new(), search: Anim::new(dur(a, 180), dur(a, 160)), sel: 0, hits: Vec::new() }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.search.rescale(dur(a, 180), dur(a, 160));
    }
}

#[derive(Debug, Clone, Default)]
pub struct ColorPick {
    pub recents: Vec<String>,
}

impl Model {
    pub(super) fn emoji_pick(&mut self, glyph: String, now: Instant, fx: &mut Vec<Effect>) {
        let Some(item) = emoji::find(&glyph) else { return };
        let mods = self.run.mods;
        let copied = mods.ctrl || !self.caps.type_text;
        fx.push(Effect::Run(Action::EmojiPick(glyph.clone())));
        if copied {
            fx.push(Effect::Run(Action::Copy(glyph)));
        } else {
            self.run.typing = true;
            fx.push(Effect::Run(Action::EmojiType(glyph)));
        }
        if !mods.shift {
            self.dismiss(now, fx);
        }
        self.copied(Copied::Emoji { item, typed: !copied }, now, fx);
    }

    pub(super) fn emoji_typed_out(&mut self) {
        self.run.typing = false;
    }

    pub(super) fn emoji_recents_loaded(&mut self, recents: Vec<String>) {
        self.emoji.recents = recents;
    }

    pub(super) fn mods(&mut self, mods: Mods) {
        self.run.mods = mods;
    }

    pub(super) fn emoji_pick_selected(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if let Some(item) = self.emoji.hits.get(self.emoji.sel) {
            let glyph = item.glyph.to_string();
            self.emoji_pick(glyph, now, fx);
        }
    }

    pub(super) fn emoji_query(&mut self, q: String, now: Instant) {
        self.island.touch(now);
        if self.emoji.query != q {
            self.paging.list.reset();
        }
        self.emoji.search.set(!q.is_empty(), now);
        self.emoji.query = q;
        self.emoji.sel = 0;
        self.refresh_emoji_hits();
    }

    pub(super) fn emoji_typed(&mut self, t: String, now: Instant, fx: &mut Vec<Effect>) {
        if self.emoji.query.is_empty() && !t.chars().any(char::is_control) {
            self.handle(Msg::EmojiQuery(t), now, fx);
            self.run.focus_want = Some(Field::Emoji);
        }
    }

    pub(super) fn scroll_to(&mut self, y: f32, now: Instant) {
        self.island.touch(now);
        self.paging.list.drag_to(y, self.paging.list.content());
    }

    pub(super) fn emoji_jump(&mut self, y: f32, now: Instant) {
        self.island.touch(now);
        self.paging.list.to(y, self.paging.list.content());
    }

    pub(super) fn emoji_move(&mut self, d: i32, now: Instant) {
        self.island.touch(now);
        let n = self.emoji.hits.len();
        if n > 0 {
            self.emoji.sel = (self.emoji.sel as i32 + d).rem_euclid(n as i32) as usize;
        }
    }

    pub(super) fn refresh_emoji_hits(&mut self) {
        self.emoji.hits = emoji::search(&self.emoji.query, &self.emoji.recents, EMOJI_MAX);
        self.emoji.sel = self.emoji.sel.min(self.emoji.hits.len().saturating_sub(1));
    }

    pub fn emoji_recents(&self) -> Vec<&'static emoji::Emoji> {
        self.emoji.recents.iter().filter_map(|g| emoji::find(g)).collect()
    }

    pub fn emoji_hits(&self) -> &[&'static emoji::Emoji] {
        &self.emoji.hits
    }

    pub fn emoji_searching(&self) -> bool {
        !self.emoji.query.is_empty()
    }
}

impl Model {
    pub(super) fn typed(&mut self, t: String, now: Instant, fx: &mut Vec<Effect>) {
        match self.nav.page() {
            Some(Page::Emoji) => self.emoji_typed(t, now, fx),
            Some(Page::Files) => self.files_typed(t, now, fx),
            _ => self.apps_typed(t, now, fx),
        }
    }

    pub(super) fn moved(&mut self, step: Step, now: Instant, fx: &mut Vec<Effect>) {
        let Some(page) = self.nav.page() else { return self.dash_move(step, now, fx) };
        let d = step.by(self.cols(page));
        match page {
            Page::Emoji => self.emoji_move(d, now),
            Page::Files => self.files_move(d, now),
            _ if self.list_move(d, now) => {}
            _ => self.apps_move(step, now),
        }
    }

    pub(super) fn submitted(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        match self.nav.page() {
            Some(Page::Cal) if self.cal.add.is_some() => self.cal_add_submit(now, fx),
            Some(Page::CalSources) if self.cal.account.is_some() => self.cal_account_save(now, fx),
            Some(Page::Emoji) => self.emoji_pick_selected(now, fx),
            Some(Page::Apps) => self.apps_launch_selected(now, fx),
            Some(Page::Files) => self.files_press_hovered(now, fx),
            None => self.dash_press(now, fx),
            _ => self.list_press(now, fx),
        }
    }
}
