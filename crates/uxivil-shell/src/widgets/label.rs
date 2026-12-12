use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self, Renderer as TextRenderer};
use iced::advanced::widget::{Tree, Widget};
use iced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::{alignment, Color, Element, Length, Pixels, Point, Rectangle, Size};

use crate::widgets::kit::measure::text_px;

pub fn lift(s: &str, size: f32) -> f32 {
    let (w, h) = ((text_px(s, size).ceil() as u32 + 16).max(32), size.ceil() as u32 * 3 + 16);
    let bare = Label { text: s.to_string(), size, color: Color::WHITE, lift: Some(0.0) };
    let origin = bare.draw_y(h as f32 / 2.0);
    crate::widgets::probe::inked((format!("text:{s}"), size.to_bits()), w, h, || bare.into()).map(|ink| origin - ink.centre).unwrap_or(0.0)
}

pub struct Label {
    text: String,
    size: f32,
    color: Color,
    lift: Option<f32>,
}

impl Label {
    pub fn new(s: impl Into<String>, size: f32, color: Color) -> Self {
        Self { text: s.into(), size, color, lift: None }
    }

    fn draw_y(&self, row: f32) -> f32 {
        (row + self.lift.unwrap_or_else(|| lift(&self.text, self.size))).round()
    }

    fn width(&self) -> f32 {
        text_px(&self.text, self.size).ceil()
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Label
where
    Renderer: TextRenderer<Font = iced::Font>,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width()), Length::Fixed(self.size))
    }

    fn layout(&self, _tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.width(), self.size))
    }

    fn draw(&self, _tree: &Tree, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: iced::mouse::Cursor, viewport: &Rectangle) {
        let bounds = layout.bounds();
        let text = text::Text {
            content: self.text.clone(),
            bounds: Size::new(bounds.width, self.size),
            size: Pixels(self.size),
            line_height: LineHeight::Relative(1.0),
            font: Renderer::default_font(renderer),
            horizontal_alignment: alignment::Horizontal::Center,
            vertical_alignment: alignment::Vertical::Center,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::None,
        };
        let center = Point::new(bounds.center_x(), self.draw_y(bounds.center_y()));
        let box_ = Rectangle { x: bounds.x, y: center.y - self.size, width: bounds.width, height: 2.0 * self.size };
        let Some(clip) = super::sizing::clipped(box_, viewport) else { return };
        renderer.fill_text(text, center, self.color, clip);
    }
}

impl<'a, Message: 'a, Theme: 'a, Renderer> From<Label> for Element<'a, Message, Theme, Renderer>
where
    Renderer: TextRenderer<Font = iced::Font> + 'a,
{
    fn from(label: Label) -> Self {
        Element::new(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_as_wide_as_its_text_and_as_tall_as_its_size() {
        let widget = Label::new("LT", 10.5, Color::BLACK);
        let size = <Label as Widget<(), (), iced::Renderer>>::size(&widget);
        assert_eq!(size.height, Length::Fixed(10.5));
        assert_eq!(size.width, Length::Fixed(text_px("LT", 10.5).ceil()));
    }

    #[test]
    fn text_is_placed_by_its_ink_not_by_its_line_box() {
        assert_eq!(lift("   ", 12.0), 0.0, "nothing to line up, nothing to move");
        for (s, size) in [("LT", 10.5), ("LT", 21.0), ("Lp", 10.5), ("US", 11.0), ("09:20", 12.0), ("74%", 11.0)] {
            assert!(lift(s, size).abs() < size / 2.0, "{s:?} at {size}: the correction is a nudge, not a jump: {}", lift(s, size));
            let (w, h) = (80, 48);
            let ink = crate::widgets::probe::inked((format!("placed:{s}"), size.to_bits()), w, h, || Label::new(s, size, Color::WHITE).into()).expect("the text paints");
            let off = ink.centre - h as f32 / 2.0;
            assert!(off.abs() <= 0.6, "{s:?} at {size} inks {off:+.2}px off the row it was given");
        }
    }
}
