use super::*;
use uxivil_model::ipc::Command;
use uxivil_model::nav::Page;

fn sim() -> Sim {
    Sim::new(&Options::default())
}

fn pixel(shot: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 4] {
    let p = shot.pixels()[y as usize * shot.width() as usize + x as usize];
    [p.red(), p.green(), p.blue(), p.alpha()]
}

fn diff(a: [u8; 4], b: [u8; 4]) -> i32 {
    let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
    d(a[0], b[0]).max(d(a[1], b[1])).max(d(a[2], b[2]))
}

fn card_left(shot: &tiny_skia::Pixmap) -> f32 {
    let plain = render::backdrop(shot.width(), shot.height());
    let y = (crate::layout::CARD_TOP + crate::layout::CARD_RADIUS + 5.0) as u32;
    (0..shot.width()).find(|&x| diff(pixel(shot, x, y), pixel(&plain, x, y)) > 25).unwrap_or(0) as f32
}

#[derive(Debug, Clone, Copy)]
struct Bbox {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

fn bbox_diff(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>) -> Option<Bbox> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut any = false;
    for y in yr {
        for x in xr.clone() {
            if pixel(a, x, y) != pixel(b, x, y) {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    any.then_some(Bbox { x0: x0 as f32, y0: y0 as f32, x1: x1 as f32, y1: y1 as f32 })
}

fn bbox_vs_bg(shot: &tiny_skia::Pixmap, bg: [u8; 4], xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>) -> Option<Bbox> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut any = false;
    for y in yr {
        for x in xr.clone() {
            if diff(pixel(shot, x, y), bg) > 20 {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    any.then_some(Bbox { x0: x0 as f32, y0: y0 as f32, x1: x1 as f32, y1: y1 as f32 })
}

fn header_button_box(frame_left: f32, from_right: f32) -> (f32, f32, f32, f32) {
    let content_right = frame_left + crate::layout::PANEL_W - crate::layout::PAD;
    let right = content_right - from_right;
    let left = right - crate::layout::ICON_BTN;
    let top = crate::layout::CARD_TOP + crate::layout::PAD;
    let bottom = top + crate::layout::ICON_BTN;
    (left, top, right, bottom)
}

fn measure_button(sim: &mut Sim, (left, top, right, bottom): (f32, f32, f32, f32), right_margin: f32) -> (Bbox, Bbox) {
    let cx = (left + right) / 2.0;
    let cy = (top + bottom) / 2.0;

    let idle = sim.shot();
    sim.move_to(cx, cy);
    sim.tick(50);
    let hovered = sim.shot();

    let wash_xr = (left - 8.0) as u32..=(right + 8.0) as u32;
    let wash_yr = (top - 8.0) as u32..=(bottom + 8.0) as u32;
    let wash = bbox_diff(&hovered, &idle, wash_xr, wash_yr).expect("hovering the clear-all button must paint a wash");

    let bg = pixel(&idle, (left as u32).saturating_sub(3), cy as u32);
    let ink_xr = (left - 8.0) as u32..=(right + right_margin) as u32;
    let ink_yr = top as u32..=(bottom + 3.0) as u32;
    let ink = bbox_vs_bg(&idle, bg, ink_xr, ink_yr).expect("the clear-all glyph must ink something");

    (wash, ink)
}

fn assert_generous_margin(wash: Bbox, ink: Bbox, min_margin: f32, ctx: &str) {
    assert!(ink.x0 - wash.x0 >= min_margin, "{ctx}: left margin {} is under {min_margin} (wash {wash:?}, ink {ink:?})", ink.x0 - wash.x0);
    assert!(wash.x1 - ink.x1 >= min_margin, "{ctx}: right margin {} is under {min_margin} (wash {wash:?}, ink {ink:?})", wash.x1 - ink.x1);
    assert!(ink.y0 - wash.y0 >= min_margin, "{ctx}: top margin {} is under {min_margin} (wash {wash:?}, ink {ink:?})", ink.y0 - wash.y0);
    assert!(wash.y1 - ink.y1 >= min_margin, "{ctx}: bottom margin {} is under {min_margin} (wash {wash:?}, ink {ink:?})", wash.y1 - ink.y1);
}

fn min_margin() -> f32 {
    (crate::layout::ICON_BTN - crate::layout::ICON) / 2.0 - 1.0
}

#[test]
fn clear_all_wash_leaves_the_glyph_a_generous_margin_on_notifications() {
    let mut sim = sim();
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Notif)));
    sim.settle();
    let frame_left = card_left(&sim.shot());
    let from_right = crate::layout::TOGGLE_W + 2.0 * crate::layout::GAP_XS;
    let box_ = header_button_box(frame_left, from_right);
    let (wash, ink) = measure_button(&mut sim, box_, 3.0);
    assert_generous_margin(wash, ink, min_margin(), "notifications clear-all");
}

#[test]
fn clear_all_wash_leaves_the_glyph_a_generous_margin_on_clipboard() {
    let mut sim = sim();
    sim.dispatch(Msg::Clip(uxivil_core::clipboard::Clipboard { available: true, entries: vec!["hello there".into(), "second entry".into()], ..Default::default() }));
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Clipboard)));
    sim.settle();
    let frame_left = card_left(&sim.shot());
    let box_ = header_button_box(frame_left, 0.0);
    let (wash, ink) = measure_button(&mut sim, box_, 8.0);
    assert_generous_margin(wash, ink, min_margin(), "clipboard clear-all");
}

fn luminance(p: [u8; 4]) -> i32 {
    (p[0] as i32 + p[1] as i32 + p[2] as i32) / 3
}

fn bbox_where(shot: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>, pick: impl Fn([u8; 4]) -> bool) -> Option<Bbox> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for y in yr.clone() {
        for x in xr.clone() {
            if pick(pixel(shot, x, y)) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (x0 != u32::MAX).then_some(Bbox { x0: x0 as f32, y0: y0 as f32, x1: x1 as f32, y1: y1 as f32 })
}

#[test]
fn a_row_chevron_inks_on_the_centre_of_its_circle() {
    let mut sim = sim();
    let out = std::env::temp_dir();
    script::run(&mut sim, "open panel\ntick 1200\n", &out).expect("panel settled");
    let shot = sim.shot();
    let l = crate::layout::CARD_TOP + crate::layout::PAD;
    let left = card_left(&shot);
    let right = (left + crate::layout::PANEL_W - crate::layout::PAD) as u32;
    let xr = right.saturating_sub(crate::layout::CHEVRON_W as u32 + 6)..=right + 2;
    for (name, cy) in [("mic", l + crate::layout::ROW_H / 2.0), ("volume", l + crate::layout::ROW_H + crate::layout::BLOCK_GAP + crate::layout::ROW_H / 2.0)] {
        let yr = (cy - 16.0) as u32..=(cy + 16.0) as u32;
        let bg = luminance(pixel(&shot, *xr.start(), (cy - 16.0) as u32));
        let wash = bbox_where(&shot, xr.clone(), yr.clone(), |p| luminance(p) > bg + 3 && luminance(p) < bg + 40).expect("the chevron circle is painted");
        let ink = bbox_where(&shot, xr.clone(), yr.clone(), |p| luminance(p) > bg + 60).expect("the chevron glyph inks");
        let (wx, wy) = ((wash.x0 + wash.x1) / 2.0, (wash.y0 + wash.y1) / 2.0);
        let (ix, iy) = ((ink.x0 + ink.x1) / 2.0, (ink.y0 + ink.y1) / 2.0);
        assert!((iy - wy).abs() <= 0.5, "{name}: the chevron sits {} px off the circle's vertical centre (ink {ink:?}, circle {wash:?})", iy - wy);
        assert!((ix - wx).abs() <= 0.5, "{name}: the chevron sits {} px off the circle's horizontal centre", ix - wx);
    }
}
