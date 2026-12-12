use iced::widget::{column, container, row};
use iced::{Alignment, Element, Length};
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg, Which};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{empty, fit_px, ibtn, icon, line, listing, radio_row, section};
use crate::widgets::slider::Slider;

use super::Spaced;

const STREAM_TEXT_PX: f32 = l::CONTENT_W - l::ICON_BTN - l::GAP_S;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    if !m.audio.available {
        return listing("Audio", Vec::new(), a, empty(icons::ALERT, "Audio is unreachable", a), Page::Audio, m.paging.list.offset());
    }
    let mut list = Spaced::new(l::ROW_GAP).row(section("Output", a));
    for n in &m.audio.sinks {
        list = list.row(radio_row(icon(icons::audio_node(&n.name), l::ICON, t::faint(a)), &n.name, n.default, Msg::SetDefaultNode(n.id), a));
    }
    list = list.present(m, Key::AudioApps, a, |k| section("Apps", k));
    for s in &m.audio.streams {
        let id = s.id;
        list = list.present(m, Key::Stream(id), a, move |k| {
            let body = column![
                line(fit_px(&s.name, STREAM_TEXT_PX, l::TEXT_S), l::TEXT_S, t::on_surface_variant(k)).line_height(1.0),
                Slider::new(s.volume as f32 / 100.0, k, false, move |v| Msg::Drag(Which::Stream, id, v), move |v| Msg::Release(Which::Stream, id, v)).view(),
            ];
            container(row![ibtn(icons::volume(s.volume, s.muted), Msg::StreamMute(id), k, false), container(body).width(Length::Fill)].spacing(l::GAP_S).align_y(Alignment::Center))
                .padding([0.0, l::LIST_PAD])
                .into()
        });
    }
    listing("Audio", Vec::new(), a, list.into(), Page::Audio, m.paging.list.offset())
}
