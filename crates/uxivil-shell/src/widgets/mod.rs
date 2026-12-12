pub mod drag;
pub mod float;
pub mod floor;
pub mod hover;
pub mod icon;
pub mod inert;
pub mod sizing;
pub mod label;
pub mod presence;
pub mod probe;
pub mod slide;
pub mod transition;
pub mod viewport;

pub use drag::{Axis, DragArea};
pub use float::Float;
pub use floor::Floor;
pub use hover::Hover;
pub use icon::Icon;
pub use inert::Inert;
pub use presence::Presence;
pub use slide::Slide;
pub use transition::Transition;
pub use viewport::Viewport;
pub mod kit;
pub mod slider;
pub mod ring;

pub fn unroll<'a, M: 'a>(child: iced::Element<'a, M>, k: f32, entering: bool, bar_at_bottom: bool) -> iced::Element<'a, M> {
    let grown = Presence::new(child, k, presence::Orientation::Vertical, entering);
    match bar_at_bottom {
        true => grown.anchored_to_end().into(),
        false => grown.into(),
    }
}

pub fn presence<'a, M: 'a>(child: iced::Element<'a, M>, k: f32, horizontal: bool, entering: bool) -> iced::Element<'a, M> {
    Presence::new(child, k, if horizontal { presence::Orientation::Horizontal } else { presence::Orientation::Vertical }, entering).into()
}

pub fn alphas(p: f32) -> (f32, f32) {
    let m = transition::metrics(p, 1.0, iced::Size::ZERO, iced::Size::ZERO, 1.0);
    (m.out_alpha, m.in_alpha)
}

pub fn swap_alphas(p: f32) -> (f32, f32) {
    let m = transition::metrics(p, 0.0, iced::Size::ZERO, iced::Size::ZERO, 0.0);
    (m.out_alpha, m.in_alpha)
}

#[macro_export]
macro_rules! child_widget {
    (tree) => {
        fn children(&self) -> Vec<iced::advanced::widget::Tree> {
            vec![iced::advanced::widget::Tree::new(&self.child)]
        }

        fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
            tree.diff_children(std::slice::from_ref(&self.child));
        }
    };
    (stateless) => {
        fn tag(&self) -> iced::advanced::widget::tree::Tag {
            iced::advanced::widget::tree::Tag::stateless()
        }

        $crate::child_widget!(tree);
    };
    (size) => {
        fn size(&self) -> iced::Size<iced::Length> {
            self.child.as_widget().size()
        }

        fn layout(
            &self,
            tree: &mut iced::advanced::widget::Tree,
            renderer: &Renderer,
            limits: &iced::advanced::layout::Limits,
        ) -> iced::advanced::layout::Node {
            self.child.as_widget().layout(&mut tree.children[0], renderer, limits)
        }
    };
    (reach) => {
        fn operate(
            &self,
            tree: &mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            renderer: &Renderer,
            operation: &mut dyn iced::advanced::widget::Operation,
        ) {
            self.child.as_widget().operate(&mut tree.children[0], layout, renderer, operation);
        }

        fn mouse_interaction(
            &self,
            tree: &iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            cursor: iced::advanced::mouse::Cursor,
            viewport: &iced::Rectangle,
            renderer: &Renderer,
        ) -> iced::advanced::mouse::Interaction {
            self.child.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
        }

        fn overlay<'o>(
            &'o mut self,
            tree: &'o mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            renderer: &Renderer,
            translation: iced::Vector,
        ) -> Option<iced::advanced::overlay::Element<'o, Message, Theme, Renderer>> {
            self.child.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, translation)
        }
    };
}

#[macro_export]
macro_rules! nested_widget {
    () => {
        $crate::nested_widget!(events);
        $crate::nested_widget!(reach);
    };
    (events) => {
        fn on_event(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            event: iced::Event,
            layout: iced::advanced::Layout<'_>,
            cursor: iced::advanced::mouse::Cursor,
            renderer: &Renderer,
            clipboard: &mut dyn iced::advanced::Clipboard,
            shell: &mut iced::advanced::Shell<'_, Message>,
            viewport: &iced::Rectangle,
        ) -> iced::event::Status {
            if !self.reachable() {
                return iced::event::Status::Ignored;
            }
            let Some(inner) = layout.children().next() else { return iced::event::Status::Ignored };
            self.child.as_widget_mut().on_event(&mut tree.children[0], event, inner, cursor, renderer, clipboard, shell, viewport)
        }
    };
    (reach) => {
        fn operate(
            &self,
            tree: &mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            renderer: &Renderer,
            operation: &mut dyn iced::advanced::widget::Operation,
        ) {
            let Some(inner) = layout.children().next() else { return };
            self.child.as_widget().operate(&mut tree.children[0], inner, renderer, operation);
        }

        fn mouse_interaction(
            &self,
            tree: &iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            cursor: iced::advanced::mouse::Cursor,
            viewport: &iced::Rectangle,
            renderer: &Renderer,
        ) -> iced::advanced::mouse::Interaction {
            match layout.children().next() {
                Some(inner) if self.reachable() => self.child.as_widget().mouse_interaction(&tree.children[0], inner, cursor, viewport, renderer),
                _ => iced::advanced::mouse::Interaction::None,
            }
        }

        fn overlay<'o>(
            &'o mut self,
            tree: &'o mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            renderer: &Renderer,
            translation: iced::Vector,
        ) -> Option<iced::advanced::overlay::Element<'o, Message, Theme, Renderer>> {
            if !self.reachable() {
                return None;
            }
            let inner = layout.children().next()?;
            self.child.as_widget_mut().overlay(&mut tree.children[0], inner, renderer, translation)
        }
    };
}

#[macro_export]
macro_rules! element_from {
    ($widget:ident) => {
        impl<'a, Message, Theme, Renderer> From<$widget<'a, Message, Theme, Renderer>> for iced::Element<'a, Message, Theme, Renderer>
        where
            Message: 'a,
            Theme: 'a,
            Renderer: iced::advanced::renderer::Renderer + 'a,
        {
            fn from(w: $widget<'a, Message, Theme, Renderer>) -> Self {
                iced::Element::new(w)
            }
        }
    };
}

pub fn squeeze<'a, M: 'a>(child: iced::Element<'a, M>, k: f32, entering: bool) -> iced::Element<'a, M> {
    Presence::new(child, k, presence::Orientation::Horizontal, entering).centered().into()
}
