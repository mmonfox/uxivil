use iced::{Rectangle, Size, Transformation};
use uxivil_model::motion::{fade_in, fade_out, in_out, lerp, ramp, SIZE_END, SIZE_START};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub out_alpha: f32,
    pub in_alpha: f32,
    pub out_shift: f32,
    pub in_shift: f32,
    pub size: Size,
}

pub fn metrics(p: f32, dir: f32, from: Size, to: Size, travel: f32) -> Metrics {
    let p = p.clamp(0.0, 1.0);
    let k = in_out(ramp(p, SIZE_START, SIZE_END));
    let swap = travel == 0.0;
    Metrics {
        out_alpha: if swap { 1.0 - p } else { fade_out(p) },
        in_alpha: if swap { p } else { fade_in(p) },
        out_shift: (-dir * travel * in_out(p)).round(),
        in_shift: (dir * travel * (1.0 - in_out(p))).round(),
        size: Size::new(lerp(from.width, to.width, k).round(), lerp(from.height, to.height, k).round()),
    }
}

pub fn about(bounds: Rectangle, scale: f32, anchor: (f32, f32)) -> Transformation {
    let ax = bounds.x + bounds.width * anchor.0;
    let ay = bounds.y + bounds.height * anchor.1;
    Transformation::translate(ax * (1.0 - scale), ay * (1.0 - scale)) * Transformation::scale(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Size = Size { width: 300.0, height: 120.0 };
    const TO: Size = Size { width: 300.0, height: 260.0 };
    const TRAVEL: f32 = 18.0;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn ends_are_exact() {
        let a = metrics(0.0, 1.0, FROM, TO, TRAVEL);
        assert_eq!(a.out_alpha, 1.0);
        assert_eq!(a.in_alpha, 0.0);
        assert_eq!(a.out_shift, 0.0);
        assert_eq!(a.in_shift, TRAVEL);
        assert_eq!(a.size, FROM);
        let b = metrics(1.0, 1.0, FROM, TO, TRAVEL);
        assert_eq!(b.out_alpha, 0.0);
        assert_eq!(b.in_alpha, 1.0);
        assert_eq!(b.out_shift, -TRAVEL);
        assert_eq!(b.in_shift, 0.0);
        assert_eq!(b.size, TO);
    }

    #[test]
    fn mirrored_metrics_swap_roles() {
        for i in 0..=40 {
            let p = i as f32 / 40.0;
            let a = metrics(p, 1.0, FROM, TO, TRAVEL);
            let b = metrics(1.0 - p, -1.0, TO, FROM, TRAVEL);
            assert!(close(a.out_alpha, b.in_alpha), "alpha at {p}");
            assert!(close(a.in_alpha, b.out_alpha), "alpha at {p}");
            assert!(close(a.out_shift, b.in_shift), "shift at {p}");
            assert!(close(a.in_shift, b.out_shift), "shift at {p}");
            assert!((a.size.height - b.size.height).abs() < 1e-3, "height at {p}");
            assert!((a.size.width - b.size.width).abs() < 1e-3, "width at {p}");
        }
    }

    #[test]
    fn height_is_monotonic() {
        let mut last = -1.0;
        for i in 0..=100 {
            let h = metrics(i as f32 / 100.0, 1.0, FROM, TO, TRAVEL).size.height;
            assert!(h >= last - 1e-4, "height at {i}");
            last = h;
        }
    }

    #[test]
    fn the_two_layers_cross_fade_without_a_gap() {
        for i in 0..=200 {
            let m = metrics(i as f32 / 200.0, 1.0, FROM, TO, TRAVEL);
            let mirror = metrics(1.0 - i as f32 / 200.0, 1.0, FROM, TO, TRAVEL);
            assert!((m.out_alpha - mirror.in_alpha).abs() < 1e-5, "at {i}");
        }
    }

    #[test]
    fn an_in_place_swap_cross_dissolves_without_a_gap() {
        for i in 0..=100 {
            let p = i as f32 / 100.0;
            let m = metrics(p, 0.0, FROM, FROM, 0.0);
            assert!((m.out_alpha + m.in_alpha - 1.0).abs() < 1e-5, "at {i}");
        }
        let sliding = metrics(0.5, 1.0, FROM, TO, TRAVEL);
        assert!((sliding.out_alpha + sliding.in_alpha - 1.0).abs() < 1e-5, "a sliding switch is never emptier than a swap");
    }

    #[test]
    fn both_layers_travel_together() {
        for i in 0..=100 {
            let p = i as f32 / 100.0;
            let m = metrics(p, 1.0, FROM, TO, TRAVEL);
            assert!((m.in_shift - m.out_shift - TRAVEL).abs() <= 1.0, "at {i}: {} vs {}", m.out_shift, m.in_shift);
        }
    }

    #[test]
    fn a_sliding_switch_keeps_one_page_worth_of_ink_at_every_moment() {
        for i in 0..=200 {
            let m = metrics(i as f32 / 200.0, 1.0, FROM, TO, TRAVEL);
            assert!((m.out_alpha + m.in_alpha - 1.0).abs() <= 1e-5, "at {i}: {} + {}", m.out_alpha, m.in_alpha);
        }
        assert_eq!(metrics(0.0, 1.0, FROM, TO, TRAVEL).in_alpha, 0.0);
        assert_eq!(metrics(1.0, 1.0, FROM, TO, TRAVEL).out_alpha, 0.0);
    }

    #[test]
    fn alphas_are_monotonic() {
        let (mut out, mut into) = (2.0, -1.0);
        for i in 0..=200 {
            let m = metrics(i as f32 / 200.0, 1.0, FROM, TO, TRAVEL);
            assert!(m.out_alpha <= out + 1e-6, "out at {i}");
            assert!(m.in_alpha >= into - 1e-6, "in at {i}");
            out = m.out_alpha;
            into = m.in_alpha;
        }
    }

    #[test]
    fn the_card_resizes_in_the_middle_of_the_switch() {
        for i in 0..=200 {
            let p = i as f32 / 200.0;
            let m = metrics(p, 1.0, FROM, TO, TRAVEL);
            let k = in_out(ramp(p, SIZE_START, SIZE_END));
            assert!((m.size.height - lerp(FROM.height, TO.height, k).round()).abs() < 1e-4, "height at {i}");
        }
        assert_eq!(metrics(SIZE_START, 1.0, FROM, TO, TRAVEL).size, FROM);
        assert_eq!(metrics(SIZE_END, 1.0, FROM, TO, TRAVEL).size, TO);
    }

    #[test]
    fn alphas_match_metrics() {
        for i in 0..=20 {
            let p = i as f32 / 20.0;
            let (o, n) = crate::widgets::alphas(p);
            let m = metrics(p, 1.0, FROM, TO, TRAVEL);
            assert!(close(o, m.out_alpha));
            assert!(close(n, m.in_alpha));
        }
    }

    #[test]
    fn scaling_keeps_the_anchor_point_still() {
        let b = Rectangle { x: 110.0, y: 50.0, width: 300.0, height: 200.0 };
        let t = about(b, 1.04, (0.5, 0.5));
        let c = iced::Point::new(b.x + b.width / 2.0, b.y + b.height / 2.0);
        let moved = c * t;
        assert!((moved.x - c.x).abs() < 1e-3);
        assert!((moved.y - c.y).abs() < 1e-3);
        let corner = iced::Point::new(b.x, b.y) * t;
        assert!(corner.x < b.x);
        assert!(corner.y < b.y);
        assert_eq!(iced::Point::new(b.x, b.y) * about(b, 1.0, (0.5, 0.5)), iced::Point::new(b.x, b.y));
        let top = about(b, 0.8, (0.5, 0.0));
        let anchor = iced::Point::new(b.x + b.width / 2.0, b.y) * top;
        assert!((anchor.x - (b.x + b.width / 2.0)).abs() < 1e-3);
        assert!((anchor.y - b.y).abs() < 1e-3);
    }
}
