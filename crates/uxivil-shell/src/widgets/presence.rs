use iced::advanced::widget::Tree;
use iced::advanced::{layout, mouse, renderer, Layout, Widget};
use iced::{Element, Length, Rectangle, Size};

use super::sizing::natural_limits;
use crate::{child_widget, element_from, nested_widget};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

pub fn extent(p: f32, natural: Size, orientation: Orientation, entering: bool) -> Size {
    let k = p.clamp(0.0, 1.0);
    let along = |full: f32| if entering { (full * k).round() } else { full - (full * (1.0 - k)).round() };
    match orientation {
        Orientation::Horizontal => Size::new(along(natural.width), natural.height),
        Orientation::Vertical => Size::new(natural.width, along(natural.height)),
    }
}

pub fn center_offset(size: f32, natural: f32) -> f32 {
    ((size - natural) / 2.0).round()
}

pub struct Presence<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    p: f32,
    orientation: Orientation,
    entering: bool,
    from_end: bool,
    from_center: bool,
    window: Option<(Size, Size)>,
}

impl<'a, Message, Theme, Renderer> Presence<'a, Message, Theme, Renderer> {
    fn reachable(&self) -> bool {
        self.p > 0.0
    }

    pub fn window(child: impl Into<Element<'a, Message, Theme, Renderer>>, natural: Size, size: Size) -> Self {
        Self { window: Some((natural, size)), ..Self::new(child, 1.0, Orientation::Horizontal, false) }
    }

    pub fn new(child: impl Into<Element<'a, Message, Theme, Renderer>>, p: f32, orientation: Orientation, entering: bool) -> Self {
        Self { child: child.into(), p: p.clamp(0.0, 1.0), orientation, entering, from_end: false, from_center: false, window: None }
    }

    pub fn anchored_to_end(mut self) -> Self {
        self.from_end = true;
        self
    }

    pub fn centered(mut self) -> Self {
        self.from_center = true;
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Presence<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    child_widget!(stateless);

    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let inner = match self.window {
            Some((natural, _)) => layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, natural.height)),
            None => natural_limits(limits.max().width),
        };
        let node = self.child.as_widget().layout(&mut tree.children[0], renderer, &inner);
        let natural = node.size();
        let size = self.window.map(|(_, size)| size).unwrap_or_else(|| extent(self.p, natural, self.orientation, self.entering));
        let node = match (self.from_end, self.from_center, self.orientation) {
            _ if self.window.is_some() && self.from_center => node.move_to(iced::Point::new(center_offset(size.width, natural.width), center_offset(size.height, natural.height))),
            _ if self.window.is_some() => node,
            (true, _, Orientation::Horizontal) => node.move_to(iced::Point::new(size.width - natural.width, 0.0)),
            (true, _, Orientation::Vertical) => node.move_to(iced::Point::new(0.0, size.height - natural.height)),
            (_, true, Orientation::Horizontal) => node.move_to(iced::Point::new(center_offset(size.width, natural.width), 0.0)),
            (_, true, Orientation::Vertical) => node.move_to(iced::Point::new(0.0, center_offset(size.height, natural.height))),
            _ => node,
        };
        layout::Node::with_children(size, vec![node])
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
        let Some(child) = layout.children().next() else { return };
        let Some(clip) = super::sizing::clipped(bounds, viewport) else { return };
        renderer.with_layer(clip, |renderer| {
            self.child.as_widget().draw(&tree.children[0], renderer, theme, style, child, cursor, &clip);
        });
    }

    nested_widget!();
}

element_from!(Presence);

#[cfg(test)]
mod tests {
    use super::*;

    const NAT: Size = Size { width: 40.0, height: 24.0 };

    #[test]
    fn a_settled_presence_is_exactly_shown_or_exactly_hidden() {
        assert_eq!(extent(1.0, NAT, Orientation::Vertical, true), NAT, "shown must be exactly the natural size, not epsilon short");
        assert_eq!(extent(0.0, NAT, Orientation::Vertical, true), Size::new(NAT.width, 0.0), "hidden must be exactly zero, not epsilon tall");
        assert_eq!(extent(0.0, NAT, Orientation::Horizontal, false), Size::new(0.0, NAT.height), "a settled leaving presence collapses to exactly zero");
        assert_eq!(extent(1.0, NAT, Orientation::Horizontal, false), NAT, "a leaving presence that never started leaving stays exactly at its natural size");
    }

    #[test]
    fn ends_are_exact() {
        assert_eq!(extent(0.0, NAT, Orientation::Horizontal, true), Size::new(0.0, 24.0));
        assert_eq!(extent(1.0, NAT, Orientation::Horizontal, true), NAT);
        assert_eq!(extent(0.0, NAT, Orientation::Vertical, false), Size::new(40.0, 0.0));
        assert_eq!(extent(1.0, NAT, Orientation::Vertical, false), NAT);
    }

    #[test]
    fn main_axis_is_monotonic_and_cross_axis_is_fixed() {
        let mut last = -1.0;
        for i in 0..=50 {
            let s = extent(i as f32 / 50.0, NAT, Orientation::Horizontal, true);
            assert!(s.width >= last);
            assert_eq!(s.height, NAT.height);
            last = s.width;
        }
    }

    #[test]
    fn one_entering_and_one_leaving_always_fill_the_same_room() {
        for i in 0..=100 {
            let k = i as f32 / 100.0;
            let coming = extent(k, NAT, Orientation::Horizontal, true).width;
            let going = extent(1.0 - k, NAT, Orientation::Horizontal, false).width;
            assert_eq!(coming + going, NAT.width, "at {i}");
        }
    }
}
