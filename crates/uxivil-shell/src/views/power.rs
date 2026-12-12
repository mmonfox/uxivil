use iced::Element;
use uxivil_model::model::{Model, Msg, PowerAction};
use uxivil_model::nav::Page;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{screen, icon, list_row, Row};
use crate::views::Spaced;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut list = Spaced::new(l::ROW_GAP);
    for (act, glyph, sub) in [
        (PowerAction::Lock, icons::LOCK, "Lock the session"),
        (PowerAction::Sleep, icons::SLEEP, "Suspend to memory"),
        (PowerAction::Restart, icons::RESTART, "Close everything and reboot"),
        (PowerAction::PowerOff, icons::POWER, "Close everything and shut down"),
    ]
    .into_iter()
    .filter(|(act, _, _)| m.power_available(*act))
    {
        let warn = matches!(act, PowerAction::Restart | PowerAction::PowerOff);
        let lead = icon(glyph, l::ICON, if warn { t::error(a) } else { t::on_surface_variant(a) });
        list = list.row(list_row(Row::new(lead, l::ICON).press(Some(Msg::Power(act))), act.label(), sub, a));
    }
    screen("Power", Page::Power, Vec::new(), a, list.into())
}
