use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Program, Stroke};
use iced::{Color, Element, Length, Point, Radians, Rectangle, Renderer, Theme};

use crate::layout as l;
use crate::theme as t;

pub fn fraction_at(x: f32, y: f32, side: f32) -> f32 {
    let c = side / 2.0;
    let (dx, dy) = (x - c, y - c);
    if dx == 0.0 && dy == 0.0 {
        return 0.0;
    }
    let turns = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0);
    turns.clamp(0.0, 1.0)
}

pub struct Ring<M> {
    value: f32,
    alpha: f32,
    side: f32,
    color: Color,
    seek: Option<Seek<M>>,
}

struct Seek<M> {
    press: Box<dyn Fn(f32) -> M>,
    drag: Box<dyn Fn(f32) -> M>,
    release: Box<dyn Fn(f32) -> M>,
}

#[derive(Default)]
pub struct State {
    dragging: bool,
}

impl<M: Clone> Ring<M> {
    pub fn new(value: f32, alpha: f32, side: f32) -> Self {
        Self { value, alpha, side, color: t::primary(alpha), seek: None }
    }

    pub fn seek(mut self, press: impl Fn(f32) -> M + 'static, drag: impl Fn(f32) -> M + 'static, release: impl Fn(f32) -> M + 'static) -> Self {
        self.seek = Some(Seek { press: Box::new(press), drag: Box::new(drag), release: Box::new(release) });
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn view(self) -> Element<'static, M>
    where
        M: 'static,
    {
        let side = self.side;
        Canvas::new(self).width(Length::Fixed(side)).height(Length::Fixed(side)).into()
    }
}

impl<M: Clone> Program<M> for Ring<M> {
    type State = State;

    fn update(&self, state: &mut State, event: canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> (canvas::event::Status, Option<M>) {
        use canvas::event::Status;
        use iced::mouse::{Button, Event as ME};
        let Some(seek) = &self.seek else { return (Status::Ignored, None) };
        match event {
            canvas::Event::Mouse(ME::ButtonPressed(Button::Left)) => {
                if let Some(p) = cursor.position_in(bounds) {
                    state.dragging = true;
                    return (Status::Captured, Some((seek.press)(fraction_at(p.x, p.y, self.side))));
                }
            }
            canvas::Event::Mouse(ME::CursorMoved { .. }) if state.dragging => {
                let Some(p) = cursor.position() else { return (Status::Captured, None) };
                return (Status::Captured, Some((seek.drag)(fraction_at(p.x - bounds.x, p.y - bounds.y, self.side))));
            }
            canvas::Event::Mouse(ME::ButtonReleased(Button::Left)) if state.dragging => {
                state.dragging = false;
                let v = cursor.position().map(|p| fraction_at(p.x - bounds.x, p.y - bounds.y, self.side)).unwrap_or(self.value);
                return (Status::Captured, Some((seek.release)(v)));
            }
            _ => {}
        }
        (Status::Ignored, None)
    }

    fn draw(&self, _state: &State, renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let centre = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) - l::MEDIA_RING_W) / 2.0;
        if radius <= 0.0 {
            return vec![f.into_geometry()];
        }
        let stroke = |color| Stroke { width: l::MEDIA_RING_W, ..Stroke::default() }.with_color(color);
        f.stroke(&Path::circle(centre, radius), stroke(t::wash(l::QUICK_IDLE_WASH * self.alpha)));
        let turn = self.value.clamp(0.0, 1.0);
        if turn > 0.0 {
            let start = Radians(-std::f32::consts::FRAC_PI_2);
            let arc = Path::new(|p| p.arc(canvas::path::Arc { center: centre, radius, start_angle: start, end_angle: start + Radians(turn * std::f32::consts::TAU) }));
            f.stroke(&arc, stroke(self.color));
        }
        vec![f.into_geometry()]
    }

    fn mouse_interaction(&self, state: &State, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if self.seek.is_some() && (state.dragging || cursor.is_over(bounds)) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_on_the_ring_is_the_turn_it_has_made_from_the_top() {
        let side = 32.0;
        assert_eq!(fraction_at(16.0, 0.0, side), 0.0, "straight up is the start of the track");
        assert!((fraction_at(32.0, 16.0, side) - 0.25).abs() < 1e-5, "a quarter turn is a quarter of the track");
        assert!((fraction_at(16.0, 32.0, side) - 0.5).abs() < 1e-5);
        assert!((fraction_at(0.0, 16.0, side) - 0.75).abs() < 1e-5);
        assert_eq!(fraction_at(16.0, 16.0, side), 0.0, "the centre is not a position on the track");
    }
}
