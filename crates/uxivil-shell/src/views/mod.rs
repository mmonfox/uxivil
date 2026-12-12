pub mod apps;
pub mod audio;
pub mod bluetooth;
pub mod calendar;
pub mod clipboard;
pub mod defaults;
pub mod emoji;
pub mod files;
mod grid;
pub mod color;
pub mod input;
pub mod keyboard;
pub mod notif;
pub mod notif_apps;
pub mod pill;
pub mod popups;
pub mod power;
pub mod root;
pub mod settings;
pub mod shell;
pub mod sources;
pub mod tiles;
pub mod timer;
pub mod tray;
pub mod wall;
pub mod wifi;

use iced::widget::{container, Column, Space};
use iced::{Element, Length, Padding};
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;
use uxivil_model::presence::Key;

use crate::widgets::kit::content_alpha;

pub use shell::{auth_dialog_h, shell};

pub const SEARCH_ID: &str = "apps-search";
pub const PASSWORD_ID: &str = "wifi-password";
pub const CAL_ADD_ID: &str = "cal-add";
pub const CAL_ACCOUNT_ID: &str = "cal-account";
pub const EMOJI_SEARCH_ID: &str = "emoji-search";
pub const FILES_SEARCH_ID: &str = "files-search";
pub const REPLY_ID: &str = "notif-reply";
pub const TIMER_ID: &str = "timer-draft";
pub const AUTH_ID: &str = "auth-answer";

pub fn field_id(field: uxivil_model::model::Field) -> &'static str {
    use uxivil_model::model::Field;
    match field {
        Field::Search => SEARCH_ID,
        Field::Password => PASSWORD_ID,
        Field::Auth => AUTH_ID,
        Field::CalAdd => CAL_ADD_ID,
        Field::CalAccount => CAL_ACCOUNT_ID,
        Field::Files => FILES_SEARCH_ID,
        Field::Emoji => EMOJI_SEARCH_ID,
        Field::Reply => REPLY_ID,
        Field::Timer => TIMER_ID,
    }
}

pub fn forget(m: &Model) {
    let alive: Vec<u32> = m.notif.items.iter().map(|n| n.id).collect();
    popups::forget(&alive);
    crate::widgets::kit::forget(&alive);
    let tray: Vec<&str> = m.tray.feed.items.iter().map(|i| i.id.as_str()).collect();
    tray::forget(&tray);
    clipboard::forget(&m.board.entries);
}

pub fn list_view(m: &Model) -> f32 {
    match m.nav.page() {
        Some(Page::Emoji) => crate::layout::emoji_list_h(emoji::rails(m)),
        _ => crate::layout::LIST_MAX,
    }
}

pub fn compose(a: f32, k: f32) -> f32 {
    a * content_alpha(k.clamp(0.0, 1.0))
}

pub fn presence<'a>(m: &Model, key: Key, horizontal: bool, a: f32, build: impl FnOnce(f32) -> Element<'a, Msg>) -> Element<'a, Msg> {
    let k = m.presences.k(key);
    if k <= 0.0 {
        return Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into();
    }
    crate::widgets::presence(build(compose(a, k)), k, horizontal, m.presences.entering(key))
}

pub fn presence_px(m: &Model, key: Key, natural: f32) -> f32 {
    let size = crate::widgets::presence::extent(m.presences.k(key), iced::Size::new(natural, 0.0), crate::widgets::presence::Orientation::Horizontal, m.presences.entering(key));
    size.width
}

pub struct Spaced<'a> {
    rows: Column<'a, Msg>,
    gap: f32,
    above: f32,
}

impl<'a> Spaced<'a> {
    pub fn new(gap: f32) -> Self {
        Self { rows: Column::new(), gap, above: 0.0 }
    }

    pub fn air(&self) -> f32 {
        self.gap * self.above
    }

    pub fn push(mut self, k: f32, row: impl Into<Element<'a, Msg>>) -> Self {
        self.rows = self.rows.push(row);
        self.above = self.above.max(k.clamp(0.0, 1.0));
        self
    }

    pub fn row(self, row: impl Into<Element<'a, Msg>>) -> Self {
        let air = self.air();
        self.push(1.0, aired(air, row.into()))
    }

    pub fn present(self, m: &Model, key: Key, a: f32, build: impl FnOnce(f32) -> Element<'a, Msg>) -> Self {
        let air = self.air();
        self.push(m.presences.k(key), presence(m, key, false, a, move |k| aired(air, build(k))))
    }
}

impl<'a> From<Spaced<'a>> for Element<'a, Msg> {
    fn from(s: Spaced<'a>) -> Self {
        s.rows.into()
    }
}

pub fn aired(air: f32, row: Element<'_, Msg>) -> Element<'_, Msg> {
    container(row).padding(Padding { top: air, ..Padding::ZERO }).into()
}

pub fn billed(gap: f32, rows: impl IntoIterator<Item = (f32, f32)>) -> f32 {
    let mut above = 0.0f32;
    let mut h = 0.0;
    for (k, body) in rows {
        let k = k.clamp(0.0, 1.0);
        h += k * (body + gap * above);
        above = above.max(k);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_alpha_gates_a_presence() {
        assert_eq!(compose(0.0, 1.0), 0.0);
        assert_eq!(compose(1.0, 0.0), 0.0);
        assert_eq!(compose(1.0, 1.0), 1.0);
        assert!((compose(0.5, 0.5) - 0.25).abs() < 1e-6);
        let mut last = -1.0;
        for i in 0..=40 {
            let v = compose(0.7, i as f32 / 40.0);
            assert!(v >= last && v <= 0.7 + 1e-6);
            last = v;
        }
    }

    fn block(h: f32) -> Element<'static, Msg> {
        container(Space::new(Length::Fill, Length::Fixed(h))).style(|_| container::Style { background: Some(iced::Color::WHITE.into()), ..Default::default() }).into()
    }

    fn inked_runs(list: Spaced<'static>) -> Vec<(u32, u32)> {
        let (w, h) = (40u32, 80u32);
        let mut canvas = crate::sim::render::Canvas::new(w, h, 1.0);
        let body: Element<'static, Msg> = container(list).width(Length::Fill).height(Length::Fill).into();
        let mut ui = iced_runtime::UserInterface::build(body, iced::Size::new(w as f32, h as f32), iced_runtime::user_interface::Cache::default(), canvas.renderer());
        let shot = canvas.present(&mut ui, iced::mouse::Cursor::Unavailable);
        let plain = crate::sim::render::backdrop(w, h);
        let lit = |y: u32| crate::sim::diff::luminance(&shot, w / 2, y).abs_diff(crate::sim::diff::luminance(&plain, w / 2, y)) > 40;
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for y in 0..h {
            if !lit(y) {
                continue;
            }
            match runs.last_mut() {
                Some(run) if run.1 + 1 == y => run.1 = y,
                _ => runs.push((y, y)),
            }
        }
        runs
    }

    fn hidden() -> Element<'static, Msg> {
        Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into()
    }

    #[test]
    fn a_row_that_is_not_there_costs_its_list_no_gap_and_a_leaving_one_takes_its_gap_along() {
        let list = Spaced::new(4.0).push(0.0, hidden()).row(block(10.0)).push(0.0, hidden()).row(block(10.0)).push(0.0, hidden());
        assert_eq!(inked_runs(list), vec![(0, 9), (14, 23)], "hidden rows above, between and below leave no hole: the first row sits at the top and the next one gap under it");
        let air = 4.0 * 0.0;
        let leaving = crate::widgets::presence(aired(air, block(10.0)), 0.5, false, false);
        let list = Spaced::new(4.0).push(0.5, leaving).row(block(10.0));
        assert_eq!(inked_runs(list), vec![(0, 4), (7, 16)], "a row half gone above another gives up half of the gap under it as well as half of itself");
        let arriving = |list: Spaced<'static>| {
            let air = list.air();
            list.push(0.5, crate::widgets::presence(aired(air, block(10.0)), 0.5, false, true))
        };
        let list = arriving(Spaced::new(4.0).row(block(10.0)));
        assert_eq!(inked_runs(list), vec![(0, 9), (14, 16)], "a row half arrived below bills the list half of its gap and its body together, inside its own presence, so the list is 17 px and never a whole gap ahead of it");
        assert_eq!(billed(4.0, [(0.0, 7.0), (1.0, 10.0), (0.0, 7.0), (1.0, 10.0), (0.0, 7.0)]), 24.0, "what a list bills is what it draws: the first case ends at 24");
        assert_eq!(billed(4.0, [(0.5, 10.0), (1.0, 10.0)]), 17.0, "the second at 17");
        assert_eq!(billed(4.0, [(1.0, 10.0), (0.5, 10.0)]), 17.0, "and the third at 17");
    }
}
