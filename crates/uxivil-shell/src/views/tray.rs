use crate::widgets::Hover;
use crate::views::Spaced;
use iced::widget::{image, row, Space};
use iced::{Element, Length};
use uxivil_core::apps::Icon;
use uxivil_core::tray::MenuEntry;
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{empty, icon, list_row, listing, Pictures, Row};

thread_local! {
    static ICONS: Pictures<String> = Pictures::default();
}

pub fn handle(id: &str, icon: &Icon) -> image::Handle {
    ICONS.with(|p| p.handle(&id.to_string(), icon))
}

pub fn forget(alive: &[&str]) {
    ICONS.with(|p| p.keep(|id| alive.contains(&id.as_str())));
}

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut col = Spaced::new(l::ROW_GAP);
    let entries = m.tray_menu_entries();
    if m.tray_menu_known_empty() {
        col = col.row(empty(icons::TRAY, "Nothing to choose", a));
    }
    if let Some((id, _)) = &m.tray.menu {
        for e in entries {
            col = col.row(entry(m, id, e, a));
        }
    }
    listing(m.tray_menu_title(), Vec::new(), a, col.into(), Page::Tray, m.paging.list.offset())
}

fn entry<'a>(m: &Model, id: &str, e: &'a MenuEntry, a: f32) -> Element<'a, Msg> {
    if e.separator {
        return Space::new(Length::Fill, Length::Fixed(l::ROW_GAP_V)).into();
    }
    let a = if e.enabled { a } else { a * l::LAYOUT_DIM_OFF };
    let indent = e.depth as f32 * l::GAP_S;
    let mark: Element<'a, Msg> = match e.toggle {
        Some(true) => icon(icons::CHECK, l::ICON, t::primary(a)),
        _ => Space::new(Length::Fixed(l::ICON), Length::Fixed(l::ICON)).into(),
    };
    let lead = row![Space::new(Length::Fixed(indent), Length::Fixed(1.0)), mark];
    let press = e.enabled.then(|| Msg::TrayMenuClick(id.to_string(), e.id));
    let seat = Row::new(lead.into(), l::ICON + indent).press(press).selected(m.hover.menu == Some(e.id));
    let row = e.id;
    Hover::new(list_row(seat, &e.label, "", a), move |over| Msg::MenuHover(row, over)).into()
}
