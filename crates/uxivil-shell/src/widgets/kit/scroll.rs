use iced::Element;
use uxivil_model::model::Msg;
use uxivil_model::nav::Page;

use crate::layout as l;
use crate::theme as t;

pub fn wheel_px(d: iced::mouse::ScrollDelta) -> f32 {
    match d {
        iced::mouse::ScrollDelta::Lines { y, .. } => y * uxivil_model::model::WHEEL_PX,
        iced::mouse::ScrollDelta::Pixels { y, .. } => y,
    }
}

pub fn scroll<'a>(body: Element<'a, Msg>, page: Page, offset: f32) -> Element<'a, Msg> {
    scroll_in(body, page, offset, l::LIST_MAX)
}

pub fn scroll_in<'a>(body: Element<'a, Msg>, page: Page, offset: f32, height: f32) -> Element<'a, Msg> {
    crate::widgets::Viewport::new(body, offset, height, l::SCROLL_SPILL, t::on_surface_variant(0.45), Msg::Wheel, Msg::ScrollTo, move |h| Msg::ListContent(page, h)).into()
}
