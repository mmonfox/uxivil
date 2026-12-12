use super::*;

#[derive(Debug, Clone)]
pub struct Paging {
    pub(super) drag: Option<f32>,
    pub(super) base: i32,
    pub list: Scroller,
}

impl Paging {
    pub(super) fn new(a: f32) -> Self {
        Self { drag: None, base: 0, list: Scroller::new(LIST_MAX, tau(a, SCROLL_TAU)) }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.list.set_tau(tau(a, SCROLL_TAU));
    }
}

impl Model {
    pub(super) fn page_drag_start(&mut self, x: f32) {
        self.paging.drag = Some(x);
        self.paging.base = match self.nav.page() {
            Some(Page::Apps) => self.launcher.page.target() as i32,
            Some(Page::Cal) => self.cal.page.target(),
            _ => 0,
        };
    }

    pub(super) fn page_drag_move(&mut self, x: f32, now: Instant) {
        let Some(press) = self.paging.drag else { return };
        self.island.touch(now);
        let dx = x - press;
        let d = -dx.signum() as i32;
        let steps = (dx.abs() / SWIPE_PX).floor() as i32;
        let p = (dx.abs() / SWIPE_PX).fract();
        match self.nav.page() {
            Some(Page::Apps) => {
                let last = self.app_pages().saturating_sub(1) as i32;
                let from = (self.paging.base + d * steps).clamp(0, last);
                let to = (from + d).clamp(0, last);
                self.launcher.page.hold(from as usize, to as usize, p, now);
            }
            Some(Page::Cal) => {
                let from = self.paging.base + d * steps;
                self.cal.page.hold(from, from + d, p, now);
            }
            _ => {}
        }
    }

    pub(super) fn page_drag_end(&mut self, now: Instant) {
        if self.paging.drag.take().is_none() {
            return;
        }
        match self.nav.page() {
            Some(Page::Apps) => {
                let commit = self.launcher.page.progress() >= 0.5;
                self.launcher.page.release(commit, now);
            }
            Some(Page::Cal) => {
                let commit = self.cal.page.progress() >= 0.5;
                self.cal.page.release(commit, now);
            }
            _ => {}
        }
    }

    pub(super) fn wheel(&mut self, dy: f32, content: f32, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        match self.nav.page() {
            Some(Page::Apps) => {
                let n = self.notches(dy);
                for _ in 0..n.abs() {
                    self.handle(Msg::AppsPage(-n.signum()), now, fx);
                }
            }
            Some(_) => {
                self.paging.list.set_content(content);
                self.paging.list.wheel(dy, self.paging.list.content());
            }
            None => {}
        }
    }

    pub(super) fn list_content(&mut self, p: Page, height: f32) {
        if self.nav.page() == Some(p) {
            self.paging.list.set_content(height);
        }
    }

    pub(super) fn cal_scroll(&mut self, dy: f32, now: Instant) {
        let n = self.notches(dy);
        for _ in 0..n.abs() {
            self.cal_flip(-n.signum(), now);
        }
    }
}
