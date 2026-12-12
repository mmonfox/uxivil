
use iced::advanced::layout;
use iced::Size;

pub fn natural_limits(width: f32) -> layout::Limits {
    layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY))
}

pub fn clipped(bounds: iced::Rectangle, viewport: &iced::Rectangle) -> Option<iced::Rectangle> {
    bounds.intersection(viewport).filter(|r| r.width > 0.0 && r.height > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Rectangle;

    const OUTER: Rectangle = Rectangle { x: 0.0, y: 0.0, width: 300.0, height: 400.0 };

    #[test]
    fn a_child_clip_never_reaches_past_the_clip_it_was_handed() {
        let inside = Rectangle { x: 10.0, y: 10.0, width: 100.0, height: 100.0 };
        assert_eq!(clipped(inside, &OUTER), Some(inside));
        let hanging = Rectangle { x: 10.0, y: 350.0, width: 100.0, height: 100.0 };
        let cut = clipped(hanging, &OUTER).expect("overlap");
        assert_eq!(cut.height, 50.0);
        assert!(cut.y + cut.height <= OUTER.y + OUTER.height);
    }

    #[test]
    fn nothing_is_drawn_when_a_child_sits_outside_its_clip() {
        let away = Rectangle { x: 10.0, y: 900.0, width: 100.0, height: 100.0 };
        assert_eq!(clipped(away, &OUTER), None);
        let empty = Rectangle { x: 10.0, y: 400.0, width: 100.0, height: 0.0 };
        assert_eq!(clipped(empty, &OUTER), None);
    }
}
