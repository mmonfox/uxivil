use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::{button, container, image, row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};
use uxivil_core::files::Entry;
use uxivil_core::hyprland::Window;
use uxivil_model::model::{file_key, window_key, Model, Msg, Quick};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::views::Spaced;
use crate::widgets::kit::{fit_mid_px, fit_px, fitted, icon, line, list_row_el, padded, text_px};

use super::super::grid::{cell_bg, hover_bg};

fn lead<'a>(glyph: &'a str, color: Color) -> Element<'a, Msg> {
    container(icon(glyph, l::ICON, color))
        .width(Length::Fixed(l::APPS_ROW_LEAD))
        .height(Length::Fixed(l::APPS_ROW_H))
        .align_x(Alignment::Start)
        .align_y(Alignment::Center)
        .into()
}

fn face<'a>(content: Element<'a, Msg>, msg: Msg, selected: bool, a: f32) -> Element<'a, Msg> {
    let body = button(container(content).height(Length::Fixed(l::APPS_ROW_H)).align_y(Alignment::Center))
        .width(Length::Fixed(l::CONTENT_W))
        .padding(0)
        .style(move |_, s| button::Style {
            background: Some(Background::Color(if selected {
                cell_bg(1.0, a)
            } else if matches!(s, button::Status::Hovered) {
                hover_bg(a)
            } else {
                Color::TRANSPARENT
            })),
            border: Border { radius: l::APPS_ROW_RADIUS.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(msg);
    padded(body.into())
}

fn one_line<'a>(glyph: &'a str, label: String, a: f32) -> Element<'a, Msg> {
    row![
        lead(glyph, t::on_surface_variant(a)),
        fitted(&label, l::APPS_ROW_NAME_W, l::TEXT, t::on_surface(a)),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn empty_tail<'a>() -> Element<'a, Msg> {
    Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into()
}

fn above<'a>(body: Element<'a, Msg>) -> Element<'a, Msg> {
    container(body).padding(Padding { bottom: l::APPS_EXTRA_GAP, ..Padding::ZERO }).into()
}

fn below<'a>(body: Element<'a, Msg>) -> Element<'a, Msg> {
    container(body).padding(Padding { top: l::APPS_EXTRA_GAP, ..Padding::ZERO }).into()
}

pub fn answer(m: &Model, a: f32) -> Element<'_, Msg> {
    super::super::presence(m, Key::AppsAnswer, false, a, |k| {
        let value = format!("= {}", m.launcher.answer_seen);
        let (expr_w, value_w) = l::answer_split(text_px(&value, l::TEXT));
        let content = row![
            container(line(fit_px(&m.launcher.expr_seen, expr_w, l::TEXT), l::TEXT, t::dim(k)).line_height(1.0)).width(Length::Fixed(expr_w)).clip(true),
            container(line(fit_px(&value, value_w, l::TEXT), l::TEXT, t::primary(k)).line_height(1.0))
                .width(Length::Fixed(value_w))
                .align_x(Alignment::End)
                .clip(true),
        ]
        .spacing(l::GAP_S)
        .align_y(Alignment::Center);
        above(face(content.into(), Msg::Submit, false, k))
    })
}

fn quick_glyph(quick: Option<&Quick>) -> &'static str {
    match quick {
        Some(Quick::Dir(_)) => icons::FOLDER,
        Some(Quick::Open(_)) => icons::APPS,
        _ => icons::TERMINAL,
    }
}

pub fn quick(m: &Model, a: f32) -> Element<'_, Msg> {
    super::super::presence(m, Key::AppsCommand, false, a, |k| {
        let content = one_line(quick_glyph(m.launcher.quick.as_ref()), m.launcher.quick_seen.clone(), k);
        above(face(content, Msg::Submit, false, k))
    })
}

fn file_row(entry: &Entry, selected: bool, a: f32) -> Element<'_, Msg> {
    let color = if entry.dir { t::primary(a) } else { t::on_surface_variant(a) };
    let title = line(fit_mid_px(&entry.name, l::APPS_ROW_NAME_W, l::TEXT), l::TEXT, t::on_surface(a)).line_height(1.0);
    list_row_el(lead(icons::file_kind(entry.kind), color), title.into(), empty_tail(), l::APPS_ROW_H, Some(Msg::FilesOpen(entry.path.clone())), selected, a)
}

thread_local! {
    static CLASS_ICONS: RefCell<HashMap<String, Option<image::Handle>>> = RefCell::new(HashMap::new());
}

fn class_icon(class: &str, apps: &[uxivil_core::apps::App]) -> Option<image::Handle> {
    if class.is_empty() {
        return None;
    }
    CLASS_ICONS.with(|c| {
        if let Some(found) = c.borrow().get(class) {
            return found.clone();
        }
        let px = uxivil_core::apps::ICON_PX;
        let found = uxivil_core::apps::icon_for(&uxivil_core::apps::class_icon_names(class, apps), px).map(|ic| image::Handle::from_rgba(ic.w, ic.h, ic.rgba));
        if found.is_some() || !apps.is_empty() {
            c.borrow_mut().insert(class.to_string(), found.clone());
        }
        found
    })
}

fn window_lead<'a>(class: &str, apps: &[uxivil_core::apps::App], a: f32) -> Element<'a, Msg> {
    let inner: Element<'a, Msg> = match class_icon(class, apps) {
        Some(h) => image(h).width(Length::Fixed(l::ICON)).height(Length::Fixed(l::ICON)).opacity(a).into(),
        None => icon(icons::WINDOW, l::ICON, t::on_surface_variant(a)),
    };
    container(inner)
        .width(Length::Fixed(l::APPS_ROW_LEAD))
        .height(Length::Fixed(l::APPS_ROW_H))
        .align_x(Alignment::Start)
        .align_y(Alignment::Center)
        .into()
}

fn window_row<'a>(w: &'a Window, apps: &[uxivil_core::apps::App], selected: bool, a: f32) -> Element<'a, Msg> {
    let title = line(fit_mid_px(&w.title, l::APPS_WIN_NAME_W, l::TEXT), l::TEXT, t::on_surface(a)).line_height(1.0);
    let tail = container(line(w.workspace_id.to_string(), l::TEXT_S, t::dim(a)).line_height(1.0))
        .width(Length::Fixed(l::APPS_WIN_TAIL))
        .align_x(Alignment::End)
        .clip(true);
    list_row_el(window_lead(&w.class, apps, a), title.into(), tail.into(), l::APPS_ROW_H, Some(Msg::WindowFocus(w.address.clone())), selected, a)
}

pub fn windows(m: &Model, a: f32) -> Element<'_, Msg> {
    super::super::presence(m, Key::AppsWindows, false, a, |k| {
        let mut body = Spaced::new(l::APPS_ROW_GAP);
        for w in &m.launcher.windows_seen {
            let selected = m.window_row_sel(&w.address);
            body = body.present(m, window_key(&w.address), k, move |rk| window_row(w, &m.launcher.apps, selected, rk));
        }
        below(body.into())
    })
}

pub fn files(m: &Model, a: f32) -> Element<'_, Msg> {
    super::super::presence(m, Key::AppsFiles, false, a, |k| {
        let mut body = Spaced::new(l::APPS_ROW_GAP);
        for entry in &m.launcher.files_seen {
            let selected = m.file_row_sel(&entry.path);
            body = body.present(m, file_key(&entry.path), k, move |rk| file_row(entry, selected, rk));
        }
        below(body.into())
    })
}

