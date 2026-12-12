#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    pub fn has(&self, x: f32, y: f32) -> bool {
        self.w > 0.0 && self.h > 0.0 && self.contains(x, y)
    }

    pub fn mix(self, to: Rect, k: f32) -> Rect {
        let at = |a: f32, b: f32| crate::motion::lerp(a, b, k);
        Rect { x: at(self.x, to.x), y: at(self.y, to.y), w: at(self.w, to.w), h: at(self.h, to.h) }
    }

    pub fn shifted(self, from: Rect, to: Rect) -> Rect {
        Rect { x: self.x + to.x - from.x, y: self.y + to.y - from.y, w: self.w + to.w - from.w, h: self.h + to.h - from.h }
    }
}

pub fn nearest(rects: &[Rect], x: f32, y: f32) -> Option<usize> {
    rects
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let d = |r: &Rect| {
                let (cx, cy) = r.center();
                (cx - x).powi(2) + (cy - y).powi(2)
            };
            d(a).total_cmp(&d(b))
        })
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_is_inclusive_and_empty_rects_never_have_a_point() {
        let r = Rect { x: 10.0, y: 10.0, w: 20.0, h: 5.0 };
        assert!(r.contains(10.0, 10.0));
        assert!(r.contains(30.0, 15.0));
        assert!(!r.contains(9.9, 10.0));
        assert!(r.has(20.0, 12.0));
        assert!(!Rect::default().has(0.0, 0.0));
    }

    #[test]
    fn nearest_picks_the_closest_center() {
        let rects = [Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, Rect { x: 100.0, y: 0.0, w: 10.0, h: 10.0 }];
        assert_eq!(nearest(&rects, 4.0, 4.0), Some(0));
        assert_eq!(nearest(&rects, 96.0, 4.0), Some(1));
        assert_eq!(nearest(&[], 0.0, 0.0), None);
    }

    #[test]
    fn right_and_bottom_are_the_far_edges() {
        let r = Rect { x: 3.0, y: 4.0, w: 5.0, h: 6.0 };
        assert_eq!(r.right(), 8.0);
        assert_eq!(r.bottom(), 10.0);
        assert_eq!(r.center(), (5.5, 7.0));
    }
}
