use super::*;

use std::time::{Duration, Instant};

fn at(ms: u64) -> Instant {
    static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
}

#[test]
fn anim_runs_forward_then_back() {
    let mut a = Anim::new(100, 200);
    a.set(true, at(0));
    a.step(at(50));
    assert!((a.progress() - 0.5).abs() < 1e-4);
    assert!(a.active());
    a.step(at(200));
    assert!(a.settled_on());
    a.set(false, at(200));
    a.step(at(300));
    assert!((a.progress() - 0.5).abs() < 1e-4);
    assert!(a.step(at(500)));
    assert!(a.settled_off());
}

#[test]
fn an_entering_and_a_leaving_presence_sum_to_a_constant_width() {
    let mut going = Anim::new(140, 140);
    going.snap(true);
    going.set(false, at(0));
    let mut coming = Anim::new(140, 140);
    coming.set(true, at(0));
    for ms in [0, 20, 40, 70, 100, 120, 140] {
        going.step(at(ms));
        coming.step(at(ms));
        let sum = going.k() + coming.k();
        assert!((sum - 1.0).abs() < 1e-4, "at {ms}: {sum}");
    }
}

#[test]
fn reversal_keeps_the_visual_value_continuous() {
    for cut in [10u64, 30, 55, 80, 95] {
        let mut a = Anim::new(100, 100);
        a.set(true, at(0));
        a.step(at(cut));
        let k = a.k();
        a.set(false, at(cut));
        assert!((a.k() - k).abs() < 1e-4, "hide at {cut}");
        a.step(at(cut + 5));
        assert!(a.k() < k);
        let k2 = a.k();
        a.set(true, at(cut + 5));
        assert!((a.k() - k2).abs() < 1e-4, "reveal at {cut}");
    }
}

#[test]
fn eased_curve_is_monotonic_and_bounded() {
    let mut last = -1.0;
    for i in 0..=20 {
        let k = out_quart(i as f32 / 20.0);
        assert!(k >= last && (0.0..=1.0).contains(&k));
        last = k;
    }
    assert_eq!(in_out(0.0), 0.0);
    assert_eq!(in_out(1.0), 1.0);
    assert!((in_out(0.5) - 0.5).abs() < 1e-5);
}

#[test]
fn a_third_target_takes_over_without_an_alpha_jump() {
    let mut s = Switch::new(1, 100);
    s.go(2, at(0));
    s.step(at(10));
    s.go(3, at(10));
    assert_eq!(s.get(), 2, "a target arriving before the handover point waits");
    assert_eq!(s.target(), 3);
    s.step(at(40));
    let before = s.layers(1.0, 20.0).1.alpha;
    s.go(3, at(40));
    assert_eq!(s.get(), 3, "past the handover point the new target takes over at once");
    assert_eq!(s.prev(), Some(2));
    let after = s.layers(1.0, 20.0).0.unwrap().alpha;
    assert!((before - after).abs() < 1e-4, "{before} vs {after}");
}

#[test]
fn switch_hands_over_and_settles() {
    let mut s = Switch::new(1, 100);
    assert!(!s.active());
    s.go(1, at(0));
    assert!(!s.active());
    s.go(2, at(0));
    assert_eq!(s.prev(), Some(1));
    assert_eq!(s.get(), 2);
    let (out, into) = s.layers(1.0, 20.0);
    assert_eq!(out.as_ref().unwrap().alpha, 1.0);
    assert_eq!(into.alpha, 0.0);
    assert_eq!(into.shift, 20.0);
    s.step(at(30));
    let (out, into) = s.layers(1.0, 20.0);
    let out = out.as_ref().unwrap();
    assert!(out.alpha > 0.0 && out.alpha < 1.0);
    assert!(into.alpha > 0.0, "the next page is already arriving while the old one leaves");
    s.step(at(50));
    assert!(s.k() > 0.0 && s.k() < 1.0);
    s.step(at(85));
    let (_, into) = s.layers(1.0, 20.0);
    assert!(into.alpha > 0.3 && into.alpha < 1.0);
    s.step(at(100));
    assert!(!s.active());
    assert_eq!(s.k(), 1.0);
    let (out, into) = s.layers(1.0, 20.0);
    assert!(out.is_none());
    assert_eq!(into.shift, 0.0);
}

#[test]
fn switch_back_mid_flight_reverses_instead_of_restarting() {
    let mut s = Switch::new(1, 100);
    s.go(2, at(0));
    s.step(at(30));
    s.go(1, at(30));
    assert_eq!(s.get(), 1);
    assert_eq!(s.prev(), Some(2));
    assert!((s.anim.progress() - 0.7).abs() < 1e-4);
    s.step(at(60));
    assert!(!s.active());
}

#[test]
fn a_page_switch_never_has_a_moment_with_neither_page_inked() {
    let (mut out, mut into) = (2.0, -1.0);
    for i in 0..=200 {
        let p = i as f32 / 200.0;
        assert!((fade_out(p) + fade_in(p) - 1.0).abs() <= 1e-5, "the two inks add up to one page at {p}: {} + {}", fade_out(p), fade_in(p));
        assert!(fade_out(p) <= out + 1e-6 && fade_in(p) >= into - 1e-6, "not monotonic at {p}");
        assert!((fade_out(p) - fade_in(1.0 - p)).abs() <= 1e-6, "the two curves mirror, so a reversal is continuous at {p}");
        out = fade_out(p);
        into = fade_in(p);
    }
    assert_eq!(fade_in(0.0), 0.0);
    assert_eq!(fade_in(1.0), 1.0);
    assert_eq!(fade_out(0.0), 1.0);
    assert_eq!(fade_out(1.0), 0.0);
}

#[test]
fn reversing_a_page_switch_keeps_both_inks_continuous() {
    for cut in [5u64, 20, 35, 50, 65, 80, 95] {
        let mut s = Switch::new(1, 100);
        s.go(2, at(0));
        s.step(at(cut));
        let (out, into) = s.layers(1.0, 20.0);
        let (leaving, arriving) = (out.unwrap().alpha, into.alpha);
        s.go(1, at(cut));
        let (out, into) = s.layers(1.0, 20.0);
        assert!((into.alpha - leaving).abs() < 1e-4, "page 1 jumps at {cut}");
        assert!((out.unwrap().alpha - arriving).abs() < 1e-4, "page 2 jumps at {cut}");
    }
}

#[test]
fn a_third_target_waits_until_the_current_switch_settles() {
    let mut s = Switch::new(1, 100);
    s.go(2, at(0));
    s.step(at(10));
    s.go(3, at(10));
    assert_eq!(s.get(), 2);
    assert_eq!(s.target(), 3);
    let (out, _) = s.layers(1.0, 20.0);
    assert_eq!(out.unwrap().value, 1);
    s.step(at(100));
    assert_eq!(s.get(), 3);
    assert_eq!(s.prev(), Some(2));
    assert_eq!(s.k(), 0.0);
    s.step(at(200));
    assert!(!s.active());
    assert_eq!(s.target(), 3);
}

#[test]
fn going_back_to_the_current_value_cancels_a_pending_target() {
    let mut s = Switch::new(1, 100);
    s.go(2, at(0));
    s.go(3, at(10));
    s.go(2, at(20));
    s.step(at(100));
    assert_eq!(s.get(), 2);
    assert!(!s.active());
}

#[test]
fn chase_converges_and_snaps_when_close() {
    let mut c = Chase::new(0.0, 0.05);
    c.step(1.0, 0.05);
    assert!(c.get() > 0.6 && c.get() < 0.7);
    for _ in 0..20 {
        c.step(1.0, 0.05);
    }
    assert_eq!(c.get(), 1.0);
    assert!(!c.moving(1.0));
}

#[test]
fn a_chase_that_reports_no_motion_has_already_landed_on_its_target() {
    for (from, to, dt) in [(0.0, 1.0, 0.016), (0.3, 0.301, 0.016), (1.0, 0.17, 0.033), (0.0, 0.89, 0.007)] {
        let mut c = Chase::new(from, 0.12);
        for _ in 0..1000 {
            c.step(to, dt);
            if !c.moving(to) {
                break;
            }
        }
        assert_eq!(c.get(), to, "the step that stops the motion lands it, since no tick comes after it ({from} -> {to})");
    }
}

#[test]
fn wheel_clamps_to_content() {
    let mut s = Scroller::new(100.0, SCROLL_TAU);
    s.wheel(-500.0, 250.0);
    assert_eq!(s.target, 150.0);
    s.wheel(1000.0, 250.0);
    assert_eq!(s.target, 0.0);
    s.wheel(-50.0, 80.0);
    assert_eq!(s.target, 0.0);
}

#[test]
fn position_eases_toward_the_target() {
    let mut s = Scroller::new(100.0, SCROLL_TAU);
    s.wheel(-100.0, 300.0);
    assert!(s.moving());
    s.step(0.02);
    assert!(s.offset() > 0.0 && s.offset() < 100.0);
    for _ in 0..50 {
        s.step(0.05);
    }
    assert_eq!(s.offset(), 100.0);
    assert!(!s.moving());
}
