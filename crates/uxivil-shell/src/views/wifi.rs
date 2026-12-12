use crate::widgets::Hover;
use iced::widget::{column, container, mouse_area, row, text_input, Column, Space};
use iced::{Alignment, Element, Length};
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg, PwPrompt};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::views::{presence, Spaced, PASSWORD_ID};
use crate::widgets::kit::{field, listing, empty, cta_busy, ibtn_tip, icon, line, list_row, switch, Row};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let n = &m.net;
    let right = vec![ibtn_tip(icons::REFRESH, "Rescan", Msg::Rescan, a, false), switch(m.radios.sw_wifi.k(), Msg::SetWifi(!n.wifi_enabled), a)];
    let mut body = Spaced::new(l::ROW_GAP);
    body = body.present(m, Key::WifiUnavailable, a, |k| empty(icons::ALERT, "NetworkManager is not running", k));
    body = body.present(m, Key::WifiOff, a, |k| empty(icons::WIFI_OFF, "Wi-Fi is off", k));
    body = body.present(m, Key::WifiEmpty, a, |k| empty(icons::wifi(0), "Looking for networks", k));
    let prompt = m.presences.shown(Key::Password).then_some(&m.prompt.pw_last);
    for (i, ap) in n.aps.iter().enumerate() {
        let busy = m.radios.wifi_busy.as_deref() == Some(ap.ssid.as_str());
        let sub = if busy {
            "Connecting".to_string()
        } else if ap.active {
            match n.wifi.as_ref().map(|w| w.band()).unwrap_or("") {
                "" => "Connected".to_string(),
                band => format!("Connected · {band}"),
            }
        } else if ap.known.is_some() {
            "Saved".to_string()
        } else if ap.secured {
            "Secured".to_string()
        } else {
            "Open".to_string()
        };
        let tail = row![
            presence(m, Key::ApLock(i), true, a, |k| icon(icons::LOCK_SMALL, l::TEXT, t::faint(k))),
            presence(m, Key::ApDisconnect(i), true, a, |k| {
                let device = n.wifi.as_ref().map(|w| w.device.clone()).unwrap_or_default();
                row![Space::new(Length::Fixed(l::GAP_XS), Length::Fixed(0.0)), ibtn_tip(icons::CLOSE, "Disconnect", Msg::WifiDisconnect(device), k, false)].align_y(Alignment::Center).into()
            }),
        ]
        .align_y(Alignment::Center);
        let lead = icon(icons::wifi(ap.signal), l::ICON, if ap.active { t::primary(a) } else { t::on_surface_variant(a) });
        let seat = Row::new(lead, l::ICON)
            .tail(l::ICON_BTN + l::GAP_XS + l::TEXT, tail.into())
            .press(m.list_press_msg(Page::Wifi, i))
            .selected(m.list_at(Page::Wifi) == Some(i));
        let mut r: Element<'_, Msg> = Hover::new(list_row(seat, &ap.ssid, &sub, a), move |over| Msg::ApHover(i, over)).into();
        if let Some(profile) = &ap.known {
            r = mouse_area(r).on_right_press(Msg::WifiForget(profile.clone())).into();
        }
        body = body.row(r);
        if prompt.is_some_and(|p| p.ssid == ap.ssid) {
            body = body.present(m, Key::Password, a, |k| password_row(m, &m.prompt.pw_last, k));
        }
    }
    listing("Wi-Fi", right, a, body.into(), Page::Wifi, m.paging.list.offset())
}

fn password_row<'a>(m: &'a Model, p: &PwPrompt, a: f32) -> Element<'a, Msg> {
    let input = field("Password", &p.text, a).id(text_input::Id::new(PASSWORD_ID)).secure(!p.show).on_input(Msg::PwInput).on_submit(Msg::PwSubmit);
    let go = cta_busy(if p.busy { "…" } else { "Connect" }, (!p.busy).then_some(Msg::PwSubmit), a);
    let error = p.error.clone().unwrap_or_default();
    let col: Column<'a, Msg> = column![row![
        input,
        ibtn_tip(if p.show { icons::EYE_OFF } else { icons::EYE }, if p.show { "Hide password" } else { "Show password" }, Msg::PwToggleShow, a, false),
        go
    ]
    .spacing(l::GAP_XS + 2.0)
    .align_y(Alignment::Center)]
    .push(presence(m, Key::PasswordError, false, a, move |k| {
        container(line(error, l::TEXT_S, t::error(k)).line_height(1.0)).padding([l::GAP_XS, 0.0]).into()
    }));
    container(col).width(Length::Fill).padding([l::GAP_XS, l::LIST_PAD]).into()
}
