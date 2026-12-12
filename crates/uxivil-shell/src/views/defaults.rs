use iced::Element;
use uxivil_model::model::{Model, Msg, Role};
use uxivil_model::nav::Page;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{app_icon, chev, empty_line, icon, list_row, listing, radio_row, Row};
use crate::views::Spaced;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    match m.defaults.role {
        Some(role) => choices(m, role, a),
        None => roles(m, a),
    }
}

fn roles(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut col = Spaced::new(l::ROW_GAP);
    for row in m.default_rows() {
        let said = match (&row.app, row.choices) {
            (Some(name), _) => name.clone(),
            (None, 0) => "Nothing installed".to_string(),
            (None, _) => "Not set".to_string(),
        };
        let lead = icon(glyph(row.role), l::ICON, t::on_surface_variant(a));
        let mut r = Row::new(lead, l::ICON);
        if row.choices > 0 {
            r = r.tail(l::CHEVRON_W, chev(Msg::DefaultsOpen(row.role), a)).press(Some(Msg::DefaultsOpen(row.role)));
        }
        col = col.row(list_row(r, row.role.label(), &said, a));
    }
    listing(Page::Defaults.label(), Vec::new(), a, col.into(), Page::Defaults, m.paging.list.offset())
}

fn choices(m: &Model, role: Role, a: f32) -> Element<'_, Msg> {
    let chosen = m.default_chosen(role);
    let mut col = Spaced::new(l::ROW_GAP);
    let list = m.default_choices(role);
    if list.is_empty() {
        col = col.row(empty_line("Nothing installed that opens these", a));
    }
    for app in list {
        let on = chosen.as_deref() == Some(app.id.as_str());
        col = col.row(radio_row(app_icon(app, l::ICON, false, a), &app.name, on, Msg::DefaultsPick(role, app.id.clone()), a));
    }
    listing(role.label(), Vec::new(), a, col.into(), Page::Defaults, m.paging.list.offset())
}

fn glyph(role: Role) -> &'static str {
    match role {
        Role::Terminal => icons::TERMINAL,
        Role::Browser => icons::WINDOW,
        Role::Mail => icons::MESSAGE,
        Role::Files => icons::FOLDER,
        Role::Image => icons::FILE_IMAGE,
        Role::Vector => icons::FILE_IMAGE,
        Role::Video => icons::FILE_VIDEO,
        Role::Audio => icons::FILE_AUDIO,
        Role::Text => icons::FILE_TEXT,
        Role::Pdf => icons::FILE_PDF,
    }
}
