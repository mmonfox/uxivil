use super::island_tests::ink_box_in;
use super::*;
use uxivil_core::notify::Notif;

const ANIM_SCALE: f32 = 6.0;
const MIN_ROW_INK: f32 = 24.0;
const NEAR_EDGE_TOLERANCE: f32 = 1.5;
const MONOTONIC_TOLERANCE: f32 = 1.5;
const POPUP_MIN_SPAN: f32 = 2.0 * crate::layout::POPUP_RADIUS;
const CARD_MIN_SPAN: f32 = 2.0 * crate::layout::CARD_RADIUS;

fn span(bbox: &BBox) -> f32 {
    bbox.3 as f32 - bbox.1 as f32
}

type BBox = (u32, u32, u32, u32);

fn fresh_notif(id: u32) -> uxivil_core::notify::Notifications {
    uxivil_core::notify::Notifications {
        available: true,
        paused: false,
        waiting: 0,
        items: vec![Notif {
            id,
            app: "Chat".into(),
            summary: "New message".into(),
            body: String::new(),
            age_secs: 0,
            urgent: false,
            icon: None,
            entry: None,
            timeout_ms: None,
            transient: false,
            default_action: false,
            actions: Vec::new(),
            reply: None,
            fresh: true,
            serial: id,
        }],
    }
}

fn scan_range(bottom: bool) -> (u32, u32) {
    let bar = crate::layout::BAR as u32;
    let clearance = bar / 4;
    if bottom { (0, SURFACE_H - bar - clearance - 1) } else { (bar + clearance, SURFACE_H - 1) }
}

fn walk_transition(sim: &mut Sim, scan: (u32, u32), mut k_of: impl FnMut(&Model) -> f32) -> Vec<(f32, BBox, tiny_skia::Pixmap)> {
    let plain = render::backdrop(SURFACE_W, SURFACE_H);
    let mut frames = Vec::new();
    for _ in 0..2000 {
        let k = k_of(&sim.model);
        if k > 1e-4 && k < 1.0 - 1e-4 {
            let shot = sim.shot();
            if let Some(bbox) = ink_box_in(&shot, &plain, 0..=SURFACE_W - 1, scan.0..=scan.1) {
                frames.push((k, bbox, shot));
            }
        } else if !frames.is_empty() {
            break;
        }
        if !sim.model.animating() {
            break;
        }
        sim.tick(FRAME_MS);
    }
    frames
}

fn assert_grows_away_from_the_bar(frames: &[(f32, BBox, tiny_skia::Pixmap)], bottom: bool, growing: bool, check_sliding: bool, min_span: f32, label: &str) {
    let frames: Vec<_> = frames.iter().filter(|(_, bbox, _)| span(bbox) >= min_span).cloned().collect();
    let frames = &frames[..];
    assert!(frames.len() >= 3, "{label}: only {} frame(s) were captured mid-transition past the corner radius, too few to prove a direction", frames.len());
    let near = |b: &BBox| if bottom { b.3 as f32 } else { b.1 as f32 };
    let far = |b: &BBox| if bottom { b.1 as f32 } else { b.3 as f32 };
    let away_from_bar = |b: &BBox| if bottom { -far(b) } else { far(b) };

    let first_near = near(&frames[0].1);
    for (k, bbox, _) in frames {
        assert!((near(bbox) - first_near).abs() <= NEAR_EDGE_TOLERANCE, "{label}: the edge nearest the bar moved from {first_near} to {} at k={k}, it must stay put", near(bbox));
    }

    for pair in frames.windows(2) {
        let (before, after) = (away_from_bar(&pair[0].1), away_from_bar(&pair[1].1));
        let ok = if growing { after + MONOTONIC_TOLERANCE >= before } else { after <= before + MONOTONIC_TOLERANCE };
        assert!(ok, "{label}: the far edge went {} -> {}, not monotonically {}", far(&pair[0].1), far(&pair[1].1), if growing { "away from the bar" } else { "back toward the bar" });
    }

    if !check_sliding {
        return;
    }
    let margin = (min_span / 2.0).round() as u32;
    let (_, settled_bbox, settled_shot) = frames.last().expect("a settled frame");
    let settled = ink_from_the_bar(settled_shot, settled_bbox, bottom, margin, span(settled_bbox) as u32);
    let mut checked = 0;
    for (k, bbox, shot) in frames {
        let reach = (span(bbox) as u32).saturating_sub(margin);
        let mid = ink_from_the_bar(shot, bbox, bottom, margin, reach);
        if mid.iter().cloned().fold(0.0, f32::max) < MIN_ROW_INK || reach >= settled.len() as u32 {
            continue;
        }
        let shift = (0..=settled.len() - mid.len()).max_by(|a, b| likeness(&mid, &settled[*a..]).total_cmp(&likeness(&mid, &settled[*b..]))).unwrap_or(0);
        assert!(shift <= 1, "{label}: at k={k} the content sits {shift}px away from where it rests, measured from the bar's edge, so it is revealed from the far end instead of unrolling out of the bar");
        checked += 1;
    }
    assert!(checked >= 2, "{label}: only {checked} frame(s) showed enough of the content to tell where it sits");
}

fn ink_from_the_bar(shot: &tiny_skia::Pixmap, bbox: &BBox, bottom: bool, margin: u32, rows: u32) -> Vec<f32> {
    let (x0, x1) = (bbox.0 + margin, bbox.2.saturating_sub(margin));
    (0..rows)
        .map(|i| {
            let y = if bottom { bbox.3 - i } else { bbox.1 + i };
            let base = super::diff::luminance(shot, x0, y) as f32;
            (x0..x1).map(|x| (super::diff::luminance(shot, x, y) as f32 - base).abs()).fold(0.0, f32::max)
        })
        .collect()
}

fn likeness(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let dot: f32 = (0..n).map(|i| a[i] * b[i]).sum();
    let norm = |v: &[f32]| v[..n].iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::EPSILON);
    dot / (norm(a) * norm(b))
}

#[test]
fn a_popup_grows_away_from_whichever_edge_the_bar_docks_to() {
    for &bottom in &[false, true] {
        let position = if bottom { "bottom" } else { "top" };
        let scan = scan_range(bottom);

        let mut entering = Sim::new(&Options { position: position.into(), anim_scale: ANIM_SCALE, pinned: false, ..Options::default() });
        entering.tick(4000);
        entering.dispatch(Msg::Notif(fresh_notif(9101)));
        let frames = walk_transition(&mut entering, scan, |m| m.popups.live.iter().find(|p| p.id == 9101).map(|p| p.anim.k()).unwrap_or(1.0));
        assert_grows_away_from_the_bar(&frames, bottom, true, true, POPUP_MIN_SPAN, &format!("a popup entering at the {position}"));

        let mut leaving = Sim::new(&Options { position: position.into(), anim_scale: ANIM_SCALE, pinned: false, ..Options::default() });
        leaving.tick(4000);
        leaving.dispatch(Msg::Notif(fresh_notif(9102)));
        leaving.settle();
        leaving.dispatch(Msg::PopupDismiss(9102));
        let frames = walk_transition(&mut leaving, scan, |m| m.popups.live.iter().find(|p| p.id == 9102).map(|p| p.anim.k()).unwrap_or(0.0));
        assert_grows_away_from_the_bar(&frames, bottom, false, true, POPUP_MIN_SPAN, &format!("a popup leaving at the {position}"));
    }
}

#[test]
fn the_panel_card_grows_away_from_whichever_edge_the_bar_docks_to() {
    for &bottom in &[false, true] {
        let position = if bottom { "bottom" } else { "top" };
        let scan = scan_range(bottom);

        let mut opening = Sim::new(&Options { position: position.into(), anim_scale: ANIM_SCALE, ..Options::default() });
        opening.tick(4000);
        opening.dispatch(Msg::TogglePanel);
        opening.tick(3000);
        opening.dispatch(Msg::TogglePanel);
        opening.tick(3000);
        opening.dispatch(Msg::TogglePanel);
        let frames = walk_transition(&mut opening, scan, |m| m.nav.panel.k());
        assert_grows_away_from_the_bar(&frames, bottom, true, true, CARD_MIN_SPAN, &format!("the panel card opening at the {position}"));

        let mut closing = Sim::new(&Options { position: position.into(), anim_scale: ANIM_SCALE, ..Options::default() });
        closing.tick(4000);
        closing.dispatch(Msg::TogglePanel);
        closing.tick(3000);
        closing.dispatch(Msg::TogglePanel);
        let frames = walk_transition(&mut closing, scan, |m| m.nav.panel.k());
        assert_grows_away_from_the_bar(&frames, bottom, false, true, CARD_MIN_SPAN, &format!("the panel card closing at the {position}"));
    }
}
