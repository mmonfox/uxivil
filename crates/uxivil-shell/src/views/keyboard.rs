use iced::Element;
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{screen, empty, icon, line, list_row, Row};
use crate::views::Spaced;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    if m.kb.layouts.is_empty() {
        return screen("Keyboard layout", Page::Kb, Vec::new(), a, empty(icons::KEYBOARD, "No keyboard layouts found", a));
    }
    let mut list = Spaced::new(l::ROW_GAP);
    for (i, layout) in m.kb.layouts.iter().enumerate() {
        let on = i == m.kb.index;
        let sub = if layout.variant.is_empty() { format!("xkb {}", layout.code) } else { format!("xkb {} {}", layout.code, layout.variant) };
        list = list.row(list_row(
            Row::new(icon(if on { icons::RADIO_ON } else { icons::RADIO_OFF }, l::ICON, if on { t::primary(a) } else { t::on_surface_variant(a) }), l::ICON)
                .tail(l::KB_BADGE_W, line(layout.badge(), l::TEXT_S, t::on_surface_variant(a)).line_height(1.0).into())
                .press((!on).then_some(Msg::KbSwitch(i)))
                .selected(on),
            &layout.name(),
            &sub,
            a,
        ));
    }
    screen("Keyboard layout", Page::Kb, Vec::new(), a, list.into())
}
