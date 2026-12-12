
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Program};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::theme as t;
use crate::layout;

pub const TRACK: f32 = layout::SLIDER_TRACK;
const GAP: f32 = layout::SLIDER_GAP;
const HANDLE_W: f32 = layout::SLIDER_HANDLE_W;
const HANDLE_H: f32 = layout::SLIDER_HANDLE_H;
const HANDLE_H_PRESSED: f32 = layout::SLIDER_HANDLE_H_PRESSED;
pub const HEIGHT: f32 = layout::SLIDER_H;
pub const SAFE: f32 = layout::SLIDER_SAFE;
pub const LOUD: f32 = layout::SLIDER_LOUD;
const GRAB: f32 = layout::SLIDER_GRAB;

pub struct Slider<M> {
    pub value: f32,
    pub alpha: f32,
    pub guard: bool,
    pub on_change: Box<dyn Fn(f32) -> M>,
    pub on_release: Box<dyn Fn(f32) -> M>,
}

#[derive(Default)]
pub struct State {
    dragging: bool,
    guarded: bool,
    press_x: f32,
    base: f32,
}

pub fn usable(width: f32) -> f32 {
    width - HANDLE_W - 2.0 * GAP
}

pub fn value_at(x: f32, width: f32) -> f32 {
    ((x - HANDLE_W / 2.0 - GAP) / usable(width)).clamp(0.0, 1.0)
}

pub fn handle_x(width: f32, value: f32) -> f32 {
    usable(width) * value + GAP + HANDLE_W / 2.0
}

pub fn press(x: f32, width: f32, value: f32, guard: bool) -> (f32, bool) {
    let guarded = guard && (x - handle_x(width, value)).abs() > GRAB;
    let v = value_at(x, width);
    (if guarded { v.min(SAFE.max(value)) } else { v }, guarded)
}

pub fn drag(x: f32, width: f32, value: f32, base: f32, press_x: f32, guarded: bool) -> f32 {
    if guarded {
        (base + (x - press_x) / usable(width)).clamp(0.0, 1.0)
    } else {
        let _ = value;
        value_at(x, width)
    }
}

impl<M: Clone> Slider<M> {
    pub fn new(value: f32, alpha: f32, guard: bool, on_change: impl Fn(f32) -> M + 'static, on_release: impl Fn(f32) -> M + 'static) -> Self {
        Self { value, alpha, guard, on_change: Box::new(on_change), on_release: Box::new(on_release) }
    }

    pub fn view(self) -> Element<'static, M>
    where
        M: 'static,
    {
        Canvas::new(self).width(Length::Fill).height(Length::Fixed(HEIGHT)).into()
    }

    fn dragged(&self, x: f32, width: f32, state: &State) -> f32 {
        drag(x, width, self.value, state.base, state.press_x, state.guarded)
    }
}

impl<M: Clone> Program<M> for Slider<M> {
    type State = State;

    fn update(&self, state: &mut State, event: canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> (canvas::event::Status, Option<M>) {
        use canvas::event::Status;
        use iced::mouse::{Button, Event as ME, ScrollDelta};
        let pos = cursor.position_in(bounds);
        match event {
            canvas::Event::Mouse(ME::ButtonPressed(Button::Left)) => {
                if let Some(p) = pos {
                    state.dragging = true;
                    state.press_x = p.x;
                    let (v, guarded) = press(p.x, bounds.width, self.value, self.guard);
                    state.guarded = guarded;
                    state.base = v;
                    return (Status::Captured, Some((self.on_change)(v)));
                }
            }
            canvas::Event::Mouse(ME::CursorMoved { .. }) if state.dragging => {
                let x = cursor.position().map(|p| p.x - bounds.x).unwrap_or(0.0);
                let v = self.dragged(x, bounds.width, state);
                return (Status::Captured, Some((self.on_change)(v)));
            }
            canvas::Event::Mouse(ME::ButtonReleased(Button::Left)) if state.dragging => {
                state.dragging = false;
                let x = cursor.position().map(|p| p.x - bounds.x);
                let v = x.map(|x| self.dragged(x, bounds.width, state)).unwrap_or(self.value);
                state.guarded = false;
                return (Status::Captured, Some((self.on_release)(v)));
            }
            canvas::Event::Mouse(ME::WheelScrolled { delta }) if pos.is_some() => {
                let d = match delta {
                    ScrollDelta::Lines { y, .. } => y,
                    ScrollDelta::Pixels { y, .. } => y / 40.0,
                };
                if d == 0.0 {
                    return (Status::Ignored, None);
                }
                let v = (self.value + d.signum() * 0.05).clamp(0.0, 1.0);
                return (Status::Captured, Some((self.on_release)(v)));
            }
            _ => {}
        }
        (Status::Ignored, None)
    }

    fn draw(&self, state: &State, renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let cy = bounds.height / 2.0;
        let usable = usable(w);
        let filled_w = (usable * self.value).max(0.0);
        let handle_x = filled_w + GAP;
        let handle_h = if state.dragging { HANDLE_H_PRESSED } else { HANDLE_H };
        let fg = if self.guard && self.value > LOUD { t::error(self.alpha) } else { t::primary(self.alpha) };
        let bg = t::secondary_container(self.alpha);

        if filled_w > 0.5 {
            rounded(&mut f, Point::new(0.0, cy - TRACK / 2.0), Size::new(filled_w, TRACK), TRACK / 2.0, 1.5, fg);
        }
        rounded(&mut f, Point::new(handle_x, cy - handle_h / 2.0), Size::new(HANDLE_W, handle_h), HANDLE_W / 2.0, HANDLE_W / 2.0, fg);
        let rem_x = handle_x + HANDLE_W + GAP;
        let rem_w = (w - rem_x).max(0.0);
        if rem_w > 0.5 {
            let k = (rem_w / TRACK).min(1.0);
            rounded(&mut f, Point::new(rem_x, cy - TRACK * k / 2.0), Size::new(rem_w, TRACK * k), 1.5, TRACK / 2.0, bg);
            if rem_w > 8.0 {
                f.fill(&Path::circle(Point::new(w - 3.0 - 2.0 * k, cy), 2.0 * k), t::primary(self.alpha));
            }
        }
        if self.guard {
            let sx = usable * SAFE + GAP + HANDLE_W / 2.0;
            f.fill(&Path::circle(Point::new(sx, cy + TRACK / 2.0 + 4.0), 1.5), t::faint(self.alpha));
        }
        vec![f.into_geometry()]
    }

    fn mouse_interaction(&self, state: &State, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if state.dragging || cursor.is_over(bounds) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

fn rounded(f: &mut Frame, at: Point, size: Size, rl: f32, rr: f32, color: Color) {
    let rl = rl.min(size.height / 2.0).min(size.width / 2.0);
    let rr = rr.min(size.height / 2.0).min(size.width / 2.0);
    let (x, y, w, h) = (at.x, at.y, size.width, size.height);
    let p = Path::new(|b| {
        b.move_to(Point::new(x + rl, y));
        b.line_to(Point::new(x + w - rr, y));
        b.arc_to(Point::new(x + w, y), Point::new(x + w, y + rr), rr);
        b.line_to(Point::new(x + w, y + h - rr));
        b.arc_to(Point::new(x + w, y + h), Point::new(x + w - rr, y + h), rr);
        b.line_to(Point::new(x + rl, y + h));
        b.arc_to(Point::new(x, y + h), Point::new(x, y + h - rl), rl);
        b.line_to(Point::new(x, y + rl));
        b.arc_to(Point::new(x, y), Point::new(x + rl, y), rl);
        b.close();
    });
    f.fill(&p, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 200.0;

    #[test]
    fn the_ear_guard_caps_a_press_and_a_drag_still_reaches_full() {
        let (v, guarded) = press(W, W, 0.2, true);
        assert!(guarded);
        assert!(v <= SAFE + 1e-6, "{v}");
        assert_eq!(drag(W, W, 0.2, v, W, true), v);
        let far = drag(W + usable(W), W, 0.2, v, W, true);
        assert_eq!(far, 1.0);
    }

    #[test]
    fn a_press_on_the_handle_is_not_guarded_and_lands_where_pressed() {
        let value = 0.9;
        let x = handle_x(W, value);
        let (v, guarded) = press(x, W, value, true);
        assert!(!guarded);
        assert!((v - value).abs() < 0.02, "{v}");
    }

    #[test]
    fn without_the_guard_a_press_lands_exactly() {
        let (v, guarded) = press(handle_x(W, 1.0), W, 0.0, false);
        assert!(!guarded);
        assert_eq!(v, 1.0);
        assert_eq!(value_at(0.0, W), 0.0);
    }

    #[test]
    fn a_guarded_press_never_lowers_a_value_already_above_the_cap() {
        let (v, _) = press(0.0, W, 0.95, true);
        assert_eq!(v, 0.0);
        let (v, _) = press(W, W, 0.95, true);
        assert_eq!(v, 0.95);
    }
}
