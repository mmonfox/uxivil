use iced::advanced::widget::Tree;
use iced::advanced::{layout, mouse, renderer, Layout, Widget};
use iced::{Element, Length, Rectangle, Size};

use crate::{child_widget, element_from, nested_widget};

pub struct Floor<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    height: f32,
}

impl<'a, Message, Theme, Renderer> Floor<'a, Message, Theme, Renderer> {
    fn reachable(&self) -> bool {
        true
    }

    pub fn new(child: impl Into<Element<'a, Message, Theme, Renderer>>, height: f32) -> Self {
        Self { child: child.into(), height }
    }
}

pub fn floored(natural: Size, height: f32) -> Size {
    Size::new(natural.width, natural.height.max(height.max(0.0)))
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Floor<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    child_widget!(stateless);

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = self.child.as_widget().layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(floored(node.size(), self.height), vec![node])
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let Some(inner) = layout.children().next() else { return };
        self.child.as_widget().draw(&tree.children[0], renderer, theme, style, inner, cursor, viewport);
    }

    nested_widget!();
}

element_from!(Floor);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_raises_short_content_to_its_height_and_never_cuts_taller_content() {
        assert_eq!(floored(Size::new(300.0, 80.0), 330.0), Size::new(300.0, 330.0));
        assert_eq!(floored(Size::new(300.0, 500.0), 330.0), Size::new(300.0, 500.0));
        assert_eq!(floored(Size::new(300.0, 80.0), -5.0), Size::new(300.0, 80.0));
    }
}
