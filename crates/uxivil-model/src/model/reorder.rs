use super::*;

const ROW_POS_TAU: f32 = 0.06;
const LIFT_MS: u64 = 140;

#[derive(Debug, Clone)]
pub struct Reorder<K> {
    pos: Vec<(K, Chase)>,
    drag: Option<(K, f32)>,
    lift: Anim,
    cursor: f32,
    tau: f32,
}

impl<K: Clone + PartialEq> Reorder<K> {
    pub(super) fn new(a: f32) -> Self {
        Self { pos: Vec::new(), drag: None, lift: Anim::new(dur(a, LIFT_MS), dur(a, LIFT_MS)), cursor: 0.0, tau: tau(a, ROW_POS_TAU) }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.tau = tau(a, ROW_POS_TAU);
        let t = self.tau;
        for (_, c) in &mut self.pos {
            c.set_tau(t);
        }
        self.lift.rescale(dur(a, LIFT_MS), dur(a, LIFT_MS));
    }

    pub fn dragging(&self) -> Option<K> {
        self.drag.as_ref().map(|(k, _)| k.clone())
    }

    pub fn lift_k(&self) -> f32 {
        self.lift.k()
    }

    pub fn slot(&self, rows: &[K], k: &K) -> f32 {
        let last = rows.len().saturating_sub(1) as f32;
        match &self.drag {
            Some((d, grab)) if d == k => (self.cursor - grab).clamp(0.0, last),
            _ => rows.iter().position(|x| x == k).unwrap_or(0) as f32,
        }
    }

    pub fn y(&self, rows: &[K], k: &K) -> f32 {
        self.pos.iter().find(|(x, _)| x == k).map(|(_, c)| c.get()).unwrap_or_else(|| self.slot(rows, k))
    }

    pub(super) fn grab(&mut self, rows: &[K], y: f32, now: Instant, movable: impl Fn(K) -> bool) {
        self.cursor = y;
        let at = y.floor().max(0.0) as usize;
        let Some(k) = rows.get(at).filter(|k| movable((*k).clone())) else { return };
        self.drag = Some((k.clone(), y - at as f32));
        self.lift.set(true, now);
    }

    pub(super) fn moved(&mut self, rows: &[K], y: f32) -> Option<(K, usize)> {
        let (k, grab) = self.drag.clone()?;
        self.cursor = y;
        let last = rows.len().saturating_sub(1) as f32;
        let to = (y - grab).round().clamp(0.0, last) as usize;
        (rows.iter().position(|x| *x == k) != Some(to)).then_some((k, to))
    }

    pub(super) fn drop(&mut self, now: Instant) -> Option<K> {
        self.lift.set(false, now);
        self.drag.take().map(|(k, _)| k)
    }

    pub(super) fn step(&mut self, rows: &[K], now: Instant, dt: f32) {
        self.keep(rows);
        let targets: Vec<f32> = self.pos.iter().map(|(k, _)| self.slot(rows, k)).collect();
        for ((_, c), target) in self.pos.iter_mut().zip(targets) {
            c.step(target, dt);
        }
        self.lift.step(now);
    }

    pub(super) fn moving(&self, rows: &[K]) -> bool {
        self.pos.iter().any(|(k, c)| c.moving(self.slot(rows, k))) || self.lift.active()
    }

    pub(super) fn snap(&mut self, rows: &[K]) {
        self.keep(rows);
        for (k, c) in &mut self.pos {
            let at = rows.iter().position(|x| x == k).unwrap_or(0) as f32;
            c.snap(at);
        }
        self.lift.snap(self.drag.is_some());
    }

    fn keep(&mut self, rows: &[K]) {
        self.pos.retain(|(k, _)| rows.contains(k));
        for (at, k) in rows.iter().enumerate() {
            if !self.pos.iter().any(|(x, _)| x == k) {
                self.pos.push((k.clone(), Chase::new(at as f32, self.tau)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + std::time::Duration::from_millis(ms)
    }

    fn rows() -> Vec<&'static str> {
        vec!["a", "b", "c", "d"]
    }

    #[test]
    fn a_row_sits_where_the_list_says_until_it_is_picked_up() {
        let mut r: Reorder<&str> = Reorder::new(1.0);
        let rows = rows();
        assert_eq!(r.slot(&rows, &"c"), 2.0);
        r.grab(&rows, 2.5, at(0), |_| true);
        assert_eq!(r.dragging(), Some("c"), "the row under the cursor is the one carried");
        assert_eq!(r.slot(&rows, &"c"), 2.0, "and it starts where it was, not where the cursor is");
        r.moved(&rows, 0.8);
        assert_eq!(r.slot(&rows, &"c"), 0.3, "it follows the cursor by the distance it was grabbed at");
        assert_eq!(r.slot(&rows, &"a"), 0.0, "the rows it has not passed stay put");
    }

    #[test]
    fn a_carried_row_names_the_place_it_would_land_and_only_when_that_place_changes() {
        let mut r: Reorder<&str> = Reorder::new(1.0);
        let rows = rows();
        r.grab(&rows, 2.0, at(0), |_| true);
        assert_eq!(r.moved(&rows, 2.4), None, "a nudge that lands on its own place asks for nothing");
        assert_eq!(r.moved(&rows, 0.9), Some(("c", 1)), "and one that passes a row asks to go there");
        assert_eq!(r.moved(&rows, -5.0), Some(("c", 0)), "carrying it off the top lands on the first place");
        assert_eq!(r.moved(&rows, 99.0), Some(("c", 3)), "and off the bottom on the last");
    }

    #[test]
    fn a_row_that_may_not_move_is_never_picked_up() {
        let mut r: Reorder<&str> = Reorder::new(1.0);
        let rows = rows();
        r.grab(&rows, 1.0, at(0), |k| k != "b");
        assert_eq!(r.dragging(), None);
        assert_eq!(r.moved(&rows, 3.0), None, "and nothing follows the cursor");
    }

    #[test]
    fn dropping_gives_the_row_back_and_a_second_drop_has_nothing_to_give() {
        let mut r: Reorder<&str> = Reorder::new(1.0);
        let rows = rows();
        r.grab(&rows, 0.0, at(0), |_| true);
        assert_eq!(r.drop(at(10)), Some("a"));
        assert_eq!(r.drop(at(20)), None);
        assert_eq!(r.slot(&rows, &"a"), 0.0, "and it sits where the list says again");
    }

    #[test]
    fn a_row_that_leaves_the_list_is_forgotten_and_a_new_one_starts_in_its_own_place() {
        let mut r: Reorder<&str> = Reorder::new(1.0);
        r.snap(&rows());
        assert_eq!(r.y(&rows(), &"d"), 3.0);
        let shorter = vec!["a", "d"];
        r.snap(&shorter);
        assert_eq!(r.y(&shorter, &"d"), 1.0, "the row that stayed moves up to where it now is");
        let longer = vec!["a", "d", "e"];
        r.step(&longer, at(0), 0.016);
        assert_eq!(r.y(&longer, &"e"), 2.0, "and a row that has just arrived starts in its place rather than at the top");
    }
}
