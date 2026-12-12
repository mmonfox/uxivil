use iced::widget::{button, column, container, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Size};
use uxivil_model::model::Msg;

use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{fit_px, line, list_row_el, wrap_px};
use crate::widgets::{Float, Hover, Inert, Presence};

pub(super) fn name_width() -> f32 {
    l::APP_CELL - 2.0 * l::APP_NAME_PAD
}

pub(super) fn lines_of(name: &str) -> usize {
    wrap_px(name, name_width(), l::TEXT_S, l::APP_NAME_LINES as usize).len()
}

pub(super) fn clipped(name: &str) -> bool {
    fit_px(name, name_width(), l::TEXT_S) != name
}

fn face<'a>(icon: Element<'a, Msg>, name: &str, selected: f32, expanded: bool, a: f32) -> Element<'a, Msg> {
    let name_line = |part: String| line(part, l::TEXT_S, t::on_surface(a)).line_height(iced::Pixels(l::APP_LINE));
    let mut text = column![].align_x(Alignment::Center);
    if expanded {
        for part in wrap_px(name, name_width(), l::TEXT_S, l::APP_NAME_LINES as usize) {
            text = text.push(name_line(part));
        }
    } else {
        text = text.push(name_line(fit_px(name, name_width(), l::TEXT_S)));
    }
    let body = column![icon, text].spacing(l::APP_NAME_GAP).align_x(Alignment::Center);
    container(body)
        .width(Length::Fixed(l::APP_CELL))
        .height(if expanded { Length::Shrink } else { Length::Fixed(l::APP_CELL) })
        .padding([l::APP_CELL_PAD, l::APP_NAME_PAD])
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(cell_bg(selected, a))),
            border: Border { radius: l::APP_CELL_RADIUS.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

pub(super) fn rises(slot: usize, count: usize, cols: usize) -> bool {
    slot >= cols && slot / cols == count.saturating_sub(1) / cols
}

pub(super) fn covered(names: &[&str], hovered: Option<usize>, cols: usize) -> Option<usize> {
    let spills = |s: &usize| names.get(*s).is_some_and(|name| clipped(name) && lines_of(name) >= 3);
    hovered.filter(spills).map(|s| if rises(s, names.len(), cols) { s - cols } else { s + cols })
}

pub(super) fn risen(height: f32, rise: bool) -> f32 {
    if rise { (l::APP_CELL - height).min(0.0) } else { 0.0 }
}

pub(super) struct Touch<'a> {
    press: Msg,
    hover: Option<Box<dyn Fn(bool) -> Msg + 'a>>,
}

impl<'a> Touch<'a> {
    pub(super) fn new(press: Msg, hover: impl Fn(bool) -> Msg + 'a) -> Self {
        Touch { press, hover: Some(Box::new(hover)) }
    }

    pub(super) fn inert() -> Self {
        Touch { press: Msg::Noop, hover: None }
    }
}

pub(super) fn cell<'a>(
    icon: impl Fn(f32) -> Element<'a, Msg> + 'a,
    name: &'a str,
    selected: f32,
    touch: Touch<'a>,
    expand: bool,
    rise: bool,
    covered: bool,
    a: f32,
) -> Element<'a, Msg> {
    let a = if covered { a * l::APP_COVERED_DIM } else { a };
    let base_a = if expand { 0.0 } else { a };
    let btn = button(face(icon(base_a), name, selected, false, base_a))
        .padding(0)
        .style(|_, _| button::Style::default())
        .on_press(touch.press);
    let square = Size::new(l::APP_CELL, l::APP_CELL);
    let resting = Presence::window(btn, square, square);
    let Some(toggle) = touch.hover else {
        return Inert::new(resting, true).into();
    };
    let grown: Element<'a, Msg> = match expand {
        true => face(icon(a), name, selected, true, a),
        false => Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into(),
    };
    Float::new(Hover::new(resting, toggle), grown, expand).rise(rise).into()
}

pub(super) fn row_name_width() -> f32 {
    l::CONTENT_W - l::APPS_ROW_H - 2.0 * l::ROW_PAD_H
}

pub(super) fn row<'a>(icon: Element<'a, Msg>, name: &'a str, selected: f32, touch: Touch<'a>, a: f32) -> Element<'a, Msg> {
    let lead = container(icon).width(Length::Fixed(l::APPS_ROW_H)).height(Length::Fixed(l::APPS_ROW_H)).align_x(Alignment::Center).align_y(Alignment::Center);
    let title = line(fit_px(name, row_name_width(), l::TEXT), l::TEXT, t::on_surface(a)).line_height(1.0);
    let tail = Space::new(Length::Fixed(0.0), Length::Fixed(l::APPS_ROW_H));
    let body = list_row_el(lead.into(), title.into(), tail.into(), l::APPS_ROW_H, Some(touch.press), selected > 0.5, a);
    match touch.hover {
        Some(toggle) => Hover::new(body, toggle).into(),
        None => Inert::new(body, true).into(),
    }
}

pub(super) fn cell_bg(selected: f32, a: f32) -> Color {
    t::wash(0.10 * a * selected.clamp(0.0, 1.0))
}

pub(super) fn hover_bg(a: f32) -> Color {
    t::wash(0.06 * a)
}

pub(super) fn face_height(lines: usize) -> f32 {
    2.0 * l::APP_CELL_PAD + l::APP_ICON + l::APP_NAME_GAP + lines as f32 * l::APP_LINE
}

pub(super) fn highlight<'a>(x: f32, y: f32, below: f32, height: f32, inset: f32, a: f32) -> Element<'a, Msg> {
    let (left, top) = l::cell_xy(x, y);
    let top = top + below;
    let wash = container(Space::new(Length::Fixed(l::APP_CELL), Length::Fixed(height.round()))).style(move |_| container::Style {
        background: Some(Background::Color(hover_bg(a))),
        border: Border { radius: l::APP_CELL_RADIUS.into(), ..Default::default() },
        ..Default::default()
    });
    container(wash)
        .padding(Padding { top, left: inset + left, ..Padding::ZERO })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG_NAME: &str = "a extremely long file name that certainly wraps across several lines of text";
    const SHORT_NAME: &str = "notes.md";

    #[test]
    fn a_cell_whose_expanded_name_reaches_three_lines_dims_the_cell_below_it() {
        assert!(lines_of(LONG_NAME) >= 3, "the fixture name must actually wrap this far");
        let names = [SHORT_NAME, LONG_NAME, SHORT_NAME, SHORT_NAME, SHORT_NAME];
        let refs: Vec<&str> = names.to_vec();
        assert_eq!(covered(&refs, Some(1), 4), Some(5), "the cell one row down, same column, is covered");
    }

    #[test]
    fn a_long_name_on_the_last_row_dims_the_cell_above_it_and_a_lone_row_has_none_to_dim() {
        let names = [SHORT_NAME, SHORT_NAME, SHORT_NAME, SHORT_NAME, SHORT_NAME, LONG_NAME];
        assert_eq!(covered(&names, Some(5), 4), Some(1), "the last row grows up, over the cell one row up in the same column");
        assert!(rises(5, names.len(), 4) && !rises(1, names.len(), 4), "only the last row rises");
        assert!(!rises(2, 3, 4), "a single row has no row above to grow into");
    }

    #[test]
    fn a_grown_face_is_exactly_as_tall_as_the_wash_behind_it_at_every_line_count() {
        let mut canvas = crate::sim::render::Canvas::new(1, 1, 1.0);
        let limits = iced::advanced::layout::Limits::new(iced::Size::ZERO, iced::Size::new(l::APP_CELL, f32::INFINITY));
        let mut counts = Vec::new();
        for name in [SHORT_NAME, "App 17 Launcher", "App 17 Prism Launcher", LONG_NAME] {
            let icon: Element<'_, Msg> = Space::new(Length::Fixed(l::APP_ICON), Length::Fixed(l::APP_ICON)).into();
            let grown = face(icon, name, 0.0, true, 1.0);
            let mut tree = iced::advanced::widget::Tree::new(grown.as_widget());
            let height = grown.as_widget().layout(&mut tree, canvas.renderer(), &limits).size().height;
            assert_eq!(height, face_height(lines_of(name)), "{name}: the face is laid out at a different height than the wash drawn behind it");
            counts.push(lines_of(name));
        }
        assert_eq!(counts, (1..=l::APP_NAME_LINES as usize).collect::<Vec<_>>(), "every line count a name can grow to is checked");
    }

    #[test]
    fn a_short_name_never_covers_the_cell_below_it() {
        let refs = [SHORT_NAME, SHORT_NAME];
        assert_eq!(covered(&refs, Some(0), 4), None, "a name that fits in one or two lines never reaches the row below");
    }

    #[test]
    fn nothing_is_covered_while_nothing_is_hovered() {
        let refs = [LONG_NAME, SHORT_NAME];
        assert_eq!(covered(&refs, None, 4), None);
    }
}
