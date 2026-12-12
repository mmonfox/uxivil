use iced::widget::{button, column, container, row, Space};

use crate::widgets::Hover;
use iced::{Alignment, Background, Border, Color, Element, Length};
use uxivil_core::color;
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::views::{presence, Spaced};
use crate::widgets::kit::{empty, header, ibtn_tip, icon, line, list_row, padded, section_at, with_tip, Row};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let right = vec![ibtn_tip(icons::EYEDROPPER, "Pick from screen", Msg::PickColor, a, false)];
    Spaced::new(l::HEADER_GAP)
        .row(header("Color", Page::Color, right, a))
        .present(m, Key::ColorEmpty, a, |k| empty(icons::EYEDROPPER, "No colors yet", k))
        .present(m, Key::ColorBody, a, |k| body(m, k))
        .into()
}

fn body(m: &Model, a: f32) -> Element<'_, Msg> {
    let Some(hex) = m.color.recents.first() else {
        return Space::new(Length::Fill, Length::Fixed(0.0)).into();
    };
    let mut list = column![].spacing(l::GAP_XS);
    for (i, (label, value)) in [("HEX", hex.clone()), ("RGB", color::rgb_string(hex)), ("HSL", color::hsl_string(hex))].into_iter().enumerate() {
        let hint = presence(m, Key::CopyHint(i), true, a, |k| icon(icons::COPY, l::COPY_ICON, t::faint(k)));
        let r = list_row(
            Row::new(container(line(label, l::TEXT_XS, t::dim(a)).line_height(1.0)).into(), l::VALUE_LEAD_W)
                .tail(l::COPY_ICON, container(hint).height(Length::Fixed(l::COPY_ICON)).align_y(Alignment::Center).into())
                .press(Some(Msg::CopyColor(hex.clone(), value.clone()))),
            &value,
            "",
            a,
        );
        list = list.push(Hover::new(r, move |over| Msg::HoverColor(i, over)));
    }
    Spaced::new(l::HEADER_GAP)
        .row(padded(swatch(hex, a)))
        .row(list)
        .present(m, Key::ColorRecent, a, |k| {
            let mut r = row![].spacing(l::RECENT_GAP);
            for c in m.color.recents.iter().skip(1).take(l::RECENT_MAX) {
                r = r.push(recent_swatch(c, k));
            }
            column![section_at("Recent", l::PAD, k), padded(r.into())].into()
        })
        .into()
}

fn swatch<'a>(hex: &str, a: f32) -> Element<'a, Msg> {
    let (r, g, b) = color::rgb(hex);
    let fg = if color::is_dark(hex) { t::on_surface(a) } else { t::surface(a) };
    container(line(hex.to_string(), l::TEXT, fg).line_height(1.0))
        .width(Length::Fill)
        .height(Length::Fixed(l::SWATCH_H))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(r, g, b, a))),
            border: Border { radius: l::SWATCH_RADIUS.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

fn recent_swatch<'a>(hex: &str, a: f32) -> Element<'a, Msg> {
    let (r, g, b) = color::rgb(hex);
    let dot = button(Space::new(Length::Fixed(l::RECENT_SWATCH), Length::Fixed(l::RECENT_SWATCH)))
        .padding(0)
        .style(move |_, s| button::Style {
            background: Some(Background::Color(Color::from_rgba8(r, g, b, a))),
            border: Border { radius: l::RECENT_RADIUS.into(), width: if matches!(s, button::Status::Hovered) { 2.0 } else { 0.0 }, color: t::on_surface(a) },
            ..Default::default()
        })
        .on_press(Msg::CopyColor(hex.to_string(), hex.to_string()));
    with_tip(dot.into(), hex.to_string(), a)
}
