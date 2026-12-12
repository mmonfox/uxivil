use super::*;
use uxivil_core::notify::Notif;

const ANIM_SCALE: f32 = 6.0;
const MAX_FRAME_K_STEP: f32 = 0.15;

fn sim_unpinned() -> Sim {
    Sim::new(&Options { pinned: false, anim_scale: ANIM_SCALE, ..Options::default() })
}

pub(super) fn fresh_notif(id: u32) -> uxivil_core::notify::Notifications {
    let mut list = stubs::notifications();
    list.items.push(Notif {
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
    });
    list
}

fn popup_k(sim: &Sim, id: u32) -> Option<f32> {
    sim.model.popups.live.iter().find(|p| p.id == id).map(|p| p.anim.k())
}

fn reveal_k(sim: &Sim) -> f32 {
    sim.model.island.reveal.k()
}

#[test]
fn a_fresh_popup_reveals_the_island_in_lockstep_without_a_jump() {
    let mut sim = sim_unpinned();
    sim.tick(4000);
    assert!(!sim.model.animating(), "settled before the notification arrives");
    assert!(!sim.model.island.visible(), "the island starts closed");

    sim.dispatch(Msg::Notif(fresh_notif(501)));
    assert!(sim.model.island.reveal.target(), "a fresh popup must reveal the island, not float on its own");
    assert_eq!(popup_k(&sim, 501), Some(0.0), "the popup itself starts from nothing");

    let mut last_reveal = reveal_k(&sim);
    let mut last_popup = popup_k(&sim, 501).unwrap();
    let mut frames = 0;
    while sim.model.animating() {
        sim.tick(FRAME_MS);
        frames += 1;
        assert!(frames < 500, "never settled");
        let reveal = reveal_k(&sim);
        let popup = popup_k(&sim, 501).unwrap_or(1.0);
        assert!(reveal + 1e-4 >= last_reveal, "island reveal went backwards while entering: {last_reveal} -> {reveal}");
        assert!(popup + 1e-4 >= last_popup, "popup k went backwards while entering: {last_popup} -> {popup}");
        assert!(reveal - last_reveal <= MAX_FRAME_K_STEP, "island reveal jumped {} in one frame at frame {frames}", reveal - last_reveal);
        assert!(popup - last_popup <= MAX_FRAME_K_STEP, "popup k jumped {} in one frame at frame {frames}", popup - last_popup);
        last_reveal = reveal;
        last_popup = popup;
    }

    assert_eq!(reveal_k(&sim), 1.0, "rest is exact: a settled reveal is exactly 1.0, not epsilon short");
    assert_eq!(popup_k(&sim, 501), Some(1.0), "rest is exact: a settled popup is exactly 1.0, not epsilon short");
    assert!(sim.model.island.visible());

    let settled_step_by_step = sim.shot();
    let mut fresh_sim = sim_unpinned();
    fresh_sim.tick(4000);
    fresh_sim.dispatch(Msg::Notif(fresh_notif(501)));
    fresh_sim.settle();
    let settled_in_one_jump = fresh_sim.shot();
    let d = diff::compare(&settled_step_by_step, &settled_in_one_jump).expect("compare");
    assert_eq!(d.fraction(), 0.0, "arriving frame by frame must land on the exact pixels a one-shot settle produces");
}

#[test]
fn a_dismissed_popup_retracts_the_island_the_same_way_it_arrived() {
    let mut sim = sim_unpinned();
    sim.tick(4000);
    sim.dispatch(Msg::Notif(fresh_notif(502)));
    sim.settle();
    assert!(sim.model.island.visible());
    assert_eq!(popup_k(&sim, 502), Some(1.0));

    sim.dispatch(Msg::PopupDismiss(502));
    assert!(sim.model.island.visible(), "the island stays up while the popup is still fading out");
    assert!(sim.model.island.reveal.target(), "the island does not start retreating until the popup has fully left");

    let mut last_popup = popup_k(&sim, 502).unwrap_or(0.0);
    let mut frames = 0;
    while sim.model.popups.live.iter().any(|p| p.id == 502) {
        sim.tick(FRAME_MS);
        frames += 1;
        assert!(frames < 500, "the popup never finished leaving");
        let popup = popup_k(&sim, 502).unwrap_or(0.0);
        assert!(popup - 1e-4 <= last_popup, "popup k went forwards while leaving: {last_popup} -> {popup}");
        assert!(last_popup - popup <= MAX_FRAME_K_STEP, "popup k jumped {} in one frame at frame {frames}", last_popup - popup);
        last_popup = popup;
    }
    assert_eq!(popup_k(&sim, 502), None, "the popup is gone once its own leave settles");
    assert!(sim.model.island.visible(), "the island waits for its own HideNow timer, not for the popup's own settle");

    let mut waited = 0;
    while sim.model.island.reveal.target() {
        sim.tick(FRAME_MS);
        waited += 1;
        assert!(waited < 500, "HideNow never landed");
    }

    let mut last_reveal = reveal_k(&sim);
    let mut frames = 0;
    while sim.model.animating() {
        sim.tick(FRAME_MS);
        frames += 1;
        assert!(frames < 500, "the island's own retreat never settled");
        let reveal = reveal_k(&sim);
        assert!(reveal - 1e-4 <= last_reveal, "island reveal went forwards while retreating: {last_reveal} -> {reveal}");
        assert!(last_reveal - reveal <= MAX_FRAME_K_STEP, "island reveal jumped {} in one frame at frame {frames}", last_reveal - reveal);
        last_reveal = reveal;
    }

    assert_eq!(reveal_k(&sim), 0.0, "rest is exact: a settled hide is exactly 0.0, not epsilon short");
    assert!(!sim.model.island.visible(), "nothing else needs the island once its retreat has settled");
}

#[test]
fn a_hovered_island_keeps_showing_after_its_popup_clears() {
    let mut sim = sim_unpinned();
    sim.tick(4000);
    let strip = sim.model.strip_h();
    sim.move_to(SURFACE_W as f32 / 2.0, strip - 1.0);
    sim.tick(1200);
    assert!(sim.model.island.shown(), "hovering the strip reveals the bar on its own");

    sim.dispatch(Msg::Notif(fresh_notif(503)));
    sim.settle();
    sim.dispatch(Msg::PopupDismiss(503));
    sim.settle_through_timers();

    assert!(sim.model.island.shown(), "the pointer is still on the bar, so a cleared popup queue must not pull it away, even once its HideNow timer lands");
}

fn painted(shot: &tiny_skia::Pixmap, plain: &tiny_skia::Pixmap, band: std::ops::Range<u32>) -> Option<(u32, u32, f32)> {
    let mut lit = 0u32;
    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0u32, u32::MAX, 0u32);
    for y in band.step_by(2) {
        for x in (0..shot.width()).step_by(2) {
            if diff::diff(diff::pixel(shot, x, y), diff::pixel(plain, x, y)) > 10 {
                lit += 1;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if x0 == u32::MAX {
        return None;
    }
    let area = (((x1 - x0) / 2 + 1) * ((y1 - y0) / 2 + 1)) as f32;
    Some((x1 - x0 + 1, y1 - y0 + 1, lit as f32 / area))
}

#[test]
fn a_popup_never_shows_its_words_without_the_card_they_sit_on() {
    let mut sim = sim_unpinned();
    let plain = render::backdrop(SURFACE_W, SURFACE_H);
    let band = (crate::layout::BAR as u32)..(crate::layout::BAR as u32 + 120);
    sim.dispatch(Msg::Notif(fresh_notif(9)));
    let mut seen = 0;
    for phase in 0..2 {
        for _ in 0..40 {
            sim.tick(FRAME_MS);
            if let Some((w, h, fill)) = painted(&sim.shot(), &plain, band.clone()) {
                if w > 40 && h > 10 {
                    assert!(fill > 0.5, "phase {phase}, frame {seen}: only {:.0}% of the popup's {w}x{h} box is painted, so its words are on the backdrop with no card under them", fill * 100.0);
                    seen += 1;
                }
            }
            if !sim.model.animating() {
                break;
            }
        }
        if phase == 0 {
            sim.dispatch(Msg::PopupDismiss(9));
        }
    }
    assert!(seen > 10, "the popup was watched on only {seen} frames");
}

#[test]
fn a_popup_swiped_halfway_out_is_half_gone_rather_than_a_solid_card_sliding_under_the_edge() {
    let mut sim = sim_unpinned();
    sim.dispatch(Msg::Notif(fresh_notif(77)));
    sim.tick(1200);
    let plate_at = |sim: &mut Sim, dx: f32| {
        let shot = sim.shot();
        let plain = render::backdrop(shot.width(), shot.height());
        let (x, y) = ((crate::layout::SOLO_X + dx + 20.0) as u32, 90);
        diff::diff(diff::pixel(&shot, x, y), diff::pixel(&plain, x, y))
    };
    let resting = plate_at(&mut sim, 0.0);
    assert!(resting > 40, "the popup is on screen to begin with: {resting}");

    sim.dispatch(Msg::PopupDragStart(77, 200.0));
    sim.dispatch(Msg::PopupDragMove(200.0 + uxivil_model::model::NOTIF_DRAG_PX));
    sim.tick(16);
    let (_, _, dx) = *sim.model.popups().iter().find(|(n, _, _)| n.id == 77).expect("the popup being dragged");
    assert_eq!(crate::layout::swipe_alpha(dx), 0.5, "dragged exactly as far as letting go would dismiss it");
    let halfway = plate_at(&mut sim, dx);
    assert!(halfway < resting / 2 + 4, "the card itself is half gone, not just moved: {halfway} against {resting} at rest");
}

fn popup_gap(position: &str, layout: &[(&str, &str)], editing: bool) -> Option<f32> {
    let read = |name: &str| layout.iter().find(|(k, _)| *k == name).map(|(_, v)| v.split(',').map(String::from).collect()).unwrap_or_default();
    let mut sim = Sim::new(&Options { position: position.into(), tiles: read("tiles"), blocks: read("blocks"), ..Options::default() });
    let script = if editing { "open panel\ntick 1500\nedit on\ntick 1500\n" } else { "open panel\ntick 1500\n" };
    script::run(&mut sim, script, &std::env::temp_dir()).expect("the panel opens");
    sim.dispatch(Msg::Notif(fresh_notif(900)));
    sim.tick(1200);
    assert_eq!(sim.model.popups.live.len(), 1, "{position}: the popup is up");
    let card = crate::views::root::geometry(&sim.model).card;
    let shot = sim.shot();
    let plain = render::backdrop(shot.width(), shot.height());
    let x = (card.x + card.w / 2.0) as u32;
    let inked = |y: u32| diff::diff(diff::pixel(&shot, x, y), diff::pixel(&plain, x, y)) > 25;
    let (top, bottom) = (card.y.round() as u32, (card.y + card.h).round() as u32);
    if position == "bottom" {
        (0..top).rev().find(|&y| inked(y)).map(|y| (top - 1 - y) as f32)
    } else {
        (bottom..shot.height()).find(|&y| inked(y)).map(|y| (y - bottom) as f32)
    }
}

#[test]
fn a_popup_hangs_from_the_dashboard_at_the_same_gap_whether_or_not_the_editor_puts_a_taller_card_beside_it() {
    let layouts: [&[(&str, &str)]; 2] = [
        &[],
        &[("tiles", "wifi,keyboard,clipboard,screenshot,files,emoji,power,wallpaper"), ("blocks", "mic,brightness,volume,media,tiles")],
    ];
    let mut wrong = Vec::new();
    for position in ["top", "bottom"] {
        for (i, layout) in layouts.iter().enumerate() {
            let alone = popup_gap(position, layout, false).expect("the card and its popup are both on the scanline");
            let paired = popup_gap(position, layout, true).expect("the card and its popup are both on the scanline with the editor open");
            if (alone - paired).abs() > 1.0 {
                wrong.push(format!("{position}, layout {i}: {alone}px between card and popup alone, {paired}px beside the palette"));
            }
        }
    }
    assert!(wrong.is_empty(), "the popup belongs to the dashboard card, not to the taller card of the pair: {wrong:#?}");
}
