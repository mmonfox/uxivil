use iced::Element;
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{empty, icon, listing, radio_row};

use super::Spaced;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    if !m.audio.available {
        return listing("Microphone", Vec::new(), a, empty(icons::ALERT, "Audio is unreachable", a), Page::Input, m.paging.list.offset());
    }
    let mut list = Spaced::new(l::ROW_GAP);
    list = list.present(m, Key::AudioInputEmpty, a, |k| empty(icons::MIC_OFF, "No microphones", k));
    for n in &m.audio.sources {
        list = list.row(radio_row(icon(icons::MIC, l::ICON, t::faint(a)), &n.name, n.default, Msg::SetDefaultNode(n.id), a));
    }
    listing("Microphone", Vec::new(), a, list.into(), Page::Input, m.paging.list.offset())
}
