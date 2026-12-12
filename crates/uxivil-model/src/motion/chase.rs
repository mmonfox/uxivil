
#[derive(Debug, Clone)]
pub struct Chase {
    v: f32,
    tau: f32,
}

impl Chase {
    pub fn new(v: f32, tau: f32) -> Self {
        Self { v, tau }
    }

    pub fn get(&self) -> f32 {
        self.v
    }

    pub fn set_tau(&mut self, tau: f32) {
        self.tau = tau;
    }

    pub fn snap(&mut self, v: f32) {
        self.v = v;
    }

    pub fn moving(&self, target: f32) -> bool {
        (target - self.v).abs() >= 0.002
    }

    pub fn step(&mut self, target: f32, dt: f32) {
        if self.moving(target) {
            self.v += (target - self.v) * (1.0 - (-dt / self.tau).exp());
        }
        if !self.moving(target) {
            self.v = target;
        }
    }
}

#[derive(Debug, Clone)]
pub struct Scroller {
    pos: Chase,
    pub(super) target: f32,
    viewport: f32,
    content: f32,
}

pub const SCROLL_TAU: f32 = 0.045;

impl Scroller {
    pub fn new(viewport: f32, tau: f32) -> Self {
        Self { pos: Chase::new(0.0, tau), target: 0.0, viewport, content: 0.0 }
    }

    pub fn set_content(&mut self, content: f32) {
        if content > 0.0 {
            self.content = content;
            self.hold();
        }
    }

    pub fn content(&self) -> f32 {
        self.content
    }

    pub fn offset(&self) -> f32 {
        self.pos.get()
    }

    pub fn settling_at(&self) -> f32 {
        self.target
    }

    pub fn reset(&mut self) {
        self.target = 0.0;
        self.pos.snap(0.0);
    }

    pub fn set_tau(&mut self, tau: f32) {
        self.pos.set_tau(tau);
    }

    pub fn set_view(&mut self, view: f32) {
        if view > 0.0 {
            self.viewport = view;
            self.hold();
        }
    }

    fn end(&self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }

    fn hold(&mut self) {
        let end = self.end();
        if self.target > end {
            self.target = end;
        }
    }

    pub fn view(&self) -> f32 {
        self.viewport
    }

    pub fn to(&mut self, y: f32, content: f32) {
        self.set_content(content);
        self.target = y.clamp(0.0, self.end());
    }

    pub fn drag_to(&mut self, y: f32, content: f32) {
        self.to(y, content);
        self.pos.snap(self.target);
    }

    pub fn wheel(&mut self, dy: f32, content: f32) {
        self.set_content(content);
        self.target = (self.target - dy).clamp(0.0, self.end());
    }

    pub fn show(&mut self, i: usize, of: usize) {
        if of == 0 || self.content <= 0.0 {
            return;
        }
        let each = self.content / of as f32;
        let (top, bottom) = (i as f32 * each, (i + 1) as f32 * each);
        let lo = (bottom - self.viewport).min(top);
        self.target = self.target.clamp(lo, top).clamp(0.0, self.end());
    }

    pub fn step(&mut self, dt: f32) {
        self.pos.step(self.target, dt);
    }

    pub fn moving(&self) -> bool {
        self.pos.moving(self.target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrolled(content: f32, to: f32) -> Scroller {
        let mut s = Scroller::new(200.0, SCROLL_TAU);
        s.set_content(content);
        s.wheel(-to, content);
        s
    }

    #[test]
    fn a_list_that_shrinks_under_the_view_is_never_left_scrolled_past_its_end() {
        let mut s = scrolled(1000.0, 700.0);
        assert_eq!(s.settling_at(), 700.0);
        s.set_content(400.0);
        assert_eq!(s.settling_at(), 200.0, "a filter that leaves four rows must not show the blank below them");
        s.set_content(150.0);
        assert_eq!(s.settling_at(), 0.0, "content shorter than the view has nowhere to scroll to");
        s.set_content(1000.0);
        assert_eq!(s.settling_at(), 0.0, "and growing back does not restore a position the list no longer had");
    }

    #[test]
    fn a_taller_view_takes_up_the_slack_the_same_way() {
        let mut s = scrolled(1000.0, 700.0);
        s.set_view(500.0);
        assert_eq!(s.settling_at(), 500.0);
        s.set_view(1200.0);
        assert_eq!(s.settling_at(), 0.0);
    }

    #[test]
    fn a_wheel_stops_at_both_ends() {
        let mut s = scrolled(1000.0, 0.0);
        s.wheel(400.0, 1000.0);
        assert_eq!(s.settling_at(), 0.0, "scrolling up at the top stays at the top");
        s.wheel(-5000.0, 1000.0);
        assert_eq!(s.settling_at(), 800.0, "and down at the bottom stays at the bottom");
    }

    #[test]
    fn a_row_asked_for_is_brought_to_the_nearer_edge_and_a_visible_one_is_left_alone() {
        let mut s = scrolled(1000.0, 0.0);
        s.show(0, 10);
        assert_eq!(s.settling_at(), 0.0, "the first of ten is already in view");
        s.show(1, 10);
        assert_eq!(s.settling_at(), 0.0, "and so is the second");
        s.show(9, 10);
        assert_eq!(s.settling_at(), 800.0, "the last comes up to the bottom edge, not the top");
        s.show(8, 10);
        assert_eq!(s.settling_at(), 800.0, "a row already inside the view does not move the list");
        s.show(5, 10);
        assert_eq!(s.settling_at(), 500.0, "one above it comes down to the top edge");
        s.show(0, 10);
        assert_eq!(s.settling_at(), 0.0, "and the first comes back to the top edge");
    }

    #[test]
    fn a_row_taller_than_the_view_shows_its_top_rather_than_its_foot() {
        let mut s = scrolled(600.0, 0.0);
        s.show(1, 2);
        assert_eq!(s.settling_at(), 300.0, "a row of 300 in a view of 200 starts where the row starts");
        s.show(0, 2);
        assert_eq!(s.settling_at(), 0.0);
    }

    #[test]
    fn a_row_of_nothing_never_moves_the_list() {
        let mut s = scrolled(1000.0, 300.0);
        s.show(0, 0);
        assert_eq!(s.settling_at(), 300.0);
        let mut empty = Scroller::new(200.0, SCROLL_TAU);
        empty.show(4, 10);
        assert_eq!(empty.settling_at(), 0.0, "a list that has never been drawn has no row to travel to");
    }
}
