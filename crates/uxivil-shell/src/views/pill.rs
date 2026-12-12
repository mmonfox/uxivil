use iced::widget::{button, container, mouse_area, row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use uxivil_core::keyboard;
use uxivil_model::island::{Peek, Slot};
use uxivil_model::model::{pill_key, Copied, Item, Model, Msg, Rect};
use uxivil_model::nav::View;
use uxivil_model::pill_items::PillItem;
use uxivil_model::presence::Key;

use super::{presence, presence_px};
use crate::widgets::{Inert, Slide};
use super::root;
use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{fit_px, icon, line, mix, pill_button, slot_outline, surface_alpha, tab_button, Shape};
use crate::widgets::Transition;

pub fn pill(m: &Model, k: f32) -> Element<'_, Msg> {
    let sa = surface_alpha(k);
    let a = 1.0;
    let p = m.island.slot.progress();
    let (out_a, in_a) = crate::widgets::swap_alphas(p);
    let outgoing = m.island.slot.prev().map(|s| slot(m, s, a * out_a));
    let body: Element<'_, Msg> = Transition::new(outgoing, slot(m, m.island.slot.get(), a * in_a), p, 0.0, 0.0).into();
    container(body)
        .height(Length::Fixed(l::PILL_H))
        .padding([0.0, l::pill_ends(air(m))])
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(t::surface_container_high(0.84 * sa))),
            border: Border { radius: (l::PILL_H / 2.0).into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.16 * sa), offset: Vector::new(0.0, 3.0), blur_radius: 10.0 },
            ..Default::default()
        })
        .into()
}

fn dot<'a>(hex: &str, a: f32) -> Element<'a, Msg> {
    let (r, g, b) = uxivil_core::color::rgb(hex);
    container(Space::new(Length::Fixed(l::STATUS_ICON), Length::Fixed(l::STATUS_ICON)))
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(r, g, b, a))),
            border: Border { radius: (l::STATUS_ICON / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

fn status_icon<'a>(glyph: &'a str, color: Color) -> Element<'a, Msg> {
    icon(glyph, l::STATUS_ICON, color)
}

fn level_peek<'a>(glyph: &'a str, v: f32, value: String, loud: f32, a: f32) -> Element<'a, Msg> {
    let fill = container(Space::new(Length::Fixed((l::PEEK_BAR_W * v).max(0.0)), Length::Fixed(l::PEEK_TRACK_H))).style(move |_| container::Style {
        background: Some(Background::Color(if v > loud { t::error(a) } else { t::primary(a) })),
        border: Border { radius: (l::PEEK_TRACK_H / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    let track = container(fill).width(Length::Fixed(l::PEEK_BAR_W)).height(Length::Fixed(l::PEEK_TRACK_H)).style(move |_| container::Style {
        background: Some(Background::Color(t::secondary_container(a))),
        border: Border { radius: (l::PEEK_TRACK_H / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    pill_button(
        row![
            status_icon(glyph, t::on_surface(a)),
            track,
            container(line(value, l::TEXT_S, t::dim(a)).line_height(1.0)).width(Length::Fixed(l::PEEK_VALUE_W)).align_x(Alignment::End),
        ]
        .spacing(l::GAP_S)
        .align_y(Alignment::Center)
        .into(),
        None,
        a,
        0.0,
    )
}

fn slot(m: &Model, s: Slot, a: f32) -> Element<'_, Msg> {
    let fg = t::on_surface(a);
    match s {
        Slot::Status => status_row(m, a),
        Slot::Peek(Peek::Volume) => {
            let pct = if m.audio.muted { "Muted".to_string() } else { format!("{}%", m.audio.volume) };
            level_peek(icons::volume(m.audio.volume, m.audio.muted), m.levels.peek_vol.get(), pct, l::SLIDER_LOUD, a)
        }
        Slot::Peek(Peek::Brightness) => level_peek(icons::BRIGHTNESS, m.levels.peek_bright.get(), format!("{}%", m.backlight.percent), f32::INFINITY, a),
        Slot::Peek(Peek::Media) => {
            let title = m.player().map(|p| if p.title.is_empty() { p.identity.clone() } else { p.title.clone() }).unwrap_or_default();
            let face: Element<'_, Msg> = match m.player() {
                Some(p) => root::media_face(m, p, l::STATUS_ICON, l::STATUS_ICON, a),
                None => status_icon(icons::MUSIC, t::primary(a)),
            };
            pill_button(
                row![face, container(line(fit_px(&title, l::PEEK_TEXT_W, l::TEXT), l::TEXT, fg)).height(Length::Fixed(l::PILL_BTN_H)).align_y(Alignment::Center)].spacing(l::GAP_S).align_y(Alignment::Center).into(),
                None,
                a,
                0.0,
            )
        }
        Slot::Peek(Peek::Copy) => {
            let Some(what) = m.clip.last.as_ref() else { return status_row(m, a) };
            let (face, text) = match what {
                Copied::Emoji { item, typed } => {
                    let verb = if *typed { "typed" } else { "copied" };
                    (super::emoji::pill_face(item, l::STATUS_ICON, a), format!("\"{}\" {verb}", uxivil_core::emoji::title(item.name)))
                }
                Copied::Color { swatch, value } => (dot(swatch, a), format!("{value} copied")),
            };
            pill_button(
                row![face, container(line(fit_px(&text, l::PEEK_TEXT_W, l::TEXT), l::TEXT, fg).line_height(1.0)).height(Length::Fixed(l::PILL_BTN_H)).align_y(Alignment::Center)]
                    .spacing(l::GAP_S)
                    .align_y(Alignment::Center)
                    .into(),
                None,
                a,
                0.0,
            )
        }
        Slot::Peek(Peek::Layout) => {
            let name = m.kb.layouts.get(m.kb.index).map(|x| x.name()).unwrap_or_else(|| m.kb.active.clone());
            pill_button(row![status_icon(icons::KEYBOARD, t::primary(a)), line(name, l::TEXT, fg).line_height(1.0)].spacing(l::GAP_S).align_y(Alignment::Center).into(), None, a, 0.0)
        }
    }
}

fn status_row(m: &Model, a: f32) -> Element<'_, Msg> {
    let gap = l::pill_gap(air(m));
    let mut r = row![].spacing(gap).align_y(Alignment::Center);
    let mut items = m.shown_pill_items().into_iter().peekable();
    while let Some(i) = items.next() {
        match joined(m) {
            Some([lead, tail]) if i == lead && items.peek() == Some(&tail) => {
                items.next();
                let both = row![slot_el(m, lead, a), slot_el(m, tail, a)].spacing(gap).align_y(Alignment::Center);
                let (msg, view) = door(PillItem::Cal).expect("the calendar is the door the joined pair opens");
                r = r.push(tab_button(both.into(), msg, a, view, m, (0.0, 0.0)));
            }
            _ => r = r.push(slot_el(m, i, a)),
        }
    }
    r.into()
}

pub fn joined(m: &Model) -> Option<[PillItem; 2]> {
    neighbours(m).filter(|_| !m.drag.live)
}

fn neighbours(m: &Model) -> Option<[PillItem; 2]> {
    let shown = m.shown_pill_items();
    shown
        .windows(2)
        .find(|w| matches!((w[0], w[1]), (PillItem::Clock, PillItem::Cal) | (PillItem::Cal, PillItem::Clock)))
        .map(|w| [w[0], w[1]])
}

fn sides(m: &Model, i: PillItem, air: f32) -> f32 {
    let (left, right) = pads_at(m, i, air);
    left + right
}

fn pads_at(m: &Model, i: PillItem, air: f32) -> (f32, f32) {
    let pad = l::pill_pad(air);
    match neighbours(m) {
        Some([lead, _]) if i == lead => (pad, 0.0),
        Some([_, tail]) if i == tail => (l::GAP_S - l::PILL_GAP, pad),
        _ => (pad, pad),
    }
}

fn pads(m: &Model, i: PillItem) -> (f32, f32) {
    pads_at(m, i, air(m))
}

fn chip_row_pads(air: f32) -> (f32, f32) {
    (l::pill_pad(air) - l::STATUS_GAP, l::pill_pad(air))
}

pub fn door(i: PillItem) -> Option<(Msg, View)> {
    let press = match i {
        PillItem::Apps => Msg::OpenApps,
        PillItem::Cal => Msg::ToggleCal,
        PillItem::Dash(n) => Msg::PressDash(n),
        PillItem::Bell => Msg::OpenNotif,
        _ => return None,
    };
    Some((press, i.opens()?))
}

fn tab<'a>(m: &'a Model, i: PillItem, inner: Element<'a, Msg>, a: f32, pads: (f32, f32)) -> Element<'a, Msg> {
    match door(i).filter(|_| joined(m).is_none_or(|pair| !pair.contains(&i))) {
        Some((msg, view)) => tab_button(inner, msg, a, view, m, pads),
        None => container(inner).padding(Padding { left: pads.0, right: pads.1, ..Padding::ZERO }).into(),
    }
}

fn dash_tab(m: &Model, n: u8, a: f32) -> Element<'_, Msg> {
    let tab_item = PillItem::Dash(n);
    let chips = m.chips_on(n);
    if chips.is_empty() {
        return tab(m, tab_item, status_icon(icons::DASHBOARD, t::on_surface(a)), a, pads(m, tab_item));
    }
    let mut worn = row![].align_y(Alignment::Center);
    for c in chips {
        worn = worn.push(chip_el(m, n, c, a));
    }
    tab(m, tab_item, worn.into(), a, chip_row_pads(air(m)))
}

fn chip_el(m: &Model, n: u8, c: PillItem, a: f32) -> Element<'_, Msg> {
    let worn = presence(m, Key::Chip(n, c), true, a, move |pa| match m.busy(Item::Pill(c)) {
        true => slot_outline(Shape::round(Length::Fixed(item_px(m, c)), l::PILL_BTN_H), pa),
        false => face(m, c, pa),
    });
    Slide::new(worn, m.chip_offset(n, c)).into()
}

fn dash_px(m: &Model, n: u8, air: f32) -> f32 {
    let chips = m.chips_on(n);
    if chips.is_empty() {
        return l::STATUS_ICON + sides(m, PillItem::Dash(n), air);
    }
    let parts: Vec<l::PillPart> = std::iter::once(l::PillPart::Head(1.0)).chain(chips.into_iter().map(|c| l::PillPart::Chip(item_px_at(m, c, air)))).collect();
    l::pill_laid(&parts, air).1[0].1
}

fn slot_el(m: &Model, i: PillItem, a: f32) -> Element<'_, Msg> {
    let el = presence(m, pill_key(i), true, a, move |pa| {
        let shape = Shape::round(Length::Fixed(item_px(m, i)), l::PILL_BTN_H);
        if m.busy(Item::Pill(i)) {
            return slot_outline(shape, pa);
        }
        let body = face(m, i, pa);
        if m.drag.live {
            return super::root::outlined(m, Item::Pill(i), true, Inert::new(body, true).into(), shape, pa);
        }
        body
    });
    if !m.drag.live {
        return el;
    }
    let (dx, dy) = m.offset(Item::Pill(i));
    Slide::new(el, dx).lift(dy).into()
}

pub fn face(m: &Model, i: PillItem, a: f32) -> Element<'_, Msg> {
    match i {
        PillItem::Apps => apps_button(m, a),
        PillItem::Workspaces => workspace_dots(m, a),
        PillItem::Clock => clock_button(m, a),
        PillItem::Cal => cal_button(m, a),
        PillItem::Dash(n) => dash_tab(m, n, a),
        PillItem::Layout => layout_badge(m, a),
        PillItem::Music => music(m, a),
        PillItem::Volume => volume(m, a),
        PillItem::Bluetooth => bluetooth(m, a),
        PillItem::Vpn => vpn(m, a),
        PillItem::Wifi => wifi(m, a),
        PillItem::Battery => battery(m, a),
        PillItem::Bell => bell(m, a),
        PillItem::Tray => tray(m, a),
    }
}

pub fn chip_icon(m: &Model, i: PillItem) -> &'static str {
    match i {
        PillItem::Apps => icons::APPS,
        PillItem::Workspaces => icons::MORE,
        PillItem::Clock => icons::CLOCK,
        PillItem::Cal => icons::CALENDAR,
        PillItem::Dash(_) => icons::DASHBOARD,
        PillItem::Layout => icons::KEYBOARD,
        PillItem::Music => icons::MUSIC,
        PillItem::Volume => icons::volume(m.audio.volume, m.audio.muted),
        PillItem::Bluetooth => icons::BLUETOOTH,
        PillItem::Vpn => icons::VPN,
        PillItem::Wifi => icons::wifi(m.net.wifi.as_ref().map(|w| w.signal).unwrap_or(100)),
        PillItem::Battery => icons::battery(m.bat.percent.unwrap_or(0), m.bat.charging),
        PillItem::Bell => icons::BELL,
        PillItem::Tray => icons::TRAY,
    }
}

fn apps_button(m: &Model, a: f32) -> Element<'_, Msg> {
    tab(m, PillItem::Apps, status_icon(icons::APPS, t::on_surface(a)), a, pads(m, PillItem::Apps))
}

fn dots_px(m: &Model) -> f32 {
    l::APPS_DOT_GAP + m.ws_dots().iter().map(|w| dot_slot(m, w.id)).sum::<f32>()
}

fn dot_slot(m: &Model, id: i32) -> f32 {
    presence_px(m, Key::Ws(id as u32), l::APPS_DOT_GAP + dot_px(m, id) + 2.0)
}

fn dot_px(m: &Model, id: i32) -> f32 {
    let f = m.ws_k(id);
    let grow = l::APPS_DOT_ACTIVE_W - l::APPS_DOT_W;
    if id == m.ws.active {
        l::APPS_DOT_W + (grow * f).round()
    } else {
        l::APPS_DOT_ACTIVE_W - (grow * (1.0 - f)).round()
    }
}

fn bell_px(m: &Model) -> f32 {
    let n = &m.notif;
    if n.items.is_empty() {
        return 0.0;
    }
    let (shown, more) = m.notif_badges();
    let drawn = shown.iter().filter(|it| crate::widgets::kit::stencil(it, l::BADGE_ICON, 1.0).is_some()).count();
    if drawn == 0 {
        return l::BELL_GAP + crate::widgets::kit::text_px(&n.items.len().to_string(), l::TEXT_XS).ceil();
    }
    let extra = usize::from(more);
    l::BELL_GAP + (drawn + extra) as f32 * (l::BELL_GAP + l::BADGE_ICON)
}

fn item_px_at(m: &Model, i: PillItem, air: f32) -> f32 {
    let text = |s: &str, size: f32| crate::widgets::kit::text_px(s, size).ceil();
    let inner = match i {
        PillItem::Apps => l::STATUS_ICON,
        PillItem::Workspaces => return dots_px(m),
        PillItem::Clock => return text(m.clock_time(), l::TEXT) + sides(m, i, air),
        PillItem::Cal => return text(&clock_tail_text(m), l::TEXT_S) + sides(m, i, air),
        PillItem::Dash(n) => return dash_px(m, n, air),
        PillItem::Layout => return text(&layout_badge_text(m), l::TEXT_S),
        PillItem::Music => return l::BELL_ICON,
        PillItem::Volume | PillItem::Bluetooth | PillItem::Vpn | PillItem::Wifi => return l::STATUS_ICON,
        PillItem::Battery => return l::STATUS_ICON + l::GAP_XS + text(&format!("{}%", m.bat.percent.unwrap_or(0)), l::TEXT_S) + sides(m, i, air),
        PillItem::Bell => l::BELL_ICON + bell_px(m),
        PillItem::Tray => return tray_px(m, air),
    };
    inner + 2.0 * l::pill_pad(air)
}

pub fn item_px(m: &Model, i: PillItem) -> f32 {
    item_px_at(m, i, air(m))
}

enum Laid {
    Tab(PillItem),
    Chip(u8, PillItem),
}

fn laid(m: &Model, air: f32) -> Vec<(Laid, l::PillPart)> {
    let mut out = Vec::new();
    for i in m.shown_pill_items() {
        let k = m.presences.k(pill_key(i));
        let chips = i.dash().map(|n| (n, m.chips_on(n))).filter(|(_, c)| !c.is_empty());
        let Some((n, chips)) = chips else {
            out.push((Laid::Tab(i), l::PillPart::Tab(presence_px(m, pill_key(i), item_px_at(m, i, air)))));
            continue;
        };
        out.push((Laid::Tab(i), l::PillPart::Head(k)));
        for c in chips {
            out.push((Laid::Chip(n, c), l::PillPart::Chip(presence_px(m, Key::Chip(n, c), item_px_at(m, c, air)))));
        }
    }
    out
}

fn parts(m: &Model, air: f32) -> Vec<l::PillPart> {
    laid(m, air).into_iter().map(|(_, p)| p).collect()
}

pub fn span(m: &Model, air: f32) -> f32 {
    l::pill_laid(&parts(m, air), air).0
}

pub fn air(m: &Model) -> f32 {
    l::pill_fits(span(m, 1.0), span(m, 0.0))
}

pub fn geometry(m: &Model) -> (Vec<(PillItem, Rect)>, Vec<(u8, PillItem, Rect)>) {
    let air = air(m);
    let laid = laid(m, air);
    let parts: Vec<l::PillPart> = laid.iter().map(|(_, p)| *p).collect();
    let (total, slots) = l::pill_laid(&parts, air);
    let x0 = ((l::SURFACE_W - total) / 2.0).round();
    let y = l::pill_top(m.settings.cfg.at_bottom()) + ((l::PILL_H - l::PILL_BTN_H) / 2.0).round();
    let (mut tabs, mut chips) = (Vec::new(), Vec::new());
    for ((what, _), (x, w)) in laid.into_iter().zip(slots) {
        let r = Rect { x: x0 + x, y, w, h: l::PILL_BTN_H };
        match what {
            Laid::Tab(i) => tabs.push((i, r)),
            Laid::Chip(n, c) => chips.push((n, c, r)),
        }
    }
    (tabs, chips)
}

fn workspace_dots(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut dots = row![].spacing(0).align_y(Alignment::Center);
    for w in m.ws_dots() {
        let f = m.ws_k(w.id);
        let slot = dot_slot(m, w.id);
        let width = (slot - l::APPS_DOT_GAP - 2.0).max(0.0);
        let ka = super::compose(a, m.presences.k(Key::Ws(w.id as u32)));
        let idle = if w.windows > 0 { t::on_surface_variant(ka) } else { t::faint(ka) };
        let capsule = container(Space::new(Length::Fixed(width), Length::Fixed(l::APPS_DOT_W))).style(move |_| container::Style {
            background: Some(Background::Color(mix(idle, t::primary(ka), f))),
            border: Border { radius: l::APPS_DOT_RADIUS.into(), ..Default::default() },
            ..Default::default()
        });
        let hit = button(container(capsule).width(Length::Fixed(width + 2.0)).height(Length::Fixed(l::PILL_BTN_H)).align_x(Alignment::Center).align_y(Alignment::Center))
            .padding(0)
            .style(|_, _| button::Style { background: None, ..Default::default() })
            .on_press(Msg::SwitchWs(w.id));
        let dot = row![Space::new(Length::Fixed(l::APPS_DOT_GAP), Length::Fixed(0.0)), hit].align_y(Alignment::Center);
        dots = dots.push(container(dot).width(Length::Fixed(slot)).clip(true));
    }
    mouse_area(container(dots).padding(Padding { right: l::APPS_DOT_GAP, ..Padding::ZERO }))
        .on_scroll(|d| Msg::WsScroll(crate::widgets::kit::wheel_px(d)))
        .into()
}

fn tail_text<'a>(s: String, timing: bool, a: f32) -> Element<'a, Msg> {
    let color = if timing { t::primary(a) } else { t::dim(a) };
    crate::widgets::label::Label::new(s, l::TEXT_S, color).into()
}

fn clock_tail(m: &Model, a: f32) -> Element<'_, Msg> {
    let p = m.timer.slot.progress();
    let showing = m.timer.slot.get();
    let face = |timing: bool, alpha: f32| if timing { tail_text(m.timer_text(), true, alpha) } else { tail_text(m.clock_date().to_string(), false, alpha) };
    if !m.timer.slot.active() {
        return face(showing, a);
    }
    let (out_a, in_a) = crate::widgets::swap_alphas(p);
    Transition::new(Some(face(!showing, a * out_a)), face(showing, a * in_a), p, 0.0, 0.0).into()
}

pub fn clock_tail_text(m: &Model) -> String {
    if m.timer.slot.get() {
        m.timer_text()
    } else {
        m.clock_date().to_string()
    }
}

pub fn layout_badge_text(m: &Model) -> String {
    m.kb.layouts.get(m.kb.index).map(|x| x.badge()).unwrap_or_else(|| keyboard::short(&m.kb.active))
}

fn cal_button(m: &Model, a: f32) -> Element<'_, Msg> {
    tab(m, PillItem::Cal, clock_tail(m, a), a, pads(m, PillItem::Cal))
}

fn clock_button(m: &Model, a: f32) -> Element<'_, Msg> {
    tab(m, PillItem::Clock, crate::widgets::label::Label::new(m.clock_time(), l::TEXT, t::on_surface(a)).into(), a, pads(m, PillItem::Clock))
}

fn layout_badge(m: &Model, a: f32) -> Element<'_, Msg> {
    spaced(crate::widgets::label::Label::new(layout_badge_text(m), l::TEXT_S, t::on_surface(a)).into())
}

fn music(m: &Model, a: f32) -> Element<'_, Msg> {
    match m.player() {
        Some(p) => spaced(root::media_face(m, p, l::BELL_ICON, l::BELL_ICON, a)),
        None => spaced(icon(icons::MUSIC, l::BELL_ICON, t::on_surface(a))),
    }
}

fn volume(m: &Model, a: f32) -> Element<'_, Msg> {
    let color = if m.audio.muted { t::faint(a) } else { t::on_surface(a) };
    spaced(status_icon(icons::volume(m.audio.volume, m.audio.muted), color))
}

fn bluetooth(m: &Model, a: f32) -> Element<'_, Msg> {
    let connected = m.bt.devices.iter().any(|d| d.connected);
    spaced(match (m.bt.powered, connected) {
        (true, true) => status_icon(icons::BLUETOOTH_CONNECTED, t::on_surface(a)),
        (true, false) => status_icon(icons::BLUETOOTH, t::on_surface(a)),
        _ => status_icon(icons::BLUETOOTH_OFF, t::faint(a)),
    })
}

fn vpn<'a>(_m: &Model, a: f32) -> Element<'a, Msg> {
    spaced(status_icon(icons::VPN, t::on_surface(a)))
}

fn wifi(m: &Model, a: f32) -> Element<'_, Msg> {
    spaced(match (&m.net.wifi, m.net.wired, m.net.wifi_enabled) {
        (Some(w), _, _) => status_icon(icons::wifi(w.signal), t::on_surface(a)),
        (None, true, _) => status_icon(icons::ETHERNET, t::on_surface(a)),
        (None, false, false) => status_icon(icons::WIFI_OFF, t::faint(a)),
        (None, false, true) => status_icon(icons::WIFI_OFF, t::error(a)),
    })
}

fn battery(m: &Model, a: f32) -> Element<'_, Msg> {
    let p = m.bat.percent.unwrap_or(0);
    let c = if p <= 15 && !m.bat.charging { t::error(a) } else { t::on_surface(a) };
    let face = row![status_icon(icons::battery(p, m.bat.charging), c), crate::widgets::label::Label::new(format!("{p}%"), l::TEXT_S, t::on_surface(a))].spacing(l::GAP_XS).align_y(Alignment::Center);
    tab(m, PillItem::Battery, face.into(), a, pads(m, PillItem::Battery))
}

fn bell(m: &Model, a: f32) -> Element<'_, Msg> {
    let n = &m.notif;
    let glyph = if n.paused { icons::BELL_OFF } else if n.waiting > 0 || !n.items.is_empty() { icons::BELL_RING } else { icons::BELL };
    let c = if n.paused {
        t::faint(a)
    } else if n.waiting > 0 {
        t::primary(a)
    } else if n.items.is_empty() {
        t::faint(a)
    } else {
        t::on_surface(a)
    };
    let count: Element<'_, Msg> = badges(m, a);
    tab(m, PillItem::Bell, row![icon(glyph, l::BELL_ICON, c), count].align_y(Alignment::Center).into(), a, pads(m, PillItem::Bell))
}

fn tray_px(m: &Model, air: f32) -> f32 {
    let icons: f32 = m.tray_items().iter().map(|it| presence_px(m, Key::TrayItem(uxivil_model::presence::id_of(&it.id)), l::STATUS_ICON + l::STATUS_GAP)).sum();
    let (left, right) = chip_row_pads(air);
    (icons + left + right).round()
}

fn tray(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut r = row![].align_y(Alignment::Center);
    for it in m.tray_items() {
        let key = Key::TrayItem(uxivil_model::presence::id_of(&it.id));
        r = r.push(presence(m, key, true, a, move |k| {
            let id = it.id.clone();
            let face: Element<'_, Msg> = match &it.icon {
                Some(icon) => iced::widget::image(super::tray::handle(&it.id, icon)).width(Length::Fixed(l::STATUS_ICON)).height(Length::Fixed(l::STATUS_ICON)).opacity(k).into(),
                None => crate::widgets::kit::letter(&it.title, l::STATUS_ICON, it.status == uxivil_core::tray::Status::Attention, k),
            };
            let menu = it.menu.then(|| Msg::TrayMenu(id.clone()));
            let area = mouse_area(spaced(face)).on_press(Msg::TrayActivate(id.clone()));
            let area = match menu {
                Some(open) => area.on_right_press(open),
                None => area,
            };
            crate::widgets::kit::with_tip(area.into(), if it.tooltip.is_empty() { it.title.clone() } else { it.tooltip.clone() }, k)
        }));
    }
    tab(m, PillItem::Tray, r.into(), a, chip_row_pads(air(m)))
}

fn spaced(el: Element<'_, Msg>) -> Element<'_, Msg> {
    container(el).padding(Padding { left: l::STATUS_GAP, ..Padding::ZERO }).into()
}

fn badges(m: &Model, a: f32) -> Element<'_, Msg> {
    let n = &m.notif;
    if n.items.is_empty() {
        return Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into();
    }
    let (shown, more) = m.notif_badges();
    let mut r = row![Space::new(Length::Fixed(l::BELL_GAP), Length::Fixed(0.0))].spacing(l::BELL_GAP).align_y(Alignment::Center);
    let mut drawn = 0;
    for it in shown {
        match crate::widgets::kit::stencil(it, l::BADGE_ICON, a) {
            Some(el) => {
                r = r.push(el);
                drawn += 1;
            }
            None => continue,
        }
    }
    if drawn == 0 {
        let color = if n.waiting > 0 { t::primary(a) } else { t::on_surface_variant(a) };
        return row![Space::new(Length::Fixed(l::BELL_GAP), Length::Fixed(0.0)), container(crate::widgets::label::Label::new(n.items.len().to_string(), l::TEXT_XS, color)).align_y(Alignment::Center)]
            .align_y(Alignment::Center)
            .into();
    }
    if more {
        r = r.push(icon(icons::MORE, l::BADGE_ICON, t::on_surface_variant(a)));
    }
    r.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_has_exactly_one_tab_that_opens_it() {
        let doors: Vec<(PillItem, View)> = PillItem::ALL.into_iter().filter_map(|i| door(i).map(|(_, v)| (i, v))).collect();
        for (a, (i, v)) in doors.iter().enumerate() {
            for (j, w) in doors.iter().skip(a + 1) {
                assert_ne!(v, w, "{i:?} and {j:?} both open {v:?} — that is the same door drawn twice");
            }
        }
        assert!(door(PillItem::Clock).is_none(), "the clock tells the time; the calendar tab is the way into the calendar");
        assert!(PillItem::ALL.into_iter().filter(|i| i.chip()).all(|i| door(i).is_none()), "a chip rides its tab and opens nothing of its own");
    }

    #[test]
    fn the_time_and_the_date_read_as_one_tab_while_they_sit_side_by_side() {
        let mut sim = crate::sim::Sim::new(&crate::sim::Options::default());
        sim.tick(900);
        let m = &sim.model;
        assert_eq!(joined(m), Some([PillItem::Clock, PillItem::Cal]), "the two sit next to each other by default");
        let text = |s: &str, size: f32| crate::widgets::kit::text_px(s, size).ceil();
        let together = item_px(m, PillItem::Clock) + l::PILL_GAP + item_px(m, PillItem::Cal);
        let one_tab = text(m.clock_time(), l::TEXT) + l::GAP_S + text(&clock_tail_text(m), l::TEXT_S) + 2.0 * l::PILL_BTN_PAD;
        assert_eq!(together, one_tab, "side by side they take exactly the room one tab takes, parted by one inner gap");

        let mut apart = crate::sim::Sim::new(&crate::sim::Options::default());
        apart.model.drag.pills.move_to(PillItem::Cal, 0);
        apart.tick(900);
        assert_eq!(joined(&apart.model), None, "moved apart they are two tabs again");
        for i in [PillItem::Clock, PillItem::Cal] {
            assert_eq!(pads(&apart.model, i), (l::PILL_BTN_PAD, l::PILL_BTN_PAD), "{i:?} stands on its own with a tab's air on both sides");
        }

        let mut editing = crate::sim::Sim::new(&crate::sim::Options::default());
        editing.dispatch(Msg::GridEdit(true));
        editing.tick(900);
        assert_eq!(joined(&editing.model), None, "under the editor they part so each can be picked up on its own");
        assert_eq!(
            [item_px(&editing.model, PillItem::Clock), item_px(&editing.model, PillItem::Cal)],
            [item_px(m, PillItem::Clock), item_px(m, PillItem::Cal)],
            "and neither changes width on the way in, so what the editor drags is what the island drew"
        );
    }
}
