use iced::widget::{column, container, mouse_area, row, stack, Column, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use iced::widget::text_input;
use uxivil_model::model::{AuthPrompt, Dialog, Model, Msg, PowerAction};
use uxivil_model::presence::Key;
use uxivil_model::nav::{Page, View};

use super::{apps, audio, bluetooth, calendar, clipboard, color, defaults, emoji, files, input, keyboard, notif, notif_apps, pill, popups, power, root, settings, sources, tiles, timer, tray, wall, wifi};
use crate::layout as l;
use crate::theme as t;
use super::{billed, Spaced, AUTH_ID};
use crate::icons;
use crate::widgets::kit::{content_alpha, cta_busy, field, fit_px, flat, ibtn_tip, line, one_line_h, pill_button, wrap_px};
use uxivil_model::motion::lerp;
use crate::widgets::{Floor, Transition};

pub fn shell(m: &Model) -> Element<'_, Msg> {
    t::sync(m);
    let showing = m.popups_showing();
    if !m.island.visible() && !showing {
        return Space::new(Length::Fill, Length::Fixed(l::BAR)).into();
    }
    let rk = m.island.reveal.k();
    let pk = m.nav.panel.k();
    let mut layers: Vec<Element<'_, Msg>> = Vec::new();
    let bottom = m.settings.cfg.at_bottom();
    if m.island.visible() {
        let bar = container(pill::pill(m, rk)).width(Length::Fill).height(Length::Fixed(l::BAR)).align_x(Alignment::Center).align_y(edge(!bottom)).clip(true);
        layers.push(container(bar).width(Length::Fill).height(Length::Fill).align_y(edge(bottom)).into());
    }
    if pk > 0.0 || showing {
        let pad = if bottom { Padding { bottom: l::BAR, ..Padding::ZERO } } else { Padding { top: l::BAR, ..Padding::ZERO } };
        layers.push(container(popover(m, pk)).width(Length::Fill).height(Length::Fill).padding(pad).into());
    }
    let tk = m.prompt.toast.k();
    if tk > 0.0 {
        layers.push(toast(m, tk * content_alpha(rk)));
    }
    if let Some(g) = root::ghost(m, content_alpha(pk)) {
        layers.push(g);
    }
    let surface = stack(layers).width(Length::Fill).height(Length::Fill);
    let area = crate::widgets::DragArea::new(surface, |p| Msg::EditGrab(p.x, p.y), |p| Msg::EditMove(p.x, p.y), Msg::EditDrop)
        .hold(|p| Msg::PressHold(p.x, p.y), |p| Msg::PressMoved(p.x, p.y), Msg::PressEnded);
    if m.drag.live {
        return area.into();
    }
    area.still().into()
}

fn page_view(m: &Model, v: View, a: f32) -> Element<'_, Msg> {
    match v {
        View::Dash(n) => root::page(m, n, a),
        View::Page(Page::Apps) => apps::page(m, a),
        View::Page(Page::Cal) => calendar::page(m, a),
        View::Page(Page::Wifi) => wifi::page(m, a),
        View::Page(Page::Bt) => bluetooth::page(m, a),
        View::Page(Page::Audio) => audio::page(m, a),
        View::Page(Page::Kb) => keyboard::page(m, a),
        View::Page(Page::Notif) => notif::page(m, a),
        View::Page(Page::NotifApps) => notif_apps::page(m, a),
        View::Page(Page::Color) => color::page(m, a),
        View::Page(Page::Power) => power::page(m, a),
        View::Page(Page::Tiles) => tiles::page(m, a),
        View::Page(Page::Input) => input::page(m, a),
        View::Page(Page::Wall) => wall::page(m, a),
        View::Page(Page::CalSources) => sources::page(m, a),
        View::Page(Page::Emoji) => emoji::page(m, a),
        View::Page(Page::Settings) => settings::page(m, a),
        View::Page(Page::Files) => files::page(m, a),
        View::Page(Page::Clipboard) => clipboard::page(m, a),
        View::Page(Page::Timer) => timer::page(m, a),
        View::Page(Page::Defaults) => defaults::page(m, a),
        View::Page(Page::Tray) => tray::page(m, a),
    }
}

fn slot<'a>(body: Element<'a, Msg>) -> Element<'a, Msg> {
    container(container(body).width(Length::Fixed(l::PANEL_W))).padding(Padding { top: l::PAD, bottom: l::PAD, ..Padding::ZERO }).into()
}

fn edge(bottom: bool) -> Alignment {
    if bottom {
        Alignment::End
    } else {
        Alignment::Start
    }
}

fn popover(m: &Model, a: f32) -> Element<'_, Msg> {
    let k = m.palette_k();
    let left = l::card_x(k);
    let bottom = m.settings.cfg.at_bottom();
    let mut parts: Vec<Element<'_, Msg>> = vec![Space::new(Length::Fixed(l::PANEL_W), Length::Fixed(l::CARD_GAP)).into()];
    let paired = a > 0.0 && k > 0.0;
    if a > 0.0 {
        parts.push(pair(m, a, k));
    }
    if m.popups_showing() && !paired {
        parts.push(popup_band(m, if a > 0.0 { l::CARD_GAP } else { 0.0 }, left));
    }
    if bottom {
        parts.reverse();
    }
    let below: Column<'_, Msg> = Column::with_children(parts).align_x(Alignment::Start);
    let settled: Element<'_, Msg> = crate::widgets::Inert::new(below, m.nav.panel.active() || m.nav.view.active()).into();
    let placed = container(settled).width(Length::Fill).height(Length::Fill).align_x(Alignment::Start).align_y(edge(bottom));
    if a <= 0.0 {
        return placed.into();
    }
    let backdrop = mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Msg::Backdrop);
    stack![backdrop, placed].width(Length::Fill).height(Length::Fill).into()
}

fn popup_band(m: &Model, gap: f32, left: f32) -> Element<'_, Msg> {
    let stack = container(popups::stack(m)).width(Length::Fixed(l::PANEL_W));
    let pad = if m.settings.cfg.at_bottom() { Padding { bottom: gap, left, ..Padding::ZERO } } else { Padding { top: gap, left, ..Padding::ZERO } };
    container(stack).padding(pad).into()
}

fn pair(m: &Model, a: f32, k: f32) -> Element<'_, Msg> {
    let dash = container(card(m, a)).width(Length::Fill).padding(Padding { left: l::card_left(k, a), ..Padding::ZERO });
    if k <= 0.0 {
        return dash.into();
    }
    let bottom = m.settings.cfg.at_bottom();
    let mut side: Vec<Element<'_, Msg>> = vec![dash.into()];
    if m.popups_showing() {
        side.push(popup_band(m, l::CARD_GAP, l::card_x(k)));
    }
    if bottom {
        side.reverse();
    }
    let docked = row![Column::with_children(side).width(Length::Fill), Space::new(Length::Fixed(0.0), Length::Fixed(root::pair_h(m)))].align_y(edge(bottom));
    let ink = a * l::palette_ink(k);
    let held = container(mouse_area(surface_card(root::palette(m, ink), a * k)).on_press(Msg::Press)).padding(Padding { left: l::palette_x(k), ..Padding::ZERO });
    let held = container(held).height(Length::Fill).align_y(edge(bottom));
    stack![docked, held].into()
}

fn surface_card<'a>(body: Element<'a, Msg>, a: f32) -> Element<'a, Msg> {
    container(body)
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(t::surface_container_high(0.84 * a))),
            border: Border { radius: l::CARD_RADIUS.into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.18 * a), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 },
            ..Default::default()
        })
        .into()
}

fn card(m: &Model, a: f32) -> Element<'_, Msg> {
    let p = m.nav.view.progress();
    let (out_a, in_a) = crate::widgets::alphas(p);
    let outgoing = m.nav.view.prev().map(|v| slot(page_view(m, v, out_a)));
    let incoming = slot(page_view(m, m.nav.view.get(), in_a));
    let mk = m.prompt.modal.k();
    let pages: Element<'_, Msg> = Floor::new(Transition::new(outgoing, incoming, p, m.page_direction(), l::TRAVEL), dialog_floor(m, mk)).into();
    let mut card_layers: Vec<Element<'_, Msg>> = vec![pages];
    if mk > 0.0 {
        card_layers.push(dialog(m, mk));
    }
    let target = m.nav.panel.target();
    let growing = crate::widgets::unroll(stack(card_layers).into(), a, target, m.settings.cfg.at_bottom());
    let shaped = crate::widgets::squeeze(growing, l::collapse_w(a) / l::PANEL_W, target);
    let card = container(shaped)
        .clip(true)
        .style(|_| container::Style {
            background: Some(Background::Color(t::surface_container_high(0.84))),
            border: Border { radius: l::CARD_RADIUS.into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.18), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 },
            ..Default::default()
        });
    mouse_area(card).on_press(Msg::Press).into()
}

fn toast(m: &Model, a: f32) -> Element<'_, Msg> {
    let label = container(line(m.prompt.toast_text.clone(), l::TEXT, t::on_surface(a)).line_height(1.0)).padding([6, 12]).style(move |_| container::Style {
        background: Some(Background::Color(t::surface_container_highest(a))),
        border: Border { radius: 10.0.into(), ..Default::default() },
        ..Default::default()
    });
    let inset = lerp(l::BAR + l::GAP_XS, l::BAR + l::CARD_GAP + l::GAP_S, m.nav.panel.k());
    let bottom = m.settings.cfg.at_bottom();
    let pad = if bottom { Padding { bottom: inset, ..Padding::ZERO } } else { Padding { top: inset, ..Padding::ZERO } };
    container(label).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(edge(bottom)).padding(pad).into()
}

fn dialog(m: &Model, a: f32) -> Element<'_, Msg> {
    let body = match m.dialog() {
        Dialog::Power(act) => power_dialog(*act, a),
        Dialog::Auth(p) => auth_dialog(m, p, a),
    };
    let card = container(body)
    .width(Length::Fixed(l::CONTENT_W))
    .padding(l::GAP_L)
    .style(move |_| container::Style {
        background: Some(Background::Color(t::surface_container_high(a))),
        border: Border { radius: l::CARD_RADIUS.into(), ..Default::default() },
        ..Default::default()
    });
    let scrim = mouse_area(container(card).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::Center).style(move |_| flat(t::surface(0.55 * a))));
    if m.prompt.dialog.is_some() { scrim.on_press(Msg::Press).into() } else { scrim.into() }
}

fn cancel(a: f32) -> Element<'static, Msg> {
    pill_button(line("Cancel", l::TEXT, t::on_surface(a)).line_height(1.0).into(), Some(Msg::ConfirmNo), a, 0.0)
}

fn power_dialog<'a>(act: PowerAction, a: f32) -> Element<'a, Msg> {
    let body = match act {
        PowerAction::Restart => "Open windows will close and the machine restarts.",
        _ => "Open windows will close.",
    };
    let yes = container(pill_button(line(act.label(), l::TEXT, t::on_error(a)).line_height(1.0).into(), Some(Msg::ConfirmYes), a, 0.0)).style(move |_| container::Style {
        background: Some(Background::Color(t::error(a))),
        border: Border { radius: (l::PILL_BTN_H / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    column![
        line(act.label(), l::TEXT + 2.0, t::on_surface(a)).line_height(1.0),
        iced::widget::text(body).size(l::TEXT).color(t::on_surface_variant(a)),
        row![Space::new(Length::Fill, Length::Fixed(0.0)), cancel(a), yes].spacing(l::GAP_XS).align_y(Alignment::Center),
    ]
    .spacing(l::GAP_S)
    .into()
}

fn dialog_text_w() -> f32 {
    l::CONTENT_W - 2.0 * l::GAP_L
}

fn auth_message(p: &AuthPrompt) -> Vec<String> {
    wrap_px(&p.message, dialog_text_w(), l::TEXT, l::DIALOG_LINES)
}

fn auth_rows(m: &Model, p: &AuthPrompt) -> [(f32, f32); 6] {
    let lines = auth_message(p).len() as f32;
    [
        (1.0, one_line_h(l::TEXT + 2.0)),
        (1.0, lines * one_line_h(l::TEXT) + (lines - 1.0).max(0.0) * l::DIALOG_LEADING),
        (m.presences.k(Key::AuthField), l::ICON_BTN),
        (m.presences.k(Key::AuthInfo), one_line_h(l::TEXT_S)),
        (m.presences.k(Key::AuthError), one_line_h(l::TEXT_S)),
        (1.0, l::PILL_BTN_H),
    ]
}

pub fn auth_dialog_h(m: &Model, p: &AuthPrompt) -> f32 {
    billed(l::GAP_S, auth_rows(m, p)) + 2.0 * l::GAP_L
}

fn dialog_floor(m: &Model, mk: f32) -> f32 {
    match m.dialog() {
        Dialog::Auth(p) => (auth_dialog_h(m, p) + 2.0 * l::PAD) * mk,
        Dialog::Power(_) => 0.0,
    }
}

fn fixed_h<'a>(h: f32, body: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    container(body).height(Length::Fixed(h)).align_y(Alignment::Center).into()
}

fn auth_dialog<'a>(m: &'a Model, p: &'a AuthPrompt, a: f32) -> Element<'a, Msg> {
    let label = p.label.clone().unwrap_or_else(|| "Password".to_string());
    let placeholder = format!("{label} for {}", p.user);
    let field = move |k: f32| -> Element<'a, Msg> {
        let mut input = field(&placeholder, &p.text, k).id(text_input::Id::new(AUTH_ID)).secure(!(p.echo || p.show));
        if p.can_answer() {
            input = input.on_input(Msg::AuthInput).on_submit(Msg::ConfirmYes);
        }
        let eye = ibtn_tip(if p.show { icons::EYE_OFF } else { icons::EYE }, if p.show { "Hide password" } else { "Show password" }, Msg::AuthToggleShow, k, false);
        fixed_h(l::ICON_BTN, row![input, eye].spacing(l::GAP_XS + 2.0).align_y(Alignment::Center))
    };
    let message = Column::with_children(auth_message(p).into_iter().map(|s| line(s, l::TEXT, t::on_surface_variant(a)).into())).spacing(l::DIALOG_LEADING);
    let info = fit_px(p.info.as_deref().unwrap_or_default(), dialog_text_w(), l::TEXT_S);
    let error = fit_px(p.error.as_deref().unwrap_or_default(), dialog_text_w(), l::TEXT_S);
    let ready = if p.can_answer() || p.busy { 1.0 } else { 0.38 };
    let go = cta_busy(if p.busy { "…" } else { "Authenticate" }, p.can_answer().then_some(Msg::ConfirmYes), a * ready);
    Spaced::new(l::GAP_S)
        .row(line("Authenticate", l::TEXT + 2.0, t::on_surface(a)))
        .row(message)
        .present(m, Key::AuthField, a, field)
        .present(m, Key::AuthInfo, a, move |k| line(info, l::TEXT_S, t::on_surface_variant(k)).into())
        .present(m, Key::AuthError, a, move |k| line(error, l::TEXT_S, t::error(k)).into())
        .row(fixed_h(l::PILL_BTN_H, row![Space::new(Length::Fill, Length::Fixed(0.0)), cancel(a), go].spacing(l::GAP_XS).align_y(Alignment::Center)))
        .into()
}

