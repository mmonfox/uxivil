use super::*;
use uxivil_model::ipc::Command;
use uxivil_model::model::Msg;
use uxivil_model::nav::Page;

fn settings_shot(theme: &str, accent: &str) -> tiny_skia::Pixmap {
    let mut sim = Sim::new(&Options { theme: theme.into(), accent: accent.into(), ..Options::default() });
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Settings)));
    sim.tick(900);
    assert!(!sim.model.animating(), "the picked look is already settled before the shot");
    sim.shot()
}

fn row_center_y(index: u32) -> f32 {
    crate::layout::CARD_TOP + crate::layout::PAD + crate::layout::HEADER_H + crate::layout::HEADER_GAP + index as f32 * crate::layout::SETTINGS_ROW_H + crate::layout::SETTINGS_ROW_H / 2.0
}

fn card_bg(shot: &tiny_skia::Pixmap, row_y: f32) -> (f32, [u8; 4]) {
    let y = row_y as u32;
    let (left, _right) = diff::card_edges(shot, y);
    (left, diff::pixel(shot, (left + crate::layout::PAD / 2.0) as u32, y))
}

fn label_ink(shot: &tiny_skia::Pixmap, row_y: f32) -> usize {
    let (left, bg) = card_bg(shot, row_y);
    let x0 = (left + crate::layout::SETTINGS_LABEL_X) as u32;
    let x1 = x0 + 50;
    let top = (row_y - crate::layout::SETTINGS_ROW_H / 2.0) as u32;
    let bottom = (row_y + crate::layout::SETTINGS_ROW_H / 2.0) as u32;
    (top..=bottom).flat_map(|y| (x0..=x1).map(move |x| (x, y))).filter(|&(x, y)| diff::diff(diff::pixel(shot, x, y), bg) > 20).count()
}

#[test]
fn a_light_theme_paints_a_genuinely_different_card_than_dark_with_readable_text_on_both() {
    let dark = settings_shot("dark", "violet");
    let light = settings_shot("light", "violet");

    let theme_row = row_center_y(3);
    let (_, dark_bg) = card_bg(&dark, theme_row);
    let (_, light_bg) = card_bg(&light, theme_row);
    let lum = |p: [u8; 4]| (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
    let dark_bg_lum = lum(dark_bg);
    let light_bg_lum = lum(light_bg);
    assert!(dark_bg_lum < 70, "the dark card background should stay dark: {dark_bg_lum}");
    assert!(light_bg_lum > 200, "the light card background should actually read as light: {light_bg_lum}");
    assert!(light_bg_lum > dark_bg_lum + 100, "light and dark must be clearly, measurably different cards");

    let d = diff::compare(&dark, &light).expect("same size shots");
    assert!(d.fraction() > 0.01, "choosing light repaints a real part of the shell, not a corner of it: {}", d.describe());

    for (label, shot) in [("dark", &dark), ("light", &light)] {
        let ink = label_ink(shot, theme_row);
        assert!(ink > 15, "the Theme row's own label should paint with contrast against its {label} card, found {ink} px");
    }
}

#[test]
fn every_accent_is_readable_in_both_dark_and_light() {
    for accent in uxivil_core::config::ACCENTS {
        for theme in uxivil_core::config::THEMES {
            let shot = settings_shot(theme, accent);
            let ink = label_ink(&shot, row_center_y(4));
            assert!(ink > 15, "the Accent row's label should be legible with {accent} picked on a {theme} card, found {ink} px");
        }
    }
}

#[test]
fn a_mid_blend_frame_sits_strictly_between_the_two_settled_cards() {
    let mut sim = Sim::new(&Options::default());
    sim.dispatch(Msg::Ipc(Command::OpenPage(Page::Settings)));
    sim.tick(900);
    let row_y = row_center_y(3);
    let lum = |p: [u8; 4]| (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
    let before = lum(card_bg(&sim.shot(), row_y).1);
    sim.dispatch(Msg::SetTheme(1));
    sim.tick(150);
    assert!(sim.model.animating(), "half a blend duration in, the card is still travelling");
    let mid_shot = sim.shot();
    let mid = lum(card_bg(&mid_shot, row_y).1);
    let mid_ink = label_ink(&mid_shot, row_y);
    sim.tick(2000);
    assert!(!sim.model.animating());
    let after = lum(card_bg(&sim.shot(), row_y).1);
    assert!(after > before + 100, "the settled light card is far brighter than the settled dark one: {before} -> {after}");
    assert!(mid > before && mid < after, "mid-flight the card is lighter than dark and darker than light, not snapped to either: {before} {mid} {after}");
    assert!(mid_ink > 15, "the Theme row's label must stay legible mid-flight, not wash out where the crossing background and text momentarily meet: {mid_ink}px");
}
