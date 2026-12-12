use iced::widget::{container, image};
use iced::{Alignment, Element, Length};
use uxivil_core::apps::App;
use uxivil_model::model::Msg;

use super::letter;

thread_local! {
    static ICONS: super::Pictures<String> = super::Pictures::default();
}

fn handle(app: &App) -> Option<image::Handle> {
    let ic = app.icon_rgba.as_ref()?;
    Some(ICONS.with(|p| p.handle(&app.id, ic)))
}

pub fn app_icon<'a>(app: &'a App, side: f32, selected: bool, a: f32) -> Element<'a, Msg> {
    let inner: Element<'a, Msg> = match handle(app) {
        Some(h) => image(h).width(Length::Fixed(side)).height(Length::Fixed(side)).opacity(a).into(),
        None => letter(&app.name, crate::layout::letter_side(side), selected, a),
    };
    container(inner).width(Length::Fixed(side)).height(Length::Fixed(side)).align_x(Alignment::Center).align_y(Alignment::Center).into()
}
