use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::{container, image};
use iced::{Alignment, Color, Element, Length};
use uxivil_core::notify::Notif;
use uxivil_model::model::Msg;

thread_local! {
    static MASKS: RefCell<HashMap<u32, Option<image::Handle>>> = RefCell::new(HashMap::new());
}

pub fn tint(mask: &[u8], w: u32, h: u32, c: Color) -> Vec<u8> {
    let (r, g, b) = ((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8);
    let mut out = Vec::with_capacity(mask.len() * 4);
    for a in mask.iter().take((w * h) as usize) {
        out.extend_from_slice(&[r, g, b, *a]);
    }
    out
}

fn handle(it: &Notif, c: Color) -> Option<image::Handle> {
    MASKS.with(|cache| {
        if let Some(h) = cache.borrow().get(&it.id) {
            return h.clone();
        }
        let art = it.icon.as_ref();
        let made = art.map(uxivil_core::apps::mask).filter(|m| !m.is_empty()).map(|m| {
            let art = art.expect("icon");
            image::Handle::from_rgba(art.w, art.h, tint(&m, art.w, art.h, c))
        });
        cache.borrow_mut().insert(it.id, made.clone());
        made
    })
}

pub fn forget(alive: &[u32]) {
    MASKS.with(|c| c.borrow_mut().retain(|id, _| alive.contains(id)));
}

pub fn stencil<'a>(it: &Notif, size: f32, a: f32) -> Option<Element<'a, Msg>> {
    let h = handle(it, crate::theme::on_surface(1.0))?;
    Some(
        container(image(h).width(Length::Fixed(size)).height(Length::Fixed(size)).content_fit(iced::ContentFit::Contain).opacity(a))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into(),
    )
}
