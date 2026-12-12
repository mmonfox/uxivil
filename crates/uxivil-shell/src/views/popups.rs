use iced::widget::{button, column, container, image, row, Column, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};
use uxivil_core::notify::Notif;
use uxivil_model::model::{Model, Msg, POPUP_FLY_PX};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{action_row, content_alpha, fit_px, icon, line, reply_row, swipeable, Pictures};
use crate::views::{aired, Spaced};
use crate::widgets::Hover;

pub fn stack(m: &Model) -> Element<'_, Msg> {
    let mut rows: Vec<(f32, Element<'_, Msg>)> = Vec::new();
    for (item, k, dx) in m.popups() {
        let id = item.id;
        let ka = content_alpha(k) * l::swipe_alpha(dx);
        let shown = plated(crate::widgets::unroll(one(m, item, dx, ka), k, k > 0.0, m.settings.cfg.at_bottom()), popup_h(m, item) * k, ka);
        rows.push((k, swipeable(shown, dx, move |x| Msg::PopupDragStart(id, x), Msg::PopupDragMove, Msg::PopupDragEnd)));
    }
    let more = m.popups_more();
    if more > 0 {
        rows.push((1.0, container(waiting(more)).width(Length::Fixed(l::PANEL_W)).align_x(Alignment::Center).into()));
    }
    let mut list = Spaced::new(l::POPUP_GAP);
    for (k, row) in docked(m, rows) {
        let air = list.air() * k;
        list = list.push(k, aired(air, row));
    }
    container(list).width(Length::Fixed(l::PANEL_W)).into()
}

fn docked<T>(m: &Model, mut rows: Vec<T>) -> Vec<T> {
    if m.settings.cfg.at_bottom() {
        rows.reverse();
    }
    rows
}

fn waiting<'a>(n: usize) -> Element<'a, Msg> {
    container(line(format!("{n} more"), l::TEXT_XS, t::dim(1.0)).line_height(1.0))
        .padding([l::POPUP_MORE_PAD_V, l::GAP_S])
        .style(|_| container::Style {
            background: Some(Background::Color(t::surface_container_high(0.7))),
            border: Border { radius: (l::TEXT_XS).into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

thread_local! {
    static ART: Pictures<u32> = Pictures::default();
}

pub fn handle(it: &Notif) -> Option<image::Handle> {
    let art = it.icon.as_ref()?;
    Some(ART.with(|p| p.handle(&it.id, art)))
}

pub fn forget(alive: &[u32]) {
    ART.with(|p| p.keep(|id| alive.contains(id)));
}

fn face<'a>(it: &Notif, a: f32) -> Element<'a, Msg> {
    let inner: Element<'a, Msg> = match handle(it) {
        Some(h) => image(h).width(Length::Fixed(l::POPUP_ICON)).height(Length::Fixed(l::POPUP_ICON)).opacity(a).into(),
        None => icon(if it.urgent { icons::ALERT } else { icons::MESSAGE }, l::POPUP_ICON, if it.urgent { t::error(a) } else { t::on_surface_variant(a) }),
    };
    container(inner).width(Length::Fixed(l::POPUP_ICON)).height(Length::Fixed(l::POPUP_ICON)).align_x(Alignment::Center).align_y(Alignment::Center).into()
}

fn one<'a>(m: &'a Model, it: &'a Notif, dx: f32, a: f32) -> Element<'a, Msg> {
    let id = it.id;
    let fade = (1.0 - (dx.abs() / POPUP_FLY_PX).clamp(0.0, 1.0)) * a;
    let ink = fade * fade;
    let head = row![
        line(fit_px(&it.app, l::POPUP_APP_W, l::TEXT_XS), l::TEXT_XS, if it.urgent { t::error(ink) } else { t::dim(ink) }).line_height(1.0),
        Space::new(Length::Fill, Length::Fixed(0.0)),
        line(it.age(), l::TEXT_XS, t::dim(ink)).line_height(1.0),
    ]
    .align_y(Alignment::Center);
    let mut text: Column<'a, Msg> = column![head, line(fit_px(&it.summary, l::POPUP_TEXT_W, l::TEXT), l::TEXT, t::on_surface(ink)).line_height(1.2)].spacing(l::POPUP_LINE_GAP);
    if !it.body.is_empty() {
        let body = it.body.replace('\n', " ");
        text = text.push(line(fit_px(&body, l::POPUP_TEXT_W, l::TEXT_S), l::TEXT_S, t::on_surface_variant(ink)).line_height(1.2));
    }
    let body: Element<'a, Msg> = row![face(it, ink), container(text).width(Length::Fill)].spacing(l::GAP_S).align_y(Alignment::Start).into();
    let reply = super::presence(m, Key::NotifReply(id), false, ink, |ra| reply_row(m, it, ra));
    let inner: Column<'a, Msg> = match action_row(super::notif::pills(m, it), l::POPUP_ACTION_ROW_W, ink) {
        Some(actions) => {
            let pill_row = container(actions).height(Length::Fixed(l::POPUP_ACTION_ROW_H)).align_y(Alignment::Center);
            column![body, column![pill_row, reply]].spacing(l::GAP_S)
        }
        None => column![column![body, reply]],
    };
    let card = button(container(inner).padding(l::POPUP_PAD).width(Length::Fixed(l::PANEL_W)).height(Length::Fixed(popup_h(m, it))))
        .padding(0)
        .style(move |_, s| button::Style {
            background: matches!(s, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(t::surface_container_highest(0.9 * fade))),
            border: Border { radius: l::POPUP_RADIUS.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(Msg::PopupActivate(id));
    let _ = m;
    Hover::new(card, move |over| Msg::PopupHover(id, over)).into()
}

fn popup_h(m: &Model, it: &Notif) -> f32 {
    l::popup_h(!it.body.is_empty(), !super::notif::pills(m, it).is_empty(), m.presences.k(Key::NotifReply(it.id)))
}

pub fn band_h(m: &Model) -> f32 {
    let mut rows: Vec<(f32, f32)> = m.popups().into_iter().map(|(item, k, _)| (k, popup_h(m, item))).collect();
    if m.popups_more() > 0 {
        rows.push((1.0, l::TEXT_XS + 2.0 * l::POPUP_MORE_PAD_V));
    }
    super::billed(l::POPUP_GAP, docked(m, rows))
}

fn plated<'a>(body: Element<'a, Msg>, h: f32, a: f32) -> Element<'a, Msg> {
    let radius = l::radius_in(l::POPUP_RADIUS, l::PANEL_W, h);
    container(body)
        .width(Length::Fixed(l::PANEL_W))
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(t::surface_container_high(0.84 * a))),
            border: Border { radius: radius.into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.18 * a), offset: Vector::new(0.0, 4.0), blur_radius: 14.0 },
            ..Default::default()
        })
        .into()
}
