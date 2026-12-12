use iced::widget::{column, container, row, text_input, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_core::caldav::{Field, Provider, ALL};
use uxivil_model::model::{CalRow, Model, Msg, Probe};
use uxivil_model::nav::Page;
use uxivil_model::presence::{id_of, Key};

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{
    cta, drag_rows, ibtn_tip, ibtn_tip_sized, icon, line, list_row, listing, padded, pill_button_padded, section, section_air, switch, tile, tile_fg, DragRow, Row, TileFace,
};
use crate::widgets::Hover;

use super::presence;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let adding = m.cal.account.is_some();
    let mut right = vec![];
    if !m.caldav_accounts().is_empty() {
        right.push(ibtn_tip(icons::REFRESH, "Sync now", Msg::CalRefresh, a, false));
    }
    right.push(ibtn_tip(if adding { icons::CLOSE } else { icons::PLUS }, if adding { "Cancel" } else { "Add a calendar" }, Msg::CalAccountOpen, a, false));

    let rows = m.calendar_rows();
    let held = m.cal.rows.dragging();
    let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    let drawn: Vec<DragRow<'_>> = rows
        .iter()
        .map(|r| DragRow { y: m.cal.rows.y(&names, &r.name), held: held.as_deref() == Some(r.name.as_str()), el: calendar_row(m, r, a) })
        .collect();
    let body = column![
        chooser(m, a),
        section_air("Calendars", l::LIST_PAD, l::GAP_S, a),
        drag_rows(drawn, l::CAL_SOURCE_PITCH, m.cal.rows.lift_k(), Msg::CalGrab, Msg::CalCursor, Msg::CalDrop),
    ];
    listing("Calendars", right, a, body.into(), Page::CalSources, m.paging.list.offset())
}

fn bead<'a>(name: &str, shown: bool, a: f32) -> Element<'a, Msg> {
    let color = if shown { t::calendar(name, a) } else { t::faint(a) };
    let dot = container(Space::new(Length::Fixed(l::CAL_BEAD), Length::Fixed(l::CAL_BEAD))).style(move |_| container::Style {
        background: Some(Background::Color(color)),
        border: Border { radius: (l::CAL_BEAD / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    container(dot).width(Length::Fixed(l::ICON)).height(Length::Fixed(l::ICON)).align_x(Alignment::Center).align_y(Alignment::Center).into()
}

fn cal_tail_w(r: &CalRow) -> f32 {
    let account = 2.0 * (l::ICON_BTN_S + l::GAP_XS);
    l::SWITCH_W + if r.account.is_some() { account } else { 0.0 }
}

fn calendar_row<'a>(m: &Model, r: &CalRow, a: f32) -> Element<'a, Msg> {
    let id = id_of(&r.name);
    let mut tail = row![].spacing(l::GAP_XS).align_y(Alignment::Center);
    if r.account.is_some() {
        let name = r.account.clone().unwrap_or_default();
        let edited = name.clone();
        tail = tail.push(presence(m, Key::CalEdit(id), true, a, move |k| {
            ibtn_tip_sized(icons::PENCIL, l::ICON_S, l::ICON_BTN_S, "Edit account", Some(Msg::CalAccountEdit(edited.clone())), k, false)
        }));
        tail = tail.push(presence(m, Key::CalRemove(id), true, a, move |k| {
            ibtn_tip_sized(icons::CLOSE, l::ICON_S, l::ICON_BTN_S, "Remove account", Some(Msg::CalRemove(name.clone())), k, true)
        }));
    }
    tail = tail.push(switch(m.presences.k(Key::CalShown(id)), Msg::CalShown(r.name.clone()), a));
    let lead = bead(&r.name, r.shown, a);
    let aim = r.writable.then(|| Msg::CalAim(r.name.clone()));
    let el = list_row(Row::new(lead, l::CAL_LEAD_W).tail(cal_tail_w(r), tail.into()).height(l::CAL_SOURCE_ROW_H).press(aim), &r.name, &r.sub, a);
    Hover::new(el, move |over| Msg::CalHoverRow(id, over)).into()
}

fn chooser(m: &Model, a: f32) -> Element<'_, Msg> {
    presence(m, Key::CalAccount, false, a, move |ia| {
        let form = m.cal.account.clone().unwrap_or_default();
        let heading = match &form.editing {
            Some(name) => format!("Edit {name}"),
            None => "Add a calendar".to_string(),
        };
        let mut col = column![section(&heading, ia)];
        if form.editing.is_none() {
            let mut grid = column![].spacing(l::TILE_GAP);
            for chunk in ALL.chunks(l::PROVIDER_COLS) {
                let mut r = row![].spacing(l::TILE_GAP);
                for p in chunk {
                    r = r.push(card(*p, form.provider == Some(*p), ia));
                }
                grid = grid.push(r);
            }
            col = col.push(padded(grid.into()));
        }
        col = col.push(presence(m, Key::CalProvider, false, ia, |k| details(m, k)));
        col.into()
    })
}

fn card<'a>(p: Provider, on: bool, a: f32) -> Element<'a, Msg> {
    let on = if on { 1.0 } else { 0.0 };
    let face = TileFace { width: l::PROVIDER_CELL, height: l::PROVIDER_H, on, alpha: a, label_w: l::PROVIDER_CELL, label_box: l::PROVIDER_CELL, span: 1.0, stacked: true, focus: false };
    let glyph = icon(icons::provider(p), l::PROVIDER_ICON, tile_fg(on, a));
    tile(face, glyph, Some(p.name().to_string()), p.name(), Msg::CalPick(p), None)
}

fn details<'a>(m: &'a Model, a: f32) -> Element<'a, Msg> {
    let form = m.cal.account.clone().unwrap_or_default();
    let Some(provider) = form.provider else { return Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into() };
    let mut col = column![].spacing(l::GAP_XS);
    if !provider.note().is_empty() {
        col = col.push(note(provider.note(), a));
    }
    for (n, which) in provider.fields().iter().enumerate() {
        col = col.push(field_row(provider, *which, form.value(*which).to_string(), n == 0, form.editing.is_some(), a));
    }
    let mut foot = row![].spacing(l::GAP_XS).align_y(Alignment::Center);
    if provider.probes() {
        foot = foot.push(check_pill(form.checkable().then_some(Msg::CalProbeRun), a));
    }
    if form.addable() {
        let label = if form.editing.is_some() { "Save" } else { "Add" };
        foot = foot.push(cta(label, Msg::CalAccountSave, a));
    }
    if let Some(said) = form.probe.said() {
        let color = if form.probe.bad() { t::error(a) } else { t::dim(a) };
        let mut said_row = row![].spacing(l::GAP_XS).align_y(Alignment::Center);
        if matches!(form.probe, Probe::Found(_)) {
            said_row = said_row.push(icon(icons::CHECK, l::BADGE_ICON, color));
        }
        said_row = said_row.push(line(said.to_string(), l::TEXT_S, color).line_height(1.2));
        foot = foot.push(container(said_row).height(Length::Fixed(l::CAL_ADD_H)).align_y(Alignment::Center));
    }
    if provider.addable() {
        col = col.push(foot);
    }
    container(col).padding(Padding { top: l::GAP_XS, right: l::PAD, bottom: l::GAP_XS, left: l::PAD }).into()
}

fn note<'a>(text: &'a str, a: f32) -> Element<'a, Msg> {
    container(line(text, l::TEXT_S, t::on_surface_variant(a)).line_height(1.3).wrapping(iced::widget::text::Wrapping::Word))
        .width(Length::Fixed(l::CONTENT_W))
        .into()
}

fn field_row<'a>(provider: Provider, which: Field, value: String, first: bool, editing: bool, a: f32) -> Element<'a, Msg> {
    let secret = which == Field::Secret;
    let hint = if secret && editing { "Unchanged" } else { provider.hint(which) };
    let mut input = crate::widgets::kit::field(hint, &value, a)
        .on_input(move |t| Msg::CalAccountInput(which, t))
        .on_submit(if provider.probes() { Msg::CalProbeRun } else { Msg::CalAccountSave })
        .secure(secret);
    if first {
        input = input.id(text_input::Id::new(super::CAL_ACCOUNT_ID));
    }
    container(input).width(Length::Fill).height(Length::Fixed(l::CAL_ADD_H)).align_y(Alignment::Center).into()
}

fn check_pill<'a>(msg: Option<Msg>, a: f32) -> Element<'a, Msg> {
    let on = msg.is_some();
    let fg = if on { t::on_surface(a) } else { t::faint(a) };
    let active = if on { 1.0 } else { 0.0 };
    pill_button_padded(line("Check", l::CONTROL_TEXT, fg).line_height(1.0).into(), msg, a, active, None, (l::PILL_BTN_PAD, l::PILL_BTN_PAD), 0.04)
}
