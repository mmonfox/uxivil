use iced::advanced::widget::Tree;
use iced::advanced::{layout, mouse, renderer, Layout, Widget};
use iced::{Element, Length, Rectangle, Size, Vector};

use crate::{child_widget, element_from, nested_widget};

pub struct Slide<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    dx: f32,
    dy: f32,
}

impl<'a, Message, Theme, Renderer> Slide<'a, Message, Theme, Renderer> {
    fn reachable(&self) -> bool {
        true
    }

    pub fn new(child: impl Into<Element<'a, Message, Theme, Renderer>>, dx: f32) -> Self {
        Self { child: child.into(), dx, dy: 0.0 }
    }

    pub fn lift(mut self, dy: f32) -> Self {
        self.dy = dy;
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Slide<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    child_widget!(stateless);

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = self.child.as_widget().layout(&mut tree.children[0], renderer, limits);
        let size = node.size();
        layout::Node::with_children(size, vec![node.translate(Vector::new(self.dx.round(), self.dy.round()))])
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let Some(inner) = layout.children().next() else { return };
        let Some(clip) = super::sizing::clipped(inner.bounds(), viewport) else { return };
        renderer.with_layer(clip, |renderer| {
            self.child.as_widget().draw(&tree.children[0], renderer, theme, style, inner, cursor, &clip);
        });
    }

    nested_widget!();
}

element_from!(Slide);

#[cfg(test)]
mod tests {
    use super::super::sizing::clipped;
    use iced::Rectangle;

    const CARD: Rectangle = Rectangle { x: 0.0, y: 0.0, width: 300.0, height: 200.0 };

    fn slid(dx: f32, dy: f32) -> Rectangle {
        Rectangle { x: 20.0 + dx, y: 40.0 + dy, width: 260.0, height: 34.0 }
    }

    #[test]
    fn a_row_swiped_away_is_cut_at_the_card_edge_not_beyond_it() {
        let clip = clipped(slid(200.0, 0.0), &CARD).expect("part of the row is still on the card");
        assert!(clip.x + clip.width <= CARD.x + CARD.width, "the flying row reaches past the card");
        assert_eq!(clip.x, 220.0);
        assert_eq!(clip.width, 80.0);
    }

    #[test]
    fn a_row_lifted_clear_of_the_card_draws_nothing() {
        assert_eq!(clipped(slid(0.0, 400.0), &CARD), None);
        assert_eq!(clipped(slid(-400.0, 0.0), &CARD), None);
    }

    #[test]
    fn a_row_that_has_not_moved_keeps_its_whole_box() {
        assert_eq!(clipped(slid(0.0, 0.0), &CARD), Some(slid(0.0, 0.0)));
    }
}
