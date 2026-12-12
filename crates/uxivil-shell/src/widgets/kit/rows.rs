use iced::widget::{button, column, container, row, stack, text, text_input, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_model::model::Msg;
use uxivil_model::motion::lerp;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::{Axis, DragArea, Slide, Transition};

use super::{fit_px, icon, line};
use super::controls::ibtn;

pub fn padded<'a>(el: Element<'a, Msg>) -> Element<'a, Msg> {
    container(el).padding([0.0, l::PAD]).into()
}

pub fn header<'a>(title: &'a str, page: uxivil_model::nav::Page, right: Vec<Element<'a, Msg>>, a: f32) -> Element<'a, Msg> {
    let mut r = row![].spacing(l::GAP_XS).align_y(Alignment::Center).height(Length::Fixed(l::HEADER_H));
    if page.parent().is_some() {
        r = r.push(ibtn(icons::BACK, Msg::Back, a, false));
    } else {
        r = r.push(Space::new(Length::Fixed(l::GAP_S), Length::Fixed(0.0)));
    }
    r = r.push(line(title, l::TEXT, t::on_surface(a)).line_height(1.0));
    r = r.push(Space::new(Length::Fill, Length::Fixed(0.0)));
    for e in right {
        r = r.push(e);
    }
    padded(r.into())
}

pub fn section<'a>(label: &str, a: f32) -> Element<'a, Msg> {
    section_at(label, l::LIST_PAD, a)
}

pub fn section_air<'a>(label: &str, inset: f32, top: f32, a: f32) -> Element<'a, Msg> {
    section_face(label, inset, top, a)
}

pub fn section_at<'a>(label: &str, inset: f32, a: f32) -> Element<'a, Msg> {
    section_face(label, inset, l::GAP_S, a)
}

fn section_face<'a>(label: &str, inset: f32, top: f32, a: f32) -> Element<'a, Msg> {
    container(line(label.to_uppercase(), l::TEXT_XS, t::dim(a)).line_height(1.0))
        .padding(Padding { top, right: inset, bottom: l::SECTION_PAD_BOTTOM, left: inset })
        .into()
}

pub fn empty<'a>(glyph: &'a str, title: &'a str, a: f32) -> Element<'a, Msg> {
    container(
        column![
            container(icon(glyph, l::ICON_EMPTY, t::faint(a))).padding(Padding { bottom: l::EMPTY_GAP * 2.0, ..Padding::ZERO }),
            line(title, l::TEXT, t::on_surface_variant(a)).line_height(1.0),
        ]
        .spacing(l::EMPTY_GAP)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([l::EMPTY_PAD_V, l::LIST_PAD])
    .align_x(Alignment::Center)
    .into()
}

pub fn empty_line<'a>(title: &str, a: f32) -> Element<'a, Msg> {
    container(line(title.to_string(), l::TEXT_S, t::dim(a)).line_height(1.2)).height(Length::Fixed(l::EMPTY_LINE_H)).into()
}

pub fn search_row<'a>(placeholder: &'a str, value: &str, id: &'static str, on_input: fn(String) -> Msg, on_submit: Option<Msg>, a: f32) -> Element<'a, Msg> {
    let mut input = field(placeholder, value, a).id(text_input::Id::new(id)).on_input(on_input);
    if let Some(msg) = on_submit {
        input = input.on_submit(msg);
    }
    let lead = container(super::icon(crate::icons::SEARCH, l::ICON, t::dim(a))).width(Length::Fixed(l::ICON_BTN)).height(Length::Fixed(l::HEADER_H)).align_x(Alignment::Center).align_y(Alignment::Center);
    container(iced::widget::row![lead, container(input).width(Length::Fill).height(Length::Fixed(l::HEADER_H)).align_y(Alignment::Center)].spacing(l::GAP_XS).align_y(Alignment::Center))
        .padding(Padding { bottom: l::SEARCH_ROW_H - l::HEADER_H, left: l::PAD, right: l::PAD, ..Padding::ZERO })
        .height(Length::Fixed(l::SEARCH_ROW_H))
        .into()
}

pub fn field<'a, M: Clone + 'a>(placeholder: &str, value: &str, a: f32) -> iced::widget::TextInput<'a, M> {
    text_input(placeholder, value).padding([l::ROW_PAD_V + l::GAP_XS, l::ROW_PAD_H]).size(l::TEXT).style(move |_, _| text_input::Style {
        background: Background::Color(t::surface(0.35 * a)),
        border: Border { radius: l::FIELD_RADIUS.into(), width: 1.0, color: t::outline(a) },
        icon: t::on_surface_variant(a),
        placeholder: t::dim(a),
        value: t::on_surface(a),
        selection: t::primary_container(a),
    })
}

pub fn letter<'a>(name: &str, side: f32, on: bool, a: f32) -> Element<'a, Msg> {
    let ch: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let (bg, fg) = if on { (t::primary(a), t::on_primary(a)) } else { (t::surface_container_highest(a), t::on_surface_variant(a)) };
    container(text(ch).size(l::letter_text(side)).color(fg).line_height(1.0))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style { background: Some(Background::Color(bg)), border: Border { radius: (side / 3.0).into(), ..Default::default() }, ..Default::default() })
        .into()
}

const ROW_GAP_H: f32 = 10.0;
const ROW_LIFT: f32 = 1.04;

fn row_face<'a>(content: Element<'a, Msg>, height: Option<f32>, msg: Option<Msg>, selected: bool, a: f32) -> Element<'a, Msg> {
    let clickable = msg.is_some();
    let mut inner = container(content).align_y(Alignment::Center);
    if let Some(h) = height {
        inner = inner.height(Length::Fixed(h));
    }
    let face = button(inner)
        .width(Length::Fill)
        .padding([l::ROW_PAD_V, l::ROW_PAD_H])
        .style(move |_, s| button::Style {
            background: if selected {
                Some(Background::Color(t::wash(0.09 * a)))
            } else if clickable && matches!(s, button::Status::Hovered) {
                Some(Background::Color(t::wash(0.06 * a)))
            } else {
                None
            },
            border: Border { radius: 10.0.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press_maybe(msg);
    padded(face.into())
}

pub fn text_px_beside(lead: f32, tail: f32) -> f32 {
    (l::PANEL_W - 2.0 * l::LIST_PAD - lead - tail).max(0.0)
}

pub struct Row<'a> {
    pub lead: Element<'a, Msg>,
    pub lead_w: f32,
    pub tail: Element<'a, Msg>,
    pub tail_w: f32,
    pub height: Option<f32>,
    pub press: Option<Msg>,
    pub selected: bool,
}

impl<'a> Row<'a> {
    pub fn new(lead: Element<'a, Msg>, lead_w: f32) -> Self {
        Self { lead, lead_w, tail: Space::new(0, 0).into(), tail_w: 0.0, height: None, press: None, selected: false }
    }

    pub fn tail(mut self, w: f32, el: Element<'a, Msg>) -> Self {
        self.tail_w = w;
        self.tail = el;
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn press(mut self, msg: Option<Msg>) -> Self {
        self.press = msg;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
}

pub fn list_row<'a>(r: Row<'a>, title: &str, sub: &str, a: f32) -> Element<'a, Msg> {
    let px = text_px_beside(r.lead_w + ROW_GAP_H, r.tail_w + ROW_GAP_H);
    let mut txt = column![line(fit_px(title, px, l::TEXT), l::TEXT, t::on_surface(a))].spacing(1);
    if !sub.is_empty() {
        txt = txt.push(line(fit_px(sub, px, l::TEXT_S), l::TEXT_S, t::on_surface_variant(a)));
    }
    let lead = container(r.lead).width(Length::Fixed(r.lead_w)).align_y(Alignment::Center);
    let tail = container(r.tail).width(Length::Fixed(r.tail_w)).align_x(Alignment::End).align_y(Alignment::Center);
    let content = row![lead, container(txt).width(Length::Fill).clip(true), tail].spacing(ROW_GAP_H).align_y(Alignment::Center);
    row_face(content.into(), r.height, r.press, r.selected, a)
}

pub struct DragRow<'a> {
    pub y: f32,
    pub held: bool,
    pub el: Element<'a, Msg>,
}

pub fn drag_rows<'a>(mut rows: Vec<DragRow<'a>>, row_h: f32, lift: f32, grab: impl Fn(f32) -> Msg + 'a, cursor: impl Fn(f32) -> Msg + 'a, drop: Msg) -> Element<'a, Msg> {
    let pitch = row_h + l::ROW_GAP;
    let tall = (pitch * rows.len() as f32 - l::ROW_GAP).max(0.0);
    let mut layers: Vec<Element<'a, Msg>> = vec![Space::new(Length::Fill, Length::Fixed(tall)).into()];
    rows.sort_by_key(|r| r.held);
    for r in rows {
        let body: Element<'a, Msg> = if r.held { Transition::new(None, r.el, 1.0, 0.0, 0.0).lift(lerp(1.0, ROW_LIFT, lift)).into() } else { r.el };
        layers.push(container(body).padding(Padding { top: (r.y * pitch).round(), ..Padding::ZERO }).into());
    }
    DragArea::new(stack(layers).width(Length::Fill), move |p| grab(p.y / pitch), move |p| cursor(p.y / pitch), drop).into()
}

pub fn list_row_el<'a>(lead: Element<'a, Msg>, title: Element<'a, Msg>, tail: Element<'a, Msg>, height: f32, msg: Option<Msg>, selected: bool, a: f32) -> Element<'a, Msg> {
    let content = row![lead, container(title).width(Length::Fill).clip(true), tail].align_y(Alignment::Center);
    row_face(content.into(), Some(height), msg, selected, a)
}

pub fn radio_row<'a>(tail: Element<'a, Msg>, name: &str, on: bool, msg: Msg, a: f32) -> Element<'a, Msg> {
    let (title, sub) = match name.split_once(" · ") {
        Some((t, s)) => (t.to_string(), s.to_string()),
        None => (name.to_string(), String::new()),
    };
    list_row(
        Row::new(icon(if on { icons::RADIO_ON } else { icons::RADIO_OFF }, l::ICON, if on { t::primary(a) } else { t::on_surface_variant(a) }), l::ICON)
            .tail(l::ICON, tail)
            .press((!on).then_some(msg)),
        &title,
        &sub,
        a,
    )
}

pub fn swipeable<'a>(el: Element<'a, Msg>, dx: f32, start: impl Fn(f32) -> Msg + 'a, moved: impl Fn(f32) -> Msg + 'a, end: Msg) -> Element<'a, Msg> {
    DragArea::new(Slide::new(el, dx), move |p| start(p.x), move |p| moved(p.x), end).axis(Axis::Horizontal).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_gives_its_text_exactly_the_width_its_ends_leave_over() {
        let px = text_px_beside(l::ICON + ROW_GAP_H, l::TOGGLE_W + ROW_GAP_H);
        assert!(px > 180.0, "a plain row still has room for a name: {px}");
        assert_eq!(px + 2.0 * l::LIST_PAD + l::ICON + ROW_GAP_H + l::TOGGLE_W + ROW_GAP_H, l::PANEL_W);
        let crowded = text_px_beside(l::ICON + ROW_GAP_H, l::TOGGLE_W + 3.0 * l::ICON_BTN_S + ROW_GAP_H);
        assert!(crowded < px, "a row whose tail carries more controls fits its text into what is left, it does not wrap");
        assert_eq!(text_px_beside(l::PANEL_W, l::PANEL_W), 0.0, "ends wider than the card leave no text, never a negative width");
    }
}

