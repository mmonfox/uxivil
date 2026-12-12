use iced::widget::container;
use iced::{Alignment, Element, Length};
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg};
use uxivil_model::presence::{id_of, Key};

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{empty, fit_mid_px, ibtn_tip_sized, icon, line, list_row_el, listing, pill_button, swipeable, Pictures};

use super::{aired, presence, Spaced};

thread_local! {
    static THUMBS: Pictures<String> = Pictures::default();
}

pub fn forget(entries: &[String]) {
    THUMBS.with(|p| p.keep(|e| entries.contains(e)));
}

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    listing("Clipboard", vec![clear(m, a)], a, body(m, a), Page::Clipboard, m.paging.list.offset())
}

fn clear(m: &Model, a: f32) -> Element<'_, Msg> {
    let k = m.presences.k(Key::ClipClear);
    if k <= 0.0 {
        return ibtn_tip_sized(icons::CLEAR_ALL, l::ICON, l::ICON_BTN, "Clear all", (!m.clip_empty()).then_some(Msg::ClipClear), a, false);
    }
    let (out_a, in_a) = crate::widgets::swap_alphas(k);
    let ask = pill_button(line("Clear?", l::TEXT, t::error(a * in_a)).line_height(1.0).into(), Some(Msg::ClipClear), a, 0.0);
    let icon_face = ibtn_tip_sized(icons::CLEAR_ALL, l::ICON, l::ICON_BTN, "Clear all", Some(Msg::ClipClear), a * out_a, true);
    crate::widgets::Transition::new(Some(icon_face), ask, k, 0.0, 0.0).into()
}

fn body(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut col = Spaced::new(l::ROW_GAP);
    col = col.present(m, Key::ClipEmpty, a, |k| empty(icons::CLIPBOARD, "Nothing copied yet", k));
    for i in 0..=m.board.entries.len() {
        for (id, (at, raw)) in m.board.leaving.iter() {
            if *at == i {
                col = clip_row(m, col, None, *id, raw.clone(), a);
            }
        }
        if let Some(raw) = m.board.entries.get(i).cloned() {
            col = clip_row(m, col, Some(i), id_of(&raw), raw, a);
        }
    }
    col.into()
}

fn clip_row<'a>(m: &'a Model, list: Spaced<'a>, row: Option<usize>, id: u64, raw: String, a: f32) -> Spaced<'a> {
    let air = list.air();
    let shown = presence(m, Key::ClipEntry(id), false, a, move |k| aired(air, entry_row(m, row, id, &raw, m.clip_shown(&raw), k)));
    list.push(m.presences.k(Key::ClipEntry(id)), shown)
}

fn lead_face<'a>(m: &Model, entry: &str, a: f32) -> Element<'a, Msg> {
    if let Some(thumb) = m.clip_picture(entry).and_then(|p| p.thumb.as_ref()) {
        let h = THUMBS.with(|p| p.handle(&entry.to_string(), thumb));
        return iced::widget::image(h).width(Length::Fixed(l::ICON)).height(Length::Fixed(l::ICON)).opacity(a).into();
    }
    let glyph = if uxivil_core::clipboard::is_image(entry) { icons::FILE_IMAGE } else { icons::CLIPBOARD };
    icon(glyph, l::ICON, t::on_surface_variant(a)).into()
}

fn entry_row<'a>(m: &'a Model, row: Option<usize>, id: u64, raw: &str, shown: String, a: f32) -> Element<'a, Msg> {
    let k = m.presences.k(Key::ClipRow(id));
    let cross: Element<'_, Msg> = if k <= 0.0 || row.is_none() {
        container(iced::widget::Space::new(Length::Fixed(l::CLIP_TAIL), Length::Fixed(l::CLIP_ROW_H))).into()
    } else {
        ibtn_tip_sized(icons::CLOSE, l::ICON_S, l::CLIP_ACTION, "Remove", Some(Msg::ClipRemove(id)), a * k, true)
    };
    let dx = m.clip_dx(id);
    let a = l::swipe_alpha(dx) * a;
    let title = line(fit_mid_px(&shown, l::CLIP_TEXT_W, l::TEXT), l::TEXT, t::on_surface(a)).line_height(1.0);
    let lead = container(lead_face(m, raw, a))
        .width(Length::Fixed(l::CLIP_LEAD))
        .height(Length::Fixed(l::CLIP_ROW_H))
        .align_x(Alignment::Start)
        .align_y(Alignment::Center);
    let tail = container(cross).width(Length::Fixed(l::CLIP_TAIL)).height(Length::Fixed(l::CLIP_ROW_H)).align_x(Alignment::End).align_y(Alignment::Center);
    let press = row.map(|_| Msg::ClipPick(raw.to_string()));
    let selected = row.is_some_and(|r| m.list_at(Page::Clipboard) == Some(r));
    let face = list_row_el(lead.into(), title.into(), tail.into(), l::CLIP_ROW_H, press, selected, a);
    match row {
        Some(_) => {
            let hovered = crate::widgets::Hover::new(face, move |over| Msg::ClipHover(id, over));
            swipeable(hovered.into(), dx, move |x| Msg::ClipDragStart(id, x), Msg::ClipDragMove, Msg::ClipDragEnd)
        }
        None => face,
    }
}
