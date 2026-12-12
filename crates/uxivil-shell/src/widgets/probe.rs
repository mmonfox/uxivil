use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::{Alignment, Element, Length, Size};
use uxivil_model::model::Msg;

use crate::sim::{diff, render};

#[derive(Clone, Copy)]
pub struct Ink {
    pub centre: f32,
    pub height: f32,
}

type Measured = HashMap<(String, u32), Option<Ink>>;

pub fn inked(key: (String, u32), width: u32, height: u32, face: impl FnOnce() -> Element<'static, Msg>) -> Option<Ink> {
    static CACHE: OnceLock<Mutex<Measured>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(Measured::new()));
    if let Some(hit) = uxivil_core::lock::held(cache).get(&key).copied() {
        return hit;
    }
    let value = rendered(face(), width, height);
    uxivil_core::lock::held(cache).insert(key, value);
    value
}

fn rendered(face: Element<'static, Msg>, width: u32, height: u32) -> Option<Ink> {
    let centred = iced::widget::container(face).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::Center);
    let mut canvas = render::Canvas::new(width, height, 1.0);
    let mut ui = iced_runtime::UserInterface::build(centred, Size::new(width as f32, height as f32), iced_runtime::user_interface::Cache::default(), canvas.renderer());
    let shot = canvas.present(&mut ui, iced::mouse::Cursor::Unavailable);
    let plain = render::backdrop(width, height);
    let (top, bottom) = diff::ink_span(&shot, 0..=width - 1, 0..=height - 1, |x, y| diff::luminance(&plain, x, y))?;
    Some(Ink { centre: (top + bottom) / 2.0, height: bottom - top })
}

