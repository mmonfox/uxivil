use iced::advanced::widget::Tree;
use iced::advanced::{mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::{event, Element, Event, Rectangle};

use crate::child_widget;
use crate::element_from;

pub struct Inert<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    frozen: bool,
}

impl<'a, Message, Theme, Renderer> Inert<'a, Message, Theme, Renderer> {
    pub fn new(child: impl Into<Element<'a, Message, Theme, Renderer>>, frozen: bool) -> Self {
        Self { child: child.into(), frozen }
    }

    fn cursor(&self, cursor: mouse::Cursor) -> mouse::Cursor {
        if self.frozen {
            mouse::Cursor::Unavailable
        } else {
            cursor
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Inert<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    child_widget!(stateless);
    child_widget!(size);
    child_widget!(reach);

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.child.as_widget().draw(&tree.children[0], renderer, theme, style, layout, self.cursor(cursor), viewport);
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
        if self.frozen && matches!(event, Event::Mouse(_) | Event::Touch(_)) {
            return event::Status::Ignored;
        }
        let seen = self.cursor(cursor);
        self.child.as_widget_mut().on_event(&mut tree.children[0], event, layout, seen, renderer, clipboard, shell, viewport)
    }
}

element_from!(Inert);
