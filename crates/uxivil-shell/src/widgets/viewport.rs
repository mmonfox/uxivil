use iced::advanced::widget::{tree, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::{event, Border, Color, Element, Event, Length, Point, Rectangle, Size};

use super::sizing::natural_limits;
use crate::{child_widget, element_from, nested_widget};

pub const RAIL: f32 = 3.0;
pub const RADIUS: f32 = 1.5;
pub const GRAB: f32 = 12.0;

pub struct Viewport<'a, Message, Theme, Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    offset: f32,
    height: f32,
    spill: f32,
    rail: Color,
    on_scroll: Box<dyn Fn(f32, f32) -> Message + 'a>,
    on_drag: Box<dyn Fn(f32) -> Message + 'a>,
    on_content: Box<dyn Fn(f32) -> Message + 'a>,
}

#[derive(Default)]
struct State {
    near: bool,
    held: bool,
    drag: Option<f32>,
    told: f32,
}

pub fn content_of(layout: Layout<'_>) -> f32 {
    layout.children().next().map(|c| c.bounds().height).unwrap_or(0.0)
}

pub fn worth_telling(told: f32, now: f32) -> bool {
    now > 0.0 && (told - now).abs() > 0.5
}

pub fn reach(bounds: Rectangle, spill: f32) -> Rectangle {
    Rectangle { height: bounds.height + spill.max(0.0), ..bounds }
}

pub fn on_rail(bounds: Rectangle, at: Point) -> bool {
    at.x >= bounds.x + bounds.width - GRAB && at.x <= bounds.x + bounds.width && at.y >= bounds.y && at.y <= bounds.y + bounds.height
}

pub fn offset_at(content: f32, height: f32, top: f32) -> f32 {
    let Some((_, len)) = thumb(content, height, 0.0) else { return 0.0 };
    let travel = height - len;
    if travel <= 0.0 {
        return 0.0;
    }
    (top / travel).clamp(0.0, 1.0) * (content - height)
}

pub fn holding(held: bool, press: bool, release: bool, over: bool) -> bool {
    if release {
        false
    } else if press && over {
        true
    } else {
        held
    }
}

impl<'a, Message, Theme, Renderer> Viewport<'a, Message, Theme, Renderer> {
    fn reachable(&self) -> bool {
        true
    }

    pub fn new(
        child: impl Into<Element<'a, Message, Theme, Renderer>>,
        offset: f32,
        height: f32,
        spill: f32,
        rail: Color,
        on_scroll: impl Fn(f32, f32) -> Message + 'a,
        on_drag: impl Fn(f32) -> Message + 'a,
        on_content: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        Self {
            child: child.into(),
            offset: offset.max(0.0),
            height: height.max(0.0),
            spill,
            rail,
            on_scroll: Box::new(on_scroll),
            on_drag: Box::new(on_drag),
            on_content: Box::new(on_content),
        }
    }
}

pub fn shown(content: f32, height: f32) -> f32 {
    content.min(height).max(0.0)
}

pub fn thumb(content: f32, height: f32, offset: f32) -> Option<(f32, f32)> {
    if content <= height || height <= 0.0 {
        return None;
    }
    let len = (height / content * height).max(RAIL * 4.0);
    let travel = height - len;
    let at = (offset / (content - height)).clamp(0.0, 1.0) * travel;
    Some((at.round(), len.round()))
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Viewport<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    child_widget!(tree);

    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let width = limits.max().width;
        let node = self.child.as_widget().layout(&mut tree.children[0], renderer, &natural_limits(width));
        let natural = node.size();
        let visible = shown(natural.height, self.height);
        let top = -self.offset.min((natural.height - visible).max(0.0)).round();
        layout::Node::with_children(Size::new(width, visible), vec![node.move_to(Point::new(0.0, top))])
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let bounds = layout.bounds();
        let Some(clip) = super::sizing::clipped(reach(bounds, self.spill), viewport) else { return };
        let Some(child) = layout.children().next() else { return };
        renderer.with_layer(clip, |renderer| {
            self.child.as_widget().draw(&tree.children[0], renderer, theme, style, child, cursor, &clip);
        });
        let content = content_of(layout);
        if let Some((at, len)) = thumb(content, bounds.height, self.offset) {
            let state = tree.state.downcast_ref::<State>();
            if state.near || state.drag.is_some() {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x + bounds.width - RAIL, y: bounds.y + at, width: RAIL, height: len },
                        border: Border { radius: RADIUS.into(), ..Default::default() },
                        ..Default::default()
                    },
                    self.rail,
                );
            }
        }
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
        let bounds = layout.bounds();
        let over = cursor.is_over(reach(bounds, self.spill));
        let press = matches!(event, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)));
        let release = matches!(event, Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)));
        let content = content_of(layout);
        let at = cursor.position();
        let state = tree.state.downcast_mut::<State>();
        if worth_telling(state.told, content) {
            state.told = content;
            shell.publish((self.on_content)(content));
        }
        state.near = over;
        if release {
            state.drag = None;
        }
        if let (true, Some(at), Some((thumb_at, len))) = (press, at, thumb(content, bounds.height, self.offset)) {
            if on_rail(bounds, at) {
                let inside = at.y - bounds.y - thumb_at;
                let grab = if inside >= 0.0 && inside <= len { inside } else { len / 2.0 };
                state.drag = Some(grab);
                shell.publish((self.on_drag)(offset_at(content, bounds.height, at.y - bounds.y - grab)));
                return event::Status::Captured;
            }
        }
        if let (Some(grab), Some(at)) = (state.drag, at) {
            if matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. })) {
                shell.publish((self.on_drag)(offset_at(content, bounds.height, at.y - bounds.y - grab)));
                return event::Status::Captured;
            }
        }
        let dragging = state.drag.is_some();
        state.held = holding(state.held, press, release, over);
        let reaches = (over || state.held) && !dragging;
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            if over {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y * uxivil_model::model::WHEEL_PX,
                    mouse::ScrollDelta::Pixels { y, .. } => y,
                };
                shell.publish((self.on_scroll)(dy, content));
                return event::Status::Captured;
            }
        }
        let Some(child) = layout.children().next() else { return event::Status::Ignored };
        let inside = if reaches { cursor } else { mouse::Cursor::Unavailable };
        self.child.as_widget_mut().on_event(&mut tree.children[0], event, child, inside, renderer, clipboard, shell, viewport)
    }

    nested_widget!(reach);
}

element_from!(Viewport);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_inside_keeps_the_pointer_reaching_the_list_until_release() {
        assert!(!holding(false, false, false, false));
        assert!(holding(false, true, false, true), "a press inside grabs");
        assert!(!holding(false, true, false, false), "a press outside does not");
        assert!(holding(true, false, false, false), "a grab survives leaving the list");
        assert!(!holding(true, false, true, false), "release lets go");
        assert!(!holding(true, true, true, true), "release wins over press");
    }

    #[test]
    fn a_content_height_is_told_once_per_change_and_never_as_nothing() {
        assert!(worth_telling(0.0, 420.0), "the first measurement is news");
        assert!(!worth_telling(420.0, 420.0), "the same height is told once");
        assert!(!worth_telling(420.0, 420.3), "a sub-pixel wobble is not a change");
        assert!(worth_telling(420.0, 900.0), "a grown list is news again");
        assert!(!worth_telling(420.0, 0.0), "an unmeasured list never clears what is known");
    }

    #[test]
    fn a_short_list_needs_no_thumb_and_fills_only_its_content() {
        assert_eq!(shown(120.0, 330.0), 120.0);
        assert_eq!(thumb(120.0, 330.0, 0.0), None);
    }

    #[test]
    fn the_list_reaches_into_its_spill_below_and_nowhere_else() {
        let b = Rectangle { x: 10.0, y: 20.0, width: 300.0, height: 330.0 };
        let r = reach(b, 10.0);
        assert_eq!((r.x, r.y, r.width), (b.x, b.y, b.width), "the spill never widens the list or lifts its top");
        assert_eq!(r.y + r.height, b.y + b.height + 10.0, "rows show and answer the pointer down into the spill");
        assert_eq!(reach(b, -4.0), b, "a spill never cuts the list shorter than its own height");
    }

    #[test]
    fn the_rail_is_grabbable_along_the_right_edge_only() {
        let b = Rectangle { x: 10.0, y: 20.0, width: 300.0, height: 330.0 };
        assert!(on_rail(b, Point::new(305.0, 100.0)));
        assert!(on_rail(b, Point::new(310.0, 20.0)));
        assert!(!on_rail(b, Point::new(280.0, 100.0)), "the list body is not the rail");
        assert!(!on_rail(b, Point::new(305.0, 400.0)), "below the list is not the rail");
    }

    #[test]
    fn dragging_the_thumb_maps_its_top_back_to_the_scroll_offset() {
        let (content, height) = (900.0, 330.0);
        let (_, len) = thumb(content, height, 0.0).expect("thumb");
        assert_eq!(offset_at(content, height, 0.0), 0.0);
        assert_eq!(offset_at(content, height, height - len), content - height);
        assert_eq!(offset_at(content, height, -50.0), 0.0);
        assert_eq!(offset_at(content, height, height), content - height);
        let mid = offset_at(content, height, (height - len) / 2.0);
        assert!((mid - (content - height) / 2.0).abs() < 0.01, "{mid}");
        let (back, _) = thumb(content, height, mid).expect("thumb");
        assert!((back - ((height - len) / 2.0).round()).abs() <= 1.0, "{back}");
        assert_eq!(offset_at(120.0, height, 10.0), 0.0, "a short list cannot be dragged");
    }

    #[test]
    fn a_long_list_caps_at_the_viewport_and_its_thumb_walks_the_rail() {
        assert_eq!(shown(900.0, 330.0), 330.0);
        let (top, len) = thumb(900.0, 330.0, 0.0).expect("thumb");
        assert_eq!(top, 0.0);
        assert!(len > 0.0 && len < 330.0);
        let (bottom, same) = thumb(900.0, 330.0, 570.0).expect("thumb");
        assert_eq!(same, len);
        assert_eq!(bottom, (330.0 - len).round());
        let (mid, _) = thumb(900.0, 330.0, 285.0).expect("thumb");
        assert!(mid > 0.0 && mid < bottom);
    }
}
