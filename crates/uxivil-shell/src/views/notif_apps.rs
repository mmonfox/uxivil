use iced::Element;
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;
use uxivil_model::presence::{id_of, Key};

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::views::Spaced;
use crate::widgets::kit::{empty, icon, list_row, listing, switch, Row};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut list = Spaced::new(l::ROW_GAP);
    list = list.present(m, Key::NotifAppsEmpty, a, |k| empty(icons::BELL, "No apps have notified yet", k));
    for app in m.notified_apps() {
        list = list.row(app_row(m, &app, a));
    }
    listing(Page::NotifApps.label(), Vec::new(), a, list.into(), Page::NotifApps, m.paging.list.offset())
}

fn app_row<'a>(m: &Model, app: &str, a: f32) -> Element<'a, Msg> {
    let id = id_of(app);
    let allowed = 1.0 - m.presences.k(Key::AppMuted(id));
    let tail = switch(allowed, Msg::ToggleMuted(app.to_string()), a);
    list_row(Row::new(icon(icons::BELL, l::ICON, t::on_surface_variant(a)), l::ICON).tail(l::SWITCH_W, tail), app, "", a)
}
