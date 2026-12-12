use super::*;

#[derive(Debug, Clone, Default)]
pub struct Board {
    pub available: bool,
    pub entries: Vec<String>,
    pub pictures: Vec<uxivil_core::clipboard::Picture>,
    pub hover: Option<u64>,
    pub confirm: Confirm,
    pub(super) swipe: Swipe<u64>,
    pub leaving: Leaving<u64, (usize, String)>,
}

pub fn one_line(entry: &str) -> String {
    let mut out = String::with_capacity(entry.len());
    let mut space = false;
    for c in entry.chars() {
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
    }
    out
}

impl Model {
    pub(super) fn clip_sample(&mut self, sample: uxivil_core::clipboard::Clipboard) {
        self.board.available = sample.available;
        self.board.entries = sample.entries;
        self.board.pictures = sample.pictures;
    }

    pub(super) fn clip_entered(&mut self, fx: &mut Vec<Effect>) {
        self.board.hover = None;
        self.board.confirm.disarm();
        self.paging.list.reset();
        fx.push(Effect::Run(Action::ClipWatch(true)));
    }

    pub(super) fn clip_left(&mut self, fx: &mut Vec<Effect>) {
        self.board.confirm.disarm();
        fx.push(Effect::Run(Action::ClipWatch(false)));
    }

    pub(super) fn clip_pick(&mut self, entry: String, now: Instant, fx: &mut Vec<Effect>) {
        fx.push(Effect::Run(Action::ClipCopy(entry)));
        self.dismiss(now, fx);
    }

    pub(super) fn clip_remove(&mut self, id: u64, fx: &mut Vec<Effect>) {
        let Some(row) = self.board.entries.iter().position(|e| crate::presence::id_of(e) == id) else { return };
        let entry = self.board.entries.remove(row);
        for (at, _) in self.board.leaving.values_mut() {
            if *at > row {
                *at -= 1;
            }
        }
        self.board.leaving.enter(id, (row, entry));
        fx.push(Effect::Run(Action::ClipSave(self.board.entries.clone())));
    }

    pub(super) fn clip_hover(&mut self, id: u64, over: bool) {
        self.board.hover = hover(self.board.hover, id, over);
    }

    pub(super) fn clip_clear(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if !self.board.confirm.tap(self.run.anim_scale, Msg::ClipClearIdle, fx) {
            self.island.touch(now);
            return;
        }
        let cleared: Vec<String> = self.board.entries.drain(..).collect();
        for (i, entry) in cleared.into_iter().enumerate() {
            self.board.leaving.enter(crate::presence::id_of(&entry), (i, entry));
        }
        self.board.hover = None;
        fx.push(Effect::Run(Action::ClipSave(Vec::new())));
    }

    pub(super) fn clip_clear_idle(&mut self, g: u32) {
        self.board.confirm.expire(g);
    }

    pub fn clip_rows(&self) -> Vec<String> {
        self.board.entries.iter().map(|e| self.clip_shown(e)).collect()
    }

    pub fn clip_shown(&self, entry: &str) -> String {
        if !uxivil_core::clipboard::is_image(entry) {
            return one_line(entry);
        }
        match self.clip_picture(entry) {
            Some(p) => format!("Image {} \u{d7} {}", p.w, p.h),
            None => "Image".to_string(),
        }
    }

    pub fn clip_picture(&self, entry: &str) -> Option<&uxivil_core::clipboard::Picture> {
        self.board.pictures.iter().find(|p| p.entry == entry)
    }

    pub fn clip_empty(&self) -> bool {
        self.board.entries.is_empty()
    }
}

impl Model {
    pub(super) fn clip_drag_start(&mut self, id: u64, x: f32) {
        self.board.swipe.start(id, x);
    }

    pub(super) fn clip_drag_move(&mut self, x: f32, now: Instant) {
        self.board.swipe.moved(x);
        self.island.touch(now);
    }

    pub(super) fn clip_drag_end(&mut self, fx: &mut Vec<Effect>) {
        let Some((id, gone)) = self.board.swipe.end(self.run.anim_scale, NOTIF_DRAG_PX, NOTIF_FLY_PX) else { return };
        if gone {
            self.clip_remove(id, fx);
        }
    }

    pub fn clip_dx(&self, id: u64) -> f32 {
        self.board.swipe.dx(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_reads_as_one_line_of_single_spaces() {
        assert_eq!(one_line("a\nb\tc"), "a b c");
        assert_eq!(one_line("  lots   of\n\n space  "), "lots of space");
        assert_eq!(one_line(""), "");
    }
}
