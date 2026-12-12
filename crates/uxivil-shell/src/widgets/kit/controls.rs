use iced::widget::{button, column, container, mouse_area, row, tooltip, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::View;

use crate::icons;
use crate::layout as l;
use crate::theme as t;

use super::{fitted_in, line, mix};
use super::measure::fit_px;

pub fn ibtn<'a>(glyph: &'a str, msg: Msg, a: f32, warn: bool) -> Element<'a, Msg> {
    ibtn_maybe(glyph, Some(msg), a, warn)
}

pub fn ibtn_maybe<'a>(glyph: &'a str, msg: Option<Msg>, a: f32, warn: bool) -> Element<'a, Msg> {
    ibtn_sized(glyph, l::ICON, l::ICON_BTN, msg, a, warn)
}

pub fn ibtn_sized<'a>(glyph: &'a str, size: f32, side: f32, msg: Option<Msg>, a: f32, warn: bool) -> Element<'a, Msg> {
    let enabled = msg.is_some();
    let fg = if enabled { t::on_surface_variant(a) } else { t::faint(a) };
    let face: Element<'a, Msg> = crate::widgets::Icon::new(glyph, size, fg).capped(size * icons::SCALE).into();
    button(container(face).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::Center))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .style(move |_, s| button::Style {
            background: if enabled && matches!(s, button::Status::Hovered | button::Status::Pressed) { Some(Background::Color(t::wash(0.08 * a))) } else { None },
            text_color: if warn && matches!(s, button::Status::Hovered) { t::error(a) } else { t::on_surface(a) },
            border: Border { radius: (side / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press_maybe(msg)
        .into()
}

pub fn face_btn<'a>(inner: Element<'a, Msg>, side: f32, msg: Msg, a: f32) -> Element<'a, Msg> {
    button(container(inner).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::Center))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .style(move |_, s| button::Style {
            background: matches!(s, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(t::wash(0.08 * a))),
            border: Border { radius: (side / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

pub fn ibtn_tip<'a>(glyph: &'a str, tip: impl Into<String>, msg: Msg, a: f32, warn: bool) -> Element<'a, Msg> {
    with_tip(ibtn(glyph, msg, a, warn), tip, a)
}

pub fn ibtn_tip_sized<'a>(glyph: &'a str, size: f32, side: f32, tip: impl Into<String>, msg: Option<Msg>, a: f32, warn: bool) -> Element<'a, Msg> {
    with_tip(ibtn_sized(glyph, size, side, msg, a, warn), tip, a)
}

pub fn with_tip_when<'a>(show: bool, el: Element<'a, Msg>, tip: impl Into<String>, a: f32) -> Element<'a, Msg> {
    match show {
        true => with_tip(el, tip, a),
        false => el,
    }
}

pub fn with_tip<'a>(el: Element<'a, Msg>, tip: impl Into<String>, a: f32) -> Element<'a, Msg> {
    let label = container(line(tip, l::TEXT_S, t::on_surface(a)).line_height(1.0)).padding([4, 7]).style(move |_| container::Style {
        background: Some(Background::Color(t::surface_container_highest(a))),
        border: Border { radius: 6.0.into(), ..Default::default() },
        ..Default::default()
    });
    tooltip(el, label, tooltip::Position::Bottom).gap(l::TOOLTIP_GAP).into()
}

pub fn chev<'a>(msg: Msg, a: f32) -> Element<'a, Msg> {
    container(ibtn_sized(icons::CHEVRON_RIGHT, l::CHEVRON_ICON, l::CHEVRON_W, Some(msg), a, false))
        .style(move |_| container::Style {
            background: Some(Background::Color(t::wash(0.06 * a))),
            border: Border { radius: (l::CHEVRON_W / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

fn action_pill<'a>(label: String, msg: Msg, a: f32) -> Element<'a, Msg> {
    let face = container(line(label, l::ACTION_TEXT, t::on_surface(a)).line_height(1.0))
        .height(Length::Fixed(l::ACTION_H))
        .padding(Padding { top: 0.0, right: l::ACTION_PAD_H, bottom: 0.0, left: l::ACTION_PAD_H })
        .align_y(Alignment::Center);
    button(face)
        .height(Length::Fixed(l::ACTION_H))
        .padding(0)
        .style(move |_, s| button::Style {
            background: Some(Background::Color(t::wash(if matches!(s, button::Status::Hovered | button::Status::Pressed) { 0.16 * a } else { 0.09 * a }))),
            border: Border { radius: (l::ACTION_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

pub fn reply_row<'a>(m: &'a Model, it: &'a uxivil_core::notify::Notif, a: f32) -> Element<'a, Msg> {
    let reply = it.reply.as_ref().expect("a reply row is only drawn for a replyable notification");
    let draft = m.replying_to(it.id).unwrap_or("");
    let input = super::field(&reply.placeholder, draft, a).id(iced::widget::text_input::Id::new(crate::views::REPLY_ID)).on_input(Msg::NotifReplyInput).on_submit(Msg::NotifReplySubmit);
    let send = action_pill(reply.submit.clone(), Msg::NotifReplySubmit, a);
    container(row![container(input).width(Length::Fill).height(Length::Fixed(l::REPLY_FIELD_H)).align_y(Alignment::Center), send].spacing(l::GAP_XS).align_y(Alignment::Center))
        .padding(Padding { top: l::GAP_S, ..Padding::ZERO })
        .into()
}

pub fn action_row<'a>(actions: Vec<(String, Msg)>, row_w: f32, a: f32) -> Option<Element<'a, Msg>> {
    if actions.is_empty() {
        return None;
    }
    let natural: Vec<f32> = actions.iter().take(l::ACTIONS_MAX).map(|(label, _)| super::text_px(label, l::ACTION_TEXT)).collect();
    let widths = l::action_label_widths(&natural, row_w);
    let mut r = row![].spacing(l::ACTION_GAP).align_y(Alignment::Center);
    for ((label, msg), budget) in actions.into_iter().zip(widths) {
        r = r.push(action_pill(fit_px(&label, budget, l::ACTION_TEXT), msg, a));
    }
    Some(container(r).width(Length::Fixed(row_w)).align_x(Alignment::End).clip(true).into())
}

pub fn pill_button<'a>(inner: Element<'a, Msg>, msg: Option<Msg>, a: f32, active: f32) -> Element<'a, Msg> {
    pill_button_padded(inner, msg, a, active, None, (l::PILL_BTN_PAD, l::PILL_BTN_PAD), 0.0)
}

pub fn tab_button<'a>(inner: Element<'a, Msg>, msg: Msg, a: f32, view: View, m: &Model, pads: (f32, f32)) -> Element<'a, Msg> {
    let el = pill_button_padded(inner, Some(msg), a, m.pill_k(view), Some(m.island.tab_hover_k(view)), pads, 0.0);
    crate::widgets::Hover::new(el, move |over| Msg::HoverTab(view, over)).into()
}

pub fn pill_button_padded<'a>(inner: Element<'a, Msg>, msg: Option<Msg>, a: f32, active: f32, hover_k: Option<f32>, (left, right): (f32, f32), floor: f32) -> Element<'a, Msg> {
    let clickable = msg.is_some();
    let face = container(inner)
        .align_y(Alignment::Center)
        .height(Length::Fixed(l::PILL_BTN_H))
        .padding(Padding { top: 0.0, right, bottom: 0.0, left });
    let pressed: Element<'a, Msg> = match msg.clone() {
        Some(m) => mouse_area(face).on_press(m).into(),
        None => face.into(),
    };
    button(pressed)
        .height(Length::Fixed(l::PILL_BTN_H))
        .padding(0)
        .style(move |_, s| button::Style {
            background: {
                let hover: f32 = match hover_k {
                    Some(k) => 0.07 * k,
                    None if clickable && matches!(s, button::Status::Hovered) => 0.07,
                    None => 0.0,
                };
                let wash = hover.max(0.09 * active).max(floor);
                (wash > 0.0).then(|| Background::Color(t::wash(wash * a)))
            },
            border: Border { radius: (l::PILL_BTN_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press_maybe(msg.map(|_| Msg::Noop))
        .into()
}

pub fn cta<'a>(label: impl Into<String>, msg: Msg, a: f32) -> Element<'a, Msg> {
    cta_busy(label, Some(msg), a)
}

pub fn cta_busy<'a>(label: impl Into<String>, msg: Option<Msg>, a: f32) -> Element<'a, Msg> {
    let busy = msg.is_none();
    let face = container(line(label, l::CONTROL_TEXT, t::on_primary(a)).line_height(1.0)).height(Length::Fixed(l::SEG_H)).padding([0.0, l::PILL_BTN_PAD]).align_y(Alignment::Center);
    button(face)
        .height(Length::Fixed(l::SEG_H))
        .padding(0)
        .style(move |_, s| button::Style {
            background: Some(Background::Color(t::primary(if !busy && matches!(s, button::Status::Hovered | button::Status::Pressed) { a } else { 0.92 * a }))),
            border: Border { radius: (l::SEG_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press_maybe(msg)
        .into()
}

pub fn segmented<'a>(items: Vec<(String, Msg)>, sel: Option<usize>, a: f32) -> Element<'a, Msg> {
    segmented_in(items, sel, None, false, a)
}

pub fn segmented_in<'a>(items: Vec<(String, Msg)>, sel: Option<usize>, cell: Option<f32>, repress: bool, a: f32) -> Element<'a, Msg> {
    let mut r = row![].spacing(l::SEG_GAP).align_y(Alignment::Center);
    for (i, (label, msg)) in items.into_iter().enumerate() {
        let on = sel == Some(i);
        let fg = if on { t::on_surface(a) } else { t::on_surface_variant(a) };
        let text = line(label, l::CONTROL_TEXT, fg).line_height(1.0);
        let face = match cell {
            Some(_) => container(text).width(Length::Fill).height(Length::Fixed(l::SEG_H)).align_x(Alignment::Center).align_y(Alignment::Center),
            None => container(text).align_y(Alignment::Center).height(Length::Fixed(l::SEG_H)).padding([0.0, l::SEG_PAD]),
        };
        let mut face = button(face).height(Length::Fixed(l::SEG_H)).padding(0);
        if let Some(w) = cell {
            face = face.width(Length::Fixed(w));
        }
        r = r.push(
            face
                .style(move |_, s| button::Style {
                    background: {
                        let hover: f32 = if !on && matches!(s, button::Status::Hovered) { 0.06 } else { 0.0 };
                        let wash = hover.max(if on { 0.13 } else { 0.0 });
                        (wash > 0.0).then(|| Background::Color(t::wash(wash * a)))
                    },
                    border: Border { radius: (l::SEG_H / 2.0).into(), ..Default::default() },
                    ..Default::default()
                })
                .on_press_maybe((repress || !on).then_some(msg)),
        );
    }
    r.into()
}

fn step_btn<'a>(glyph: &'a str, msg: Msg, a: f32) -> Element<'a, Msg> {
    let face = container(line(glyph, l::CONTROL_TEXT + 2.0, t::on_surface_variant(a)).line_height(1.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    button(face)
        .width(Length::Fixed(l::STEP_BTN))
        .height(Length::Fixed(l::STEP_BTN))
        .padding(0)
        .style(move |_, s| button::Style {
            background: matches!(s, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(t::wash(0.08 * a))),
            border: Border { radius: (l::STEP_BTN / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

pub fn stepper<'a>(value: String, down: Msg, up: Msg, a: f32) -> Element<'a, Msg> {
    row![
        step_btn("\u{2212}", down, a),
        container(line(value, l::CONTROL_TEXT, t::on_surface(a)).line_height(1.0))
            .width(Length::Fixed(l::STEP_VALUE_W))
            .height(Length::Fixed(l::STEP_BTN))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        step_btn("+", up, a),
    ]
    .width(Length::Fixed(l::STEP_W))
    .align_y(Alignment::Center)
    .into()
}

pub fn tile_fg(on: f32, a: f32) -> Color {
    mix(t::on_surface_variant(a), t::on_primary_container(a), on)
}

#[derive(Debug, Clone, Copy)]
pub struct TileFace {
    pub width: f32,
    pub height: f32,
    pub on: f32,
    pub alpha: f32,
    pub label_w: f32,
    pub label_box: f32,
    pub span: f32,
    pub stacked: bool,
    pub focus: bool,
}

pub fn tile<'a>(face: TileFace, inner: Element<'a, Msg>, label: Option<String>, tip: impl Into<String>, press: Msg, page: Option<Msg>) -> Element<'a, Msg> {
    let TileFace { width, height, on, alpha: a, label_w, label_box, span, stacked, focus } = face;
    let label_alpha = uxivil_model::motion::ramp(span, 0.6, 1.0);
    let body: Element<'a, Msg> = match (label, stacked) {
        (Some(text), true) => {
            column![inner, line(fit_px(&text, width, l::TEXT), l::TEXT, tile_fg(on, a * label_alpha)).line_height(1.0)].spacing(l::PROVIDER_LABEL_GAP).align_x(Alignment::Center).into()
        }
        (Some(text), false) => {
            let label = fitted_in(&text, label_w, label_box, l::TEXT, tile_fg(on, a * label_alpha));
            row![inner, label].spacing(l::GAP_S.min(label_box.max(0.0))).align_y(Alignment::Center).into()
        }
        (None, _) => inner,
    };
    let sq = button(container(body).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::Center))
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .padding(0)
        .style(move |_, s| {
            let hov = focus || matches!(s, button::Status::Hovered | button::Status::Pressed);
            let off = t::wash(if hov { 2.0 * l::QUICK_IDLE_WASH } else { l::QUICK_IDLE_WASH } * a);
            let lit = t::primary_container(if hov { 0.8 } else { 0.65 } * a);
            button::Style {
                background: Some(Background::Color(mix(off, lit, on))),
                border: focus_ring(focus, height / 3.0, a),
                ..Default::default()
            }
        })
        .on_press(press);
    let el = with_tip(sq.into(), tip, a);
    match page {
        Some(p) => mouse_area(el).on_right_press(p).into(),
        None => el,
    }
}

pub fn switch<'a>(k: f32, msg: Msg, a: f32) -> Element<'a, Msg> {
    let inset = (l::TOGGLE_H - l::KNOB) / 2.0;
    let travel = l::TOGGLE_W - l::KNOB - 2.0 * inset;
    let knob = container(Space::new(Length::Fixed(l::KNOB), Length::Fixed(l::KNOB))).style(move |_| container::Style {
        background: Some(Background::Color(mix(t::on_surface_variant(a), t::on_primary(a), k))),
        border: Border { radius: (l::KNOB / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    let track = container(knob)
        .width(Length::Fixed(l::TOGGLE_W))
        .height(Length::Fixed(l::TOGGLE_H))
        .padding(Padding { top: inset, bottom: inset, left: inset + travel * k, right: inset + travel * (1.0 - k) })
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(mix(t::secondary_container(a), t::primary(a), k))),
            border: Border { radius: (l::TOGGLE_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        });
    button(track).padding(Padding { right: l::SWITCH_W - l::TOGGLE_W, ..Padding::ZERO }).style(|_, _| button::Style { background: None, ..Default::default() }).on_press(msg).into()
}

#[derive(Clone, Copy)]
pub struct Shape {
    pub width: Length,
    pub h: f32,
    pub radius: f32,
}

impl Shape {
    pub fn round(width: Length, h: f32) -> Self {
        Shape { width, h, radius: h / 2.0 }
    }

    pub fn soft(width: Length, h: f32) -> Self {
        Shape { width, h, radius: h / 3.0 }
    }

    pub fn row(h: f32) -> Self {
        Shape { width: Length::Fill, h, radius: l::PALETTE_ROW_RADIUS }
    }
}

pub fn slot_outline<'a>(shape: Shape, a: f32) -> Element<'a, Msg> {
    container(Space::new(shape.width, Length::Fixed(shape.h)))
        .style(move |_| container::Style { border: Border { radius: shape.radius.into(), width: 1.0, color: t::outline(a) }, ..Default::default() })
        .into()
}

pub fn focus_ring(focus: bool, radius: f32, a: f32) -> Border {
    Border { radius: radius.into(), width: if focus { l::FOCUS_RING } else { 0.0 }, color: t::primary(0.7 * a) }
}
