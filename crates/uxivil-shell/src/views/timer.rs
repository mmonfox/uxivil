use iced::widget::{column, container, row, text_input, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_model::model::{Model, Msg, PRESETS};
use uxivil_model::nav::Page;
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{empty, field, header, ibtn_tip_sized, line, padded, scroll, segmented_in};

use super::presence;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let right = vec![presence(m, Key::TimerClear, false, a, |ka| {
        ibtn_tip_sized(icons::CLEAR_ALL, l::ICON_S, l::ICON_BTN, "Cancel every timer", Some(Msg::TimerCancelAll), ka, true)
    })];
    column![
        header("Timer", Page::Timer, right, a),
        Space::new(Length::Fixed(0.0), Length::Fixed(l::HEADER_GAP)),
        padded(draft(m, a)),
        padded(presets(a)),
        scroll(padded(running(m, a)), Page::Timer, m.paging.list.offset()),
    ]
    .into()
}

fn draft(m: &Model, a: f32) -> Element<'_, Msg> {
    let input = field("25, 1h30, or \"tea 10\"", &m.timer.draft, a)
        .id(text_input::Id::new(super::TIMER_ID))
        .on_input(Msg::TimerDraft)
        .on_submit(Msg::TimerSubmit);
    container(container(input).width(Length::Fill).height(Length::Fixed(l::TIMER_FIELD_H)).align_y(Alignment::Center))
        .padding(Padding { bottom: l::HEADER_GAP, ..Padding::ZERO })
        .into()
}

fn presets<'a>(a: f32) -> Element<'a, Msg> {
    let items: Vec<(String, Msg)> = PRESETS.into_iter().map(|minutes| (format!("{minutes} min"), Msg::TimerPreset(minutes))).collect();
    segmented_in(items, None, Some(l::TIMER_SEG_W), true, a)
}

fn running(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut col = column![].width(Length::Fill);
    for r in m.timer_rows() {
        col = col.push(timer_row(m, r, a));
    }
    col.push(presence(m, Key::TimerEmpty, false, a, |ka| empty(icons::HOURGLASS, "No timer running", ka))).into()
}

fn timer_row<'a>(m: &'a Model, r: &uxivil_model::model::Running, a: f32) -> Element<'a, Msg> {
    let (id, label, clock, k, going) = (r.id, r.label(), uxivil_model::model::clock_text(r.left), r.progress(), r.running());
    presence(m, Key::TimerRow(id), false, a, move |ka| {
        let head = row![
            container(line(label.clone(), l::TEXT, t::on_surface(ka)).line_height(1.0)).width(Length::Fill).clip(true),
            container(line(clock.clone(), l::TIMER_ROW_CLOCK, t::on_surface(ka)).line_height(1.0)).align_y(Alignment::Center),
            ibtn_tip_sized(if going { icons::PAUSE } else { icons::PLAY }, l::ICON, l::ICON_BTN, if going { "Pause" } else { "Resume" }, Some(Msg::TimerToggle(id)), ka, false),
            ibtn_tip_sized(icons::CLOSE, l::ICON, l::ICON_BTN, "Cancel timer", Some(Msg::TimerCancel(id)), ka, true),
        ]
        .spacing(l::GAP_XS)
        .align_y(Alignment::Center);
        let body = column![container(head).height(Length::Fixed(l::TIMER_ROW_H)).align_y(Alignment::Center), track(k, ka)].spacing(l::GAP_XS);
        container(body).padding(Padding { top: l::TIMER_GAP, ..Padding::ZERO }).into()
    })
}

fn track<'a>(k: f32, a: f32) -> Element<'a, Msg> {
    let run = (k.clamp(0.0, 1.0) * l::CONTENT_W).round();
    let fill_radius = l::bar_radius(l::TIMER_TRACK_H, run);
    let fill = container(Space::new(Length::Fixed(run), Length::Fixed(l::TIMER_TRACK_H))).style(move |_| container::Style {
        background: Some(Background::Color(t::primary(a))),
        border: Border { radius: fill_radius.into(), ..Default::default() },
        ..Default::default()
    });
    container(row![fill].align_y(Alignment::Center))
        .width(Length::Fill)
        .height(Length::Fixed(l::TIMER_TRACK_H))
        .style(move |_| container::Style {
            background: Some(Background::Color(t::secondary_container(a))),
            border: Border { radius: (l::TIMER_TRACK_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}
