use iced::advanced::widget::{tree, Tree};
use iced::advanced::{mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::{event, Element, Event, Rectangle};

use crate::child_widget;
use crate::element_from;

pub struct Hover<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    on_change: Box<dyn Fn(bool) -> Message + 'a>,
}

#[derive(Default)]
struct State {
    over: bool,
}

impl<'a, Message, Theme, Renderer> Hover<'a, Message, Theme, Renderer> {
    pub fn new(child: impl Into<Element<'a, Message, Theme, Renderer>>, on_change: impl Fn(bool) -> Message + 'a) -> Self {
        Self { child: child.into(), on_change: Box::new(on_change) }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Hover<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    child_widget!(size);
    child_widget!(reach);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    child_widget!(tree);

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.child.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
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
        let over = cursor.is_over(layout.bounds()) && !matches!(event, Event::Mouse(mouse::Event::CursorLeft));
        let state = tree.state.downcast_mut::<State>();
        if state.over != over {
            state.over = over;
            shell.publish((self.on_change)(over));
        }
        self.child.as_widget_mut().on_event(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport)
    }
}

element_from!(Hover);
