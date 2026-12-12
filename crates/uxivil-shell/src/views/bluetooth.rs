use crate::widgets::Hover;
use iced::widget::{container, mouse_area};
use iced::Element;
use uxivil_core::bluetooth::Device;
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::views::{presence, Spaced};
use crate::widgets::kit::{screen, empty, ibtn_tip, icon, line, list_row, scroll, section, switch, text_px, Row};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let b = &m.bt;
    let right = vec![
        presence(m, Key::Scanning, true, a, |k| container(line("Scanning", l::TEXT_S, t::dim(k)).line_height(1.0)).padding([0.0, l::GAP_S]).into()),
        presence(m, Key::BtRefresh, true, a, |k| ibtn_tip(icons::REFRESH, "Scan", Msg::BtScan, k, false)),
        switch(m.radios.sw_bt.k(), Msg::SetBt(!b.powered), a),
    ];
    let body: Element<'_, Msg> = if !b.present {
        empty(icons::BLUETOOTH_OFF, "No Bluetooth adapter", a)
    } else if !b.service {
        empty(icons::ALERT, "BlueZ is not running", a)
    } else if !b.powered {
        empty(icons::BLUETOOTH_OFF, if b.blocked { "Blocked by rfkill" } else { "Bluetooth is off" }, a)
    } else {
        let mut list = Spaced::new(l::ROW_GAP);
        list = list.present(m, Key::BtEmpty, a, |k| empty(icons::BLUETOOTH, if b.discovering { "Looking for devices" } else { "No devices" }, k));
        list = list.present(m, Key::BtPaired, a, |k| section("Paired", k));
        for d in b.devices.iter().filter(|d| d.paired) {
            list = list.row(row(m, d, a));
        }
        list = list.present(m, Key::BtNearby, a, |k| section("Nearby", k));
        for d in b.devices.iter().filter(|d| !d.paired) {
            list = list.row(row(m, d, a));
        }
        scroll(list.into(), Page::Bt, m.paging.list.offset())
    };
    screen("Bluetooth", Page::Bt, right, a, body)
}

fn row<'a>(m: &Model, d: &'a Device, a: f32) -> Element<'a, Msg> {
    let busy = m.radios.bt_busy.as_deref() == Some(d.path.as_str());
    let sub = if busy {
        "Connecting".to_string()
    } else if d.connected {
        match d.battery {
            Some(p) => format!("Connected · {p}%"),
            None => "Connected".to_string(),
        }
    } else if d.paired {
        "Not connected".to_string()
    } else {
        String::new()
    };
    let tail: Element<'a, Msg> = if d.connected {
        ibtn_tip(icons::CLOSE, "Disconnect", Msg::BtDisconnect(d.path.clone()), a, false)
    } else if busy {
        line("…", l::TEXT, t::on_surface_variant(a)).line_height(1.0).into()
    } else {
        line(if d.paired { "Connect" } else { "Pair" }, l::TEXT_S, t::on_surface_variant(a)).line_height(1.0).into()
    };
    let lead = icon(icons::bt_device(&d.icon), l::ICON, if d.connected { t::primary(a) } else { t::on_surface_variant(a) });
    let tail_w = text_px("Disconnect", l::TEXT_S).max(l::ICON_BTN);
    let at = m.bt.devices.iter().position(|x| x.path == d.path);
    let seat = Row::new(lead, l::ICON)
        .tail(tail_w, tail)
        .press(at.and_then(|i| m.list_press_msg(Page::Bt, i)))
        .selected(at.is_some() && m.list_at(Page::Bt) == at);
    let path = d.path.clone();
    let r: Element<'a, Msg> = Hover::new(list_row(seat, &d.name, &sub, a), move |over| Msg::DeviceHover(path.clone(), over)).into();
    if d.paired {
        mouse_area(r).on_right_press(Msg::BtForget(d.path.clone())).into()
    } else {
        r
    }
}
