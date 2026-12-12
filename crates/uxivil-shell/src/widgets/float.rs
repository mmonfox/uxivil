use iced::advanced::widget::Tree;
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::{event, Element, Event, Point, Rectangle, Size, Vector};

use crate::child_widget;
use crate::element_from;

pub struct Float<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    over: Element<'a, Message, Theme, Renderer>,
    show: bool,
    rise: bool,
}

impl<'a, Message, Theme, Renderer> Float<'a, Message, Theme, Renderer> {
    pub fn new(child: impl Into<Element<'a, Message, Theme, Renderer>>, over: impl Into<Element<'a, Message, Theme, Renderer>>, show: bool) -> Self {
        Self { child: child.into(), over: over.into(), show, rise: false }
    }

    pub fn rise(mut self, rise: bool) -> Self {
        self.rise = rise;
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Float<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    child_widget!(size);

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<Seen>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(Seen(std::cell::Cell::new(None)))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child), Tree::new(&self.over)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.child, &self.over]);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        tree.state.downcast_ref::<Seen>().0.set(Some(*viewport));
        self.child.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(&self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.child.as_widget().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.child.as_widget_mut().on_event(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport)
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'_>, renderer: &Renderer, translation: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let Self { child, over, show, rise } = self;
        let (below, above) = tree.children.split_at_mut(1);
        let under = child.as_widget_mut().overlay(&mut below[0], layout, renderer, translation);
        if !*show {
            return under;
        }
        let bounds = layout.bounds();
        let clip = tree.state.downcast_ref::<Seen>().0.get();
        let mine = overlay::Element::new(Box::new(Over {
            element: over,
            tree: &mut above[0],
            position: bounds.position() + translation,
            width: bounds.width,
            base: bounds.height,
            rise: *rise,
            clip,
        }));
        Some(match under {
            Some(u) => overlay::Group::with_children(vec![u, mine]).overlay(),
            None => mine,
        })
    }
}

struct Seen(std::cell::Cell<Option<Rectangle>>);

struct Over<'a, 'b, Message, Theme, Renderer> {
    element: &'b mut Element<'a, Message, Theme, Renderer>,
    tree: &'b mut Tree,
    position: Point,
    width: f32,
    base: f32,
    rise: bool,
    clip: Option<Rectangle>,
}

impl<'a, 'b, Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer> for Over<'a, 'b, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, Size::new(self.width, bounds.height));
        let node = self.element.as_widget().layout(self.tree, renderer, &limits);
        let lift = if self.rise { node.size().height - self.base } else { 0.0 };
        node.move_to(Point::new(self.position.x, self.position.y - lift))
    }

    fn is_over(&self, _layout: Layout<'_>, _renderer: &Renderer, _cursor_position: Point) -> bool {
        false
    }

    fn draw(&self, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor) {
        let bounds = layout.bounds();
        let Some(within) = self.clip.map_or(Some(bounds), |c| crate::widgets::sizing::clipped(bounds, &c)) else { return };
        renderer.with_layer(within, |renderer| {
            self.element.as_widget().draw(self.tree, renderer, theme, style, layout, mouse::Cursor::Unavailable, &within);
        });
    }
}

element_from!(Float);
