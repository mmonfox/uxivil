use iced::widget::{column, container, row};
use iced::{Alignment, Element, Length, Padding};
use uxivil_model::model::{LayoutRow, LayoutSection, Model, Msg};

use uxivil_model::nav::Page;

use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{drag_rows, line, listing, section_at, switch, DragRow};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut col = column![].width(Length::Fill);
    for s in LayoutSection::ALL {
        col = col.push(section_at(s.label(), l::LAYOUT_LABEL_X, a));
        col = col.push(section_rows(m, s, a));
    }
    let right = vec![line("Drag to reorder", l::TEXT_S, t::dim(a)).line_height(1.0).into()];
    listing(Page::Tiles.label(), right, a, col.into(), Page::Tiles, m.paging.list.offset())
}

fn section_rows(m: &Model, s: LayoutSection, a: f32) -> Element<'_, Msg> {
    let held = m.layout_dragging(s);
    let rows: Vec<DragRow<'_>> = m.layout_rows(s).into_iter().map(|r| DragRow { y: m.layout_y(r), held: held == Some(r), el: layout_row(m, r, a) }).collect();
    drag_rows(rows, l::LAYOUT_ROW_H, m.layout_lift(s), move |y| Msg::LayoutGrab(s, y), move |y| Msg::LayoutCursor(s, y), Msg::LayoutDrop(s))
}

fn layout_row(m: &Model, r: LayoutRow, a: f32) -> Element<'_, Msg> {
    let available = m.layout_available(r);
    let fg = if available { t::on_surface(a) } else { t::faint(a) };
    let mut text = column![line(m.row_label(r), l::TEXT, fg).line_height(1.0)].spacing(1);
    let under = match (available, m.row_group(r)) {
        (false, _) => Some("Not available on this machine".to_string()),
        (true, Some(group)) => Some(group.to_string()),
        (true, None) => None,
    };
    if let Some(under) = under {
        text = text.push(line(under, l::TEXT_S, t::faint(a)).line_height(1.0));
    }
    let inset = if matches!(r, LayoutRow::Pill(i) if i.chip()) { l::LAYOUT_CHIP_INSET } else { 0.0 };
    let sa = if !available {
        a * l::LAYOUT_DIM_OFF
    } else if m.layout_locked(r) {
        a * l::LAYOUT_DIM_LOCKED
    } else {
        a
    };
    let body = row![container(text).width(Length::Fill).clip(true), switch(m.layout_switch_k(r), Msg::LayoutToggle(r), sa)]
        .spacing(l::GAP_S)
        .align_y(Alignment::Center);
    container(body)
        .width(Length::Fill)
        .height(Length::Fixed(l::LAYOUT_ROW_H))
        .padding(Padding { top: 0.0, right: l::LAYOUT_ROW_PAD_R, bottom: 0.0, left: l::LAYOUT_LABEL_X + inset })
        .align_y(Alignment::Center)
        .into()
}
