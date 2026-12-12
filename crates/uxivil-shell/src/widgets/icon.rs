use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self, Renderer as TextRenderer};
use iced::advanced::widget::{Tree, Widget};
use iced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::{alignment, Color, Element, Length, Pixels, Point, Rectangle, Size};

use crate::icons;

pub struct Icon {
    glyph: String,
    size: f32,
    color: Color,
    max_px: Option<f32>,
    cell: Option<icons::Cell>,
}

impl Icon {
    pub fn new(glyph: &str, size: f32, color: Color) -> Self {
        Self { glyph: glyph.to_string(), size, color, max_px: None, cell: None }
    }

    pub fn bare(glyph: &str, cell: icons::Cell, color: Color) -> Self {
        Self { glyph: glyph.to_string(), size: cell.px, color, max_px: None, cell: Some(cell) }
    }

    pub fn capped(mut self, max_px: f32) -> Self {
        self.max_px = Some(max_px);
        self
    }
}

pub fn em_box(center: Point, px: f32) -> Rectangle {
    Rectangle {
        x: center.x - px / 2.0,
        y: center.y - px / 2.0,
        width: px,
        height: px,
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Icon
where
    Renderer: TextRenderer<Font = iced::Font>,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn layout(&self, _tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }

    fn draw(&self, _tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: iced::mouse::Cursor, viewport: &Rectangle) {
        let bounds = layout.bounds();
        let cell = self.cell.unwrap_or_else(|| match self.max_px {
            Some(max_px) => icons::cell_bounded(&self.glyph, self.size, max_px),
            None => icons::cell(&self.glyph, self.size),
        });
        let text = text::Text {
            content: self.glyph.clone(),
            bounds: Size::new(cell.px, cell.px),
            size: Pixels(cell.px),
            line_height: LineHeight::Relative(1.0),
            font: icons::FONT,
            horizontal_alignment: alignment::Horizontal::Center,
            vertical_alignment: alignment::Vertical::Center,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::None,
        };
        let center = Point::new(bounds.center_x(), cell.draw_y(bounds.center_y()));
        let Some(clip) = super::sizing::clipped(em_box(center, cell.px), viewport) else { return };
        renderer.fill_text(text, center, self.color, clip);
    }
}

impl<'a, Message: 'a, Theme: 'a, Renderer> From<Icon> for Element<'a, Message, Theme, Renderer>
where
    Renderer: TextRenderer<Font = iced::Font> + 'a,
{
    fn from(icon: Icon) -> Self {
        Element::new(icon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measured_glyph_is_scaled_to_a_constant_ink_height() {
        let Some(_) = uxivil_core::glyphs::ink(icons::FAMILY, icons::MUSIC.chars().next().unwrap()) else { return };
        let cell = icons::cell(icons::MUSIC, 17.0);
        assert!((cell.drawn - cell.ink).abs() < 0.5, "the drawn ink {} does not converge on the {} pixel target", cell.drawn, cell.ink);
        assert_eq!(cell.ink, (17.0 * icons::INK).round());
    }

    #[test]
    fn an_unknown_glyph_falls_back_to_the_plain_scale() {
        assert_eq!(icons::cell("\u{10fffd}", 10.0).px, 10.0 * icons::SCALE);
    }

    #[test]
    fn the_clip_holds_the_whole_glyph_around_the_drawn_centre() {
        let box_ = Rectangle { x: 10.0, y: 20.0, width: 18.0, height: 18.0 };
        let cell = icons::cell(icons::MUSIC, 18.0);
        let center = Point::new(box_.center_x(), cell.draw_y(box_.center_y()));
        let r = em_box(center, cell.px);
        assert_eq!(r.width, cell.px);
        assert_eq!(r.height, cell.px);
        assert_eq!(r.center_x(), box_.center_x());
        assert!((r.center_y() - center.y).abs() < 1e-3);
        assert!(r.x < box_.x && r.y < box_.y);
    }

    #[test]
    fn the_layout_box_is_the_asked_for_square_whatever_the_glyph_inks() {
        for glyph in [icons::MUSIC, icons::BELL, icons::volume(0, false), icons::volume(50, true), icons::volume(100, false), "\u{10fffd}"] {
            let widget: &dyn Widget<(), (), iced::Renderer> = &Icon::new(glyph, 17.0, Color::BLACK);
            assert_eq!(widget.size(), Size::new(Length::Fixed(17.0), Length::Fixed(17.0)), "{glyph} asks for a cell that is not the square it was given");
        }
    }
}
