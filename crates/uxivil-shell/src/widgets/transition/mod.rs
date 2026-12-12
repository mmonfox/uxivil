mod metrics;

pub use metrics::{about, metrics};

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::{event, Element, Event, Length, Point, Rectangle, Size, Vector};

use crate::element_from;
use super::sizing::natural_limits;

pub struct Transition<'a, Message, Theme, Renderer> {
    outgoing: Option<Element<'a, Message, Theme, Renderer>>,
    incoming: Element<'a, Message, Theme, Renderer>,
    p: f32,
    dir: f32,
    travel: f32,
    lift: Option<f32>,
    anchor: (f32, f32),
}

impl<'a, Message, Theme, Renderer> Transition<'a, Message, Theme, Renderer> {
    pub fn new(
        outgoing: Option<Element<'a, Message, Theme, Renderer>>,
        incoming: impl Into<Element<'a, Message, Theme, Renderer>>,
        p: f32,
        dir: f32,
        travel: f32,
    ) -> Self {
        Self { outgoing, incoming: incoming.into(), p: p.clamp(0.0, 1.0), dir, travel, lift: None, anchor: (0.5, 0.5) }
    }

    pub fn lift(mut self, scale: f32) -> Self {
        self.lift = (scale != 1.0).then_some(scale);
        self
    }

    pub fn anchor(mut self, x: f32, y: f32) -> Self {
        self.anchor = (x, y);
        self
    }

    fn incoming_index(&self) -> usize {
        usize::from(self.outgoing.is_some())
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Transition<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn children(&self) -> Vec<Tree> {
        match &self.outgoing {
            Some(out) => vec![Tree::new(out), Tree::new(&self.incoming)],
            None => vec![Tree::new(&self.incoming)],
        }
    }

    fn diff(&self, tree: &mut Tree) {
        match &self.outgoing {
            Some(out) => tree.diff_children(&[out, &self.incoming]),
            None => tree.diff_children(std::slice::from_ref(&self.incoming)),
        }
    }

    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let width = limits.max().width;
        let inner = natural_limits(width);
        let i = self.incoming_index();
        let mut nodes = Vec::with_capacity(2);
        let out_size = match &self.outgoing {
            Some(out) => {
                let node = out.as_widget().layout(&mut tree.children[0], renderer, &inner);
                let size = node.size();
                nodes.push(node);
                size
            }
            None => Size::ZERO,
        };
        let in_node = self.incoming.as_widget().layout(&mut tree.children[i], renderer, &inner);
        let in_size = in_node.size();
        nodes.push(in_node);
        let from = if self.outgoing.is_some() { out_size } else { in_size };
        let m = metrics(self.p, self.dir, from, in_size, self.travel);
        if self.outgoing.is_some() {
            nodes[0] = std::mem::take(&mut nodes[0]).move_to(Point::new(m.out_shift, 0.0));
        }
        nodes[i] = std::mem::take(&mut nodes[i]).move_to(Point::new(m.in_shift, 0.0));
        layout::Node::with_children(m.size, nodes)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = super::sizing::clipped(bounds, viewport) else { return };
        let paint = |renderer: &mut Renderer| {
            let mut children = layout.children();
            renderer.with_layer(clip, |renderer| {
                if let Some(out) = &self.outgoing {
                    if let Some(child) = children.next() {
                        out.as_widget().draw(&tree.children[0], renderer, theme, style, child, mouse::Cursor::Unavailable, &clip);
                    }
                }
                if let Some(child) = children.next() {
                    self.incoming.as_widget().draw(&tree.children[self.incoming_index()], renderer, theme, style, child, cursor, &clip);
                }
            });
        };
        match self.lift {
            Some(s) => renderer.with_transformation(about(bounds, s, self.anchor), paint),
            None => paint(renderer),
        }
    }

    fn operate(&self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let i = self.incoming_index();
        let Some(child) = layout.children().nth(i) else { return };
        self.incoming.as_widget().operate(&mut tree.children[i], child, renderer, operation);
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
        let i = self.incoming_index();
        let Some(child) = layout.children().nth(i) else { return event::Status::Ignored };
        self.incoming.as_widget_mut().on_event(&mut tree.children[i], event, child, cursor, renderer, clipboard, shell, viewport)
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let i = self.incoming_index();
        match layout.children().nth(i) {
            Some(child) => self.incoming.as_widget().mouse_interaction(&tree.children[i], child, cursor, viewport, renderer),
            None => mouse::Interaction::None,
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let i = self.incoming_index();
        let mut children = layout.children();
        let out_layout = (i == 1).then(|| children.next()).flatten();
        let in_layout = children.next();
        let (before, after) = tree.children.split_at_mut(i.max(1));
        let mut layers = Vec::new();
        if i == 1 {
            if let (Some(out), Some(child)) = (self.outgoing.as_mut(), out_layout) {
                if let Some(o) = out.as_widget_mut().overlay(&mut before[0], child, renderer, translation) {
                    layers.push(o);
                }
            }
            if let Some(child) = in_layout {
                if let Some(o) = self.incoming.as_widget_mut().overlay(&mut after[0], child, renderer, translation) {
                    layers.push(o);
                }
            }
        } else if let Some(child) = in_layout {
            if let Some(o) = self.incoming.as_widget_mut().overlay(&mut before[0], child, renderer, translation) {
                layers.push(o);
            }
        }
        (!layers.is_empty()).then(|| overlay::Group::with_children(layers).overlay())
    }
}

element_from!(Transition);
