use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::{event, Element, Event, Length, Point, Rectangle, Size, Vector};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Free,
    Horizontal,
    Vertical,
}

pub const SLOP: f32 = 6.0;

pub struct DragArea<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    on_press: Box<dyn Fn(Point) -> Message + 'a>,
    on_move: Box<dyn Fn(Point) -> Message + 'a>,
    on_release: Message,
    axis: Axis,
    drags: bool,
    hold: Option<HoldHooks<Message>>,
}

struct HoldHooks<Message> {
    start: Box<dyn Fn(Point) -> Message>,
    moved: Box<dyn Fn(Point) -> Message>,
    end: Message,
}

#[derive(Default)]
struct State {
    dragging: bool,
    pending: Option<Point>,
    holding: bool,
    last: Point,
}

impl<'a, Message, Theme, Renderer> DragArea<'a, Message, Theme, Renderer> {
    pub fn new(
        child: impl Into<Element<'a, Message, Theme, Renderer>>,
        on_press: impl Fn(Point) -> Message + 'a,
        on_move: impl Fn(Point) -> Message + 'a,
        on_release: Message,
    ) -> Self {
        Self { child: child.into(), on_press: Box::new(on_press), on_move: Box::new(on_move), on_release, axis: Axis::Free, drags: true, hold: None }
    }

    pub fn hold(mut self, start: impl Fn(Point) -> Message + 'static, moved: impl Fn(Point) -> Message + 'static, end: Message) -> Self {
        self.hold = Some(HoldHooks { start: Box::new(start), moved: Box::new(moved), end });
        self
    }

    pub fn still(mut self) -> Self {
        self.drags = false;
        self
    }

    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
}

fn relative(cursor: mouse::Cursor, bounds: Rectangle, last: Point) -> Point {
    cursor.position().map(|p| Point::new(p.x - bounds.x, p.y - bounds.y)).unwrap_or(last)
}

fn past_slop(axis: Axis, from: Point, to: Point) -> bool {
    let (dx, dy) = ((to.x - from.x).abs(), (to.y - from.y).abs());
    match axis {
        Axis::Free => dx.max(dy) > SLOP,
        Axis::Horizontal => dx > SLOP && dx > dy * 1.5,
        Axis::Vertical => dy > SLOP && dy > dx * 1.5,
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for DragArea<'a, Message, Theme, Renderer>
where
    Message: Clone,
    Renderer: renderer::Renderer,
{
    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.child.as_widget().layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.child.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(&self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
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
        let status = self.child.as_widget_mut().on_event(&mut tree.children[0], event.clone(), layout, cursor, renderer, clipboard, shell, viewport);
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.last = relative(cursor, bounds, state.last);
                if state.holding {
                    if let Some(h) = &self.hold {
                        shell.publish((h.moved)(state.last));
                    }
                }
                if let Some(from) = state.pending.filter(|_| self.drags) {
                    if past_slop(self.axis, from, state.last) {
                        state.pending = None;
                        state.dragging = true;
                        shell.publish((self.on_press)(from));
                    }
                }
                if state.dragging {
                    shell.publish((self.on_move)(state.last));
                    return event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if cursor.is_over(bounds) => {
                state.last = relative(cursor, bounds, state.last);
                if let Some(h) = &self.hold {
                    state.holding = true;
                    shell.publish((h.start)(state.last));
                }
                if !self.drags {
                    state.pending = Some(state.last);
                    return status;
                }
                if status == event::Status::Ignored && self.axis == Axis::Free {
                    state.dragging = true;
                    shell.publish((self.on_press)(state.last));
                    return event::Status::Captured;
                }
                state.pending = Some(state.last);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.pending = None;
                if state.holding {
                    state.holding = false;
                    if let Some(h) = &self.hold {
                        shell.publish(h.end.clone());
                    }
                }
                if state.dragging {
                    state.dragging = false;
                    shell.publish(self.on_release.clone());
                    return event::Status::Captured;
                }
            }
            _ => {}
        }
        status
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().dragging {
            return mouse::Interaction::Grabbing;
        }
        self.child.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'_>, renderer: &Renderer, translation: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.child.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<DragArea<'a, Message, Theme, Renderer>> for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(w: DragArea<'a, Message, Theme, Renderer>) -> Self {
        Element::new(w)
    }
}
