use iced::widget::{button, column, container, mouse_area, row, stack, text_input, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_core::calendar::{self, Ymd};
use uxivil_core::events::Event;
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{content_alpha, field, fit_px, fitted, ibtn_tip_sized, icon, line, padded, pill_button};
use crate::widgets::{Hover, Transition};

use super::presence;
use super::Spaced;

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let today = m.clock.today;
    let shown = match m.cal.page.prev() {
        Some(prev) if m.cal.page.progress() < 0.5 => prev,
        _ => m.cal.page.get(),
    };
    let (y, mo) = match today {
        Some(d) => calendar::shift_month(d.year, d.month, shown),
        None => calendar::shift_month(0, 1, shown),
    };
    let title = format!("{} {}", calendar::MONTHS[(mo - 1) as usize], y);
    let head = row![
        pill_button(line(title, l::TEXT, t::on_surface(a)).line_height(1.0).into(), Some(Msg::CalToday), a, 0.0),
        Space::new(Length::Fill, Length::Fixed(0.0)),
        ibtn_tip_sized(icons::PLUS, l::ICON_S, l::ICON_BTN, "New event", Some(Msg::CalAddOpen), a, false),
        ibtn_tip_sized(icons::CALENDARS, l::ICON_S, l::ICON_BTN, "Calendars", Some(Msg::Go(Page::CalSources)), a, false),
        ibtn_tip_sized(icons::CHEVRON_LEFT, l::CHEVRON_ICON, l::ICON_BTN, "Previous month", Some(Msg::CalPrev), a, false),
        ibtn_tip_sized(icons::CHEVRON_RIGHT, l::CHEVRON_ICON, l::ICON_BTN, "Next month", Some(Msg::CalNext), a, false),
    ]
    .align_y(Alignment::Center);

    let p = m.cal.page.progress();
    let dir = match m.cal.page.prev() {
        Some(x) if x > m.cal.page.get() => -1.0,
        _ => 1.0,
    };
    let (out_a, in_a) = crate::widgets::alphas(p);
    let outgoing = m.cal.page.prev().map(|off| padded(month(m, today, off, a * out_a)));
    let grid: Element<'_, Msg> = Transition::new(outgoing, padded(month(m, today, m.cal.page.get(), a * in_a)), p, dir, l::PAGE_TRAVEL).into();
    let months = section(container(grid).clip(true).into());
    let body = column![padded(head.into()), quick_add(m, a), months, agenda(m, a)];
    let swipe = crate::widgets::DragArea::new(body, |p| Msg::PageDragStart(p.x), |p| Msg::PageDragMove(p.x), Msg::PageDragEnd).axis(crate::widgets::Axis::Horizontal);
    mouse_area(swipe).on_scroll(|d| Msg::CalScroll(crate::widgets::kit::wheel_px(d))).into()
}

fn section<'a>(el: Element<'a, Msg>) -> Element<'a, Msg> {
    container(el).padding(Padding { top: l::GAP_XS, ..Padding::ZERO }).into()
}

fn quick_add(m: &Model, a: f32) -> Element<'_, Msg> {
    let text = m.cal.add.clone().unwrap_or_default();
    let target = m.target_calendar();
    let cycles = m.writable_calendars().len() > 1;
    presence(m, Key::CalAdd, false, a, move |ia| {
        let input = field("New event, e.g. \"Dentist 14:30\"", &text, ia).id(text_input::Id::new(super::CAL_ADD_ID)).on_input(Msg::CalAddInput).on_submit(Msg::CalAddSubmit);
        let chip = target_chip(&target, cycles, ia);
        section(padded(
            row![
                container(ibtn_tip_sized(icons::CLOSE, l::ICON_S, l::ICON_BTN, "Cancel", Some(Msg::CalAddClose), ia, false))
                    .width(Length::Fixed(l::CAL_ADD_LEAD))
                    .height(Length::Fixed(l::CAL_ADD_H))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                container(input).width(Length::Fill).height(Length::Fixed(l::CAL_ADD_H)).align_y(Alignment::Center),
                container(chip).height(Length::Fixed(l::CAL_ADD_H)).align_y(Alignment::Center),
            ]
            .spacing(l::GAP_XS)
            .align_y(Alignment::Center)
            .into(),
        ))
    })
}

fn target_chip<'a>(name: &str, cycles: bool, a: f32) -> Element<'a, Msg> {
    let bead = container(Space::new(Length::Fixed(l::CAL_COLOR_DOT), Length::Fixed(l::CAL_COLOR_DOT))).style({
        let color = t::calendar(name, a);
        move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: (l::CAL_COLOR_DOT / 2.0).into(), ..Default::default() },
            ..Default::default()
        }
    });
    let room = l::CAL_CHIP_MAX_W - l::CAL_COLOR_DOT - 2.0 * l::GAP_XS - if cycles { l::CHEVRON_ICON + l::GAP_XS } else { 0.0 };
    let label = fit_px(name, room, l::TEXT_XS);
    let mut inner = row![bead, line(label, l::TEXT_XS, t::on_surface_variant(a)).line_height(1.0)].spacing(l::GAP_XS).align_y(Alignment::Center);
    if cycles {
        inner = inner.push(icon(icons::CHEVRON_DOWN, l::CHEVRON_ICON, t::faint(a)));
    }
    let face = container(inner)
        .height(Length::Fixed(l::CAL_CHIP_H))
        .padding([0.0, l::GAP_XS + 2.0])
        .align_y(Alignment::Center);
    let tip = if cycles { "Save to this calendar; tap to change" } else { "Saved to this calendar" };
    let el = button(face)
        .height(Length::Fixed(l::CAL_CHIP_H))
        .padding(0)
        .style(move |_, s| button::Style {
            background: Some(Background::Color(t::wash(if cycles && matches!(s, button::Status::Hovered) { 0.14 * a } else { 0.07 * a }))),
            border: Border { radius: (l::CAL_CHIP_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press_maybe(cycles.then_some(Msg::CalTarget));
    crate::widgets::kit::with_tip(el.into(), tip, a)
}

fn month<'a>(m: &'a Model, today: Option<Ymd>, offset: i32, a: f32) -> Element<'a, Msg> {
    let (y, mo) = match today {
        Some(d) => calendar::shift_month(d.year, d.month, offset),
        None => calendar::shift_month(0, 1, offset),
    };
    let cell_w = l::CAL_CELL_W;
    let mut days = row![];
    for d in calendar::WEEKDAYS {
        days = days.push(
            container(line(d, l::TEXT_XS, t::dim(a)).line_height(1.0))
                .width(Length::Fixed(cell_w))
                .height(Length::Fixed(l::CAL_CELL_H))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        );
    }
    let mut grid = column![days].spacing(l::CAL_GRID_GAP);
    for week in calendar::grid(y, mo, today).chunks(calendar::WEEKDAYS.len()).take(l::CAL_WEEKS) {
        let mut r = row![];
        for c in week {
            r = r.push(day_cell(m, *c, cell_w, a));
        }
        grid = grid.push(r);
    }
    grid.into()
}

fn day_cell<'a>(m: &'a Model, c: calendar::Cell, cell_w: f32, a: f32) -> Element<'a, Msg> {
    let selected = m.cal.sel == Some(c.date);
    let filled = selected || (c.today && m.cal.sel.is_none());
    let color = if filled {
        t::on_primary(a)
    } else if c.outside {
        t::faint(a)
    } else if c.weekend {
        t::on_surface_variant(a)
    } else {
        t::on_surface(a)
    };
    let marked = m.has_events(c.date);
    let dot = container(Space::new(Length::Fixed(l::CAL_DOT), Length::Fixed(l::CAL_DOT))).style(move |_| container::Style {
        background: marked.then(|| Background::Color(if filled { t::on_primary(a) } else { t::primary(a) })),
        border: Border { radius: (l::CAL_DOT / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    let number = container(line(c.day.to_string(), l::TEXT, color).line_height(1.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    let under = container(dot)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .padding(Padding { bottom: l::CAL_DOT_GAP, ..Padding::ZERO });
    let face = container(stack![number, under])
        .width(Length::Fixed(cell_w))
        .height(Length::Fixed(l::CAL_CELL_H))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: filled.then(|| Background::Color(t::primary(a))),
            border: Border { radius: 8.0.into(), ..Default::default() },
            ..Default::default()
        });
    button(face).padding(0).style(|_, _| button::Style::default()).on_press(Msg::CalDay(c.date)).into()
}

fn agenda(m: &Model, a: f32) -> Element<'_, Msg> {
    presence(m, Key::CalAgenda, false, a, |ia| {
        let mut list = Spaced::new(l::ROW_GAP);
        for (i, e) in m.agenda().into_iter().enumerate() {
            list = list.row(agenda_row(m, e, i, ia));
        }
        section(padded(list.into()))
    })
}

fn agenda_row<'a>(m: &'a Model, e: &'a Event, i: usize, a: f32) -> Element<'a, Msg> {
    let k = m.presences.k(Key::CalRowDelete(i));
    let uid = e.uid.clone();
    let tip = match e.repeats() {
        true => "Delete this one · right-click for the series",
        false => "Delete event",
    };
    let tail: Element<'a, Msg> = match e.removable() {
        true => {
            let cross = container(ibtn_tip_sized(icons::CLOSE, l::ICON_S, l::CAL_TAIL, tip, (k > 0.0).then_some(Msg::CalDelete(uid.clone())), content_alpha(k) * a, true))
                .width(Length::Fixed(l::CAL_TAIL))
                .height(Length::Fixed(l::CAL_ROW_H))
                .align_x(Alignment::End)
                .align_y(Alignment::Center);
            match e.repeats() {
                true => mouse_area(cross).on_right_press(Msg::CalDeleteSeries(uid)).into(),
                false => cross.into(),
            }
        }
        false => Space::new(Length::Fixed(l::CAL_TAIL), Length::Fixed(l::CAL_ROW_H)).into(),
    };
    let bead = container(Space::new(Length::Fixed(l::CAL_COLOR_DOT), Length::Fixed(l::CAL_COLOR_DOT))).style(move |_| container::Style {
        background: Some(Background::Color(t::calendar(&e.calendar, a))),
        border: Border { radius: (l::CAL_COLOR_DOT / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    let dot = container(bead).width(Length::Fixed(l::CAL_COLOR_DOT)).height(Length::Fixed(l::CAL_ROW_H)).align_x(Alignment::Center).align_y(Alignment::Center);
    let said = row![
        container(line(e.span(), l::TEXT_S, t::dim(a)).line_height(1.0)).width(Length::Fixed(l::CAL_TIME_W)).height(Length::Fixed(l::CAL_ROW_H)).align_y(Alignment::Center),
        dot,
        container(fitted(&e.summary, l::CAL_TITLE_W, l::TEXT_S, t::on_surface(a))).height(Length::Fixed(l::CAL_ROW_H)).align_y(Alignment::Center),
    ]
    .spacing(l::GAP_XS)
    .align_y(Alignment::Center);
    let said: Element<'a, Msg> = match e.removable() {
        true => mouse_area(said).on_press(Msg::CalEditOpen(e.uid.clone())).interaction(iced::mouse::Interaction::Pointer).into(),
        false => said.into(),
    };
    let r = row![said, tail].spacing(l::GAP_XS).align_y(Alignment::Center);
    let el: Element<'a, Msg> = r.into();
    Hover::new(el, move |over| Msg::CalHover(i, over)).into()
}
