mod appicon;
mod controls;
pub mod measure;
mod picture;
mod rows;
mod scroll;
mod stencil;

pub use appicon::*;
pub use controls::*;
pub use measure::*;
pub use picture::Pictures;
pub use rows::*;
pub use scroll::*;
pub use stencil::*;

use iced::widget::text::{Shaping, Wrapping};
use iced::widget::{container, text};
use iced::{Background, Color, Element};
use uxivil_model::model::Msg;

pub fn surface_alpha(a: f32) -> f32 {
    (a * 1.35).min(1.0)
}

pub fn content_alpha(a: f32) -> f32 {
    a
}

pub fn mix(from: Color, to: Color, k: f32) -> Color {
    let k = k.clamp(0.0, 1.0);
    Color::from_rgba(from.r + (to.r - from.r) * k, from.g + (to.g - from.g) * k, from.b + (to.b - from.b) * k, from.a + (to.a - from.a) * k)
}

pub fn flat(bg: Color) -> container::Style {
    container::Style { background: Some(Background::Color(bg)), ..Default::default() }
}

pub fn icon<'a>(glyph: &'a str, size: f32, color: Color) -> Element<'a, Msg> {
    crate::widgets::Icon::new(glyph, size, color).into()
}

pub fn line<'a>(s: impl Into<String>, size: f32, color: Color) -> iced::widget::Text<'a> {
    text(s.into()).size(size).color(color).line_height(1.2).wrapping(Wrapping::None).shaping(Shaping::Advanced)
}

pub fn one_line_h(size: f32) -> f32 {
    (size * 1.2).round()
}

pub fn fitted<'a>(s: &str, max_px: f32, size: f32, color: Color) -> iced::Element<'a, Msg> {
    fitted_in(s, max_px, max_px, size, color)
}

pub fn fitted_in<'a>(s: &str, fit_px: f32, box_px: f32, size: f32, color: Color) -> iced::Element<'a, Msg> {
    let h = one_line_h(size);
    let text = iced::widget::container(line(measure::fit_px(s, fit_px, size), size, color).line_height(1.0)).height(iced::Length::Fixed(h)).align_y(iced::Alignment::Center);
    super::Presence::window(text, iced::Size::new(fit_px, h), iced::Size::new(box_px.max(0.0), h)).into()
}

pub fn screen<'a>(title: &'a str, page: uxivil_model::nav::Page, right: Vec<Element<'a, Msg>>, a: f32, body: Element<'a, Msg>) -> Element<'a, Msg> {
    iced::widget::column![header(title, page, right, a), body].spacing(crate::layout::HEADER_GAP).into()
}

pub fn listing<'a>(title: &'a str, right: Vec<Element<'a, Msg>>, a: f32, body: Element<'a, Msg>, page: uxivil_model::nav::Page, offset: f32) -> Element<'a, Msg> {
    screen(title, page, right, a, scroll(body, page, offset))
}

pub fn emoji_glyph<'a>(glyph: &'a str, size: f32, color: Color) -> iced::widget::Text<'a> {
    text(glyph).size(size).color(color).font(iced::Font::with_name("Noto Color Emoji")).line_height(1.0).wrapping(Wrapping::None).shaping(Shaping::Advanced)
}

#[cfg(test)]
mod fitted_tests {
    use super::*;

    #[test]
    fn a_fitted_line_is_one_line_high_whatever_it_is_given() {
        for size in [crate::layout::TEXT_XS, crate::layout::TEXT_S, crate::layout::TEXT] {
            assert_eq!(one_line_h(size), (size * 1.2).round(), "one line is the text size on its line height");
            for s in ["", "a", "a very long latin title that will never fit inside its box", "ダイダイダイダイダイダイダイダイ", "雨良 Amala"] {
                let cut = measure::fit_px(s, 80.0, size);
                assert!(measure::text_px(&cut, size) <= 80.0 + 0.51, "{s:?} at {size} still measures {} in a box of 80", measure::text_px(&cut, size));
                assert!(!cut.contains('\n'), "a fitted line never carries a break");
            }
        }
    }

    #[test]
    fn a_fitted_line_is_drawn_on_one_line_even_when_its_box_is_a_hair_too_narrow() {
        let size = crate::layout::TEXT;
        let (w, h) = (200u32, 60u32);
        for s in ["uxivil-sim-1…", "a-hyphenated-name", "spaced out words here"] {
            let natural = measure::text_px(s, size);
            for shave in [0.0f32, 0.5, 2.0, 8.0] {
                let box_px = natural - shave;
                let face: iced::Element<'static, Msg> = iced::widget::container(fitted_in(s, natural, box_px, size, iced::Color::WHITE))
                    .width(iced::Length::Fill)
                    .height(iced::Length::Fill)
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center)
                    .into();
                let mut canvas = crate::sim::render::Canvas::new(w, h, 1.0);
                let mut ui = iced_runtime::UserInterface::build(face, iced::Size::new(w as f32, h as f32), iced_runtime::user_interface::Cache::default(), canvas.renderer());
                let shot = canvas.present(&mut ui, iced::mouse::Cursor::Unavailable);
                let plain = crate::sim::render::backdrop(w, h);
                let (top, bottom) = crate::sim::diff::ink_span(&shot, 0..=w - 1, 0..=h - 1, |x, y| crate::sim::diff::luminance(&plain, x, y)).expect("text paints");
                assert!(bottom - top <= size, "{s:?} in a box {shave}px short of its measure wrapped onto {:.0}px of rows: a fitted line is clipped, never broken", bottom - top);
            }
        }
    }

    #[test]
    fn fitting_measures_full_width_glyphs_as_wide_as_they_are_drawn() {
        let size = crate::layout::TEXT;
        let wide = measure::text_px("ダイダイダイ", size);
        let latin = measure::text_px("DaiDaiDai", size);
        assert!(wide > latin, "six full width glyphs are wider than nine latin ones: {wide} vs {latin}");
        assert!(wide >= 6.0 * size * 0.9, "each full width glyph takes about its own em: {wide}");
    }
}
