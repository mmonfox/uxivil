use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::{button, column, container, image, row, text_input, Column, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_core::emoji::{self, Emoji};
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg};

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{emoji_glyph, empty, field, ibtn_tip, icon, line, padded, scroll_in, section_at, with_tip};
use crate::widgets::Transition;

use super::EMOJI_SEARCH_ID;

enum Block<'a> {
    Label(&'a str),
    Row(Vec<&'static Emoji>),
}

impl Block<'_> {
    fn height(&self) -> f32 {
        match self {
            Block::Label(_) => l::SECTION_H,
            Block::Row(_) => l::EMOJI_ROW_H,
        }
    }
}

pub fn rails(m: &Model) -> usize {
    if m.emoji_searching() {
        let mut labels: Vec<&'static str> = Vec::new();
        for item in m.emoji_hits() {
            if let Some(label) = emoji::group_of(item.glyph) {
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
        }
        return labels.len();
    }
    emoji::shelves().len() + usize::from(!m.emoji_recents().is_empty())
}

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let (blocks, marks) = blocks(m);
    let picked = m.emoji_searching().then(|| m.emoji_hits().get(m.emoji.sel).map(|e| e.glyph)).flatten();
    let list = scroll_in(windowed(&blocks, m, picked, a), Page::Emoji, m.paging.list.offset(), l::emoji_list_h(rails(m)));
    let area = row![container(rail(&marks, m, a)).padding(Padding { left: l::PAD, bottom: l::PAD, ..Padding::ZERO }), list].spacing(l::EMOJI_RAIL_GAP);
    column![head(m, a), area].spacing(l::HEADER_GAP).into()
}

fn rail(marks: &[(f32, &'static str)], m: &Model, a: f32) -> Element<'static, Msg> {
    let mut col = column![].spacing(l::EMOJI_GAP).width(Length::Fixed(l::EMOJI_RAIL_W));
    for (i, (y, glyph)) in marks.iter().enumerate() {
        let next = marks.get(i + 1).map(|(n, _)| *n).unwrap_or(f32::MAX);
        let at = m.paging.list.settling_at() + l::SECTION_H;
        let here = *y <= at && next > at;
        let jump = *y;
        col = col.push(
            button(
                container(icon(glyph, l::ICON, if here { t::primary(a) } else { t::dim(a) }))
                    .width(Length::Fixed(l::EMOJI_RAIL_W))
                    .height(Length::Fixed(l::EMOJI_RAIL_W))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .padding(0)
            .style(move |_, s| button::Style {
                background: (here || matches!(s, button::Status::Hovered | button::Status::Pressed)).then(|| Background::Color(t::wash(if here { 0.12 * a } else { 0.07 * a }))),
                border: Border { radius: l::EMOJI_RADIUS.into(), ..Default::default() },
                ..Default::default()
            })
            .on_press(Msg::EmojiJump(jump)),
        );
    }
    col.into()
}

fn head(m: &Model, a: f32) -> Element<'_, Msg> {
    let k = m.emoji.search.k();
    let (title_a, input_a) = crate::widgets::swap_alphas(k);
    let field: Element<'_, Msg> = Transition::new(Some(title(a * title_a)), search(m, a * input_a), k, 0.0, 0.0).into();
    let head = row![ibtn_tip(icons::BACK, "Back", Msg::Back, a, false), field].spacing(l::GAP_XS).align_y(Alignment::Center).height(Length::Fixed(l::HEADER_H));
    padded(head.into())
}

fn title<'a>(a: f32) -> Element<'a, Msg> {
    container(line("Emoji", l::TEXT, t::on_surface(a)).line_height(1.0))
        .width(Length::Fill)
        .height(Length::Fixed(l::HEADER_H))
        .align_y(Alignment::Center)
        .into()
}

fn search(m: &Model, a: f32) -> Element<'_, Msg> {
    let input = field("Search emoji", &m.emoji.query, a).id(text_input::Id::new(EMOJI_SEARCH_ID)).on_input(Msg::EmojiQuery).on_submit(Msg::EmojiSubmit);
    container(input).width(Length::Fill).height(Length::Fixed(l::HEADER_H)).align_y(Alignment::Center).into()
}

fn blocks(m: &Model) -> (Vec<Block<'static>>, Vec<(f32, &'static str)>) {
    let mut blocks: Vec<Block<'static>> = Vec::new();
    let mut marks: Vec<(f32, &'static str)> = Vec::new();
    let mut y = 0.0;
    let mut shelf = |label: &'static str, glyph: &'static str, items: Vec<&'static Emoji>, blocks: &mut Vec<Block<'static>>, marks: &mut Vec<(f32, &'static str)>| {
        marks.push((y, glyph));
        blocks.push(Block::Label(label));
        y += l::SECTION_H + items.len().div_ceil(l::EMOJI_COLS) as f32 * l::EMOJI_ROW_H;
        blocks.extend(items.chunks(l::EMOJI_COLS).map(|chunk| Block::Row(chunk.to_vec())));
    };
    if m.emoji_searching() {
        let found = m.emoji_hits();
        let mut order: Vec<&'static str> = Vec::new();
        for item in found {
            let label = emoji::group_of(item.glyph).unwrap_or("Other");
            if !order.contains(&label) {
                order.push(label);
            }
        }
        for label in order {
            let items: Vec<&'static Emoji> = found.iter().copied().filter(|e| emoji::group_of(e.glyph) == Some(label)).collect();
            shelf(label, icons::rail(label), items, &mut blocks, &mut marks);
        }
        return (blocks, marks);
    }
    let recents = m.emoji_recents();
    if !recents.is_empty() {
        shelf("Recent", icons::RAIL_RECENT, recents, &mut blocks, &mut marks);
    }
    for group in emoji::shelves() {
        shelf(group.label, icons::rail(group.label), group.items.clone(), &mut blocks, &mut marks);
    }
    (blocks, marks)
}

fn windowed(blocks: &[Block<'static>], m: &Model, selected: Option<&'static str>, a: f32) -> Element<'static, Msg> {
    if blocks.is_empty() {
        return empty(icons::SEARCH, "No match", a);
    }
    let heights: Vec<f32> = blocks.iter().map(Block::height).collect();
    let w = l::window(&heights, m.paging.list.offset(), m.paging.list.view() + l::EMOJI_ROW_H);
    let mut body: Column<'static, Msg> = column![Space::new(Length::Fixed(0.0), Length::Fixed(w.top))];
    for block in &blocks[w.first..w.last] {
        body = body.push(match block {
            Block::Label(label) => section_at(label, l::EMOJI_INSET, a),
            Block::Row(items) => grid_row(items, selected, a),
        });
    }
    body.push(Space::new(Length::Fixed(0.0), Length::Fixed(w.bottom))).into()
}

fn grid_row(items: &[&'static Emoji], selected: Option<&'static str>, a: f32) -> Element<'static, Msg> {
    let mut line = row![].spacing(l::EMOJI_GAP).align_y(Alignment::Center).height(Length::Fixed(l::EMOJI_ROW_H));
    for item in items {
        line = line.push(cell(item, selected == Some(item.glyph), a));
    }
    container(line).padding(Padding { right: l::PAD, ..Padding::ZERO }).into()
}

thread_local! {
    static HANDLES: RefCell<HashMap<&'static str, Option<image::Handle>>> = RefCell::new(HashMap::new());
}

pub fn pill_face(item: &'static Emoji, size: f32, a: f32) -> Element<'static, Msg> {
    match handle(item.glyph) {
        Some(h) => image(h).width(Length::Fixed(size)).height(Length::Fixed(size)).content_fit(iced::ContentFit::Contain).opacity(a).into(),
        None => emoji_glyph(item.glyph, size, t::on_surface(a)).into(),
    }
}

fn handle(glyph: &'static str) -> Option<image::Handle> {
    HANDLES.with(|c| {
        if let Some(h) = c.borrow().get(glyph) {
            return h.clone();
        }
        let h = emoji::raster(glyph, l::EMOJI_RASTER as u32).map(|b| image::Handle::from_rgba(b.w, b.h, b.rgba));
        c.borrow_mut().insert(glyph, h.clone());
        h
    })
}

fn glyph(item: &'static Emoji, a: f32) -> Element<'static, Msg> {
    match handle(item.glyph) {
        Some(h) => image(h).width(Length::Fixed(l::EMOJI_SIZE)).height(Length::Fixed(l::EMOJI_SIZE)).content_fit(iced::ContentFit::Contain).opacity(a).into(),
        None => emoji_glyph(item.glyph, l::EMOJI_SIZE, t::on_surface(a)).into(),
    }
}

fn cell(item: &'static Emoji, selected: bool, a: f32) -> Element<'static, Msg> {
    let face = container(glyph(item, a))
        .width(Length::Fixed(l::EMOJI_CELL))
        .height(Length::Fixed(l::EMOJI_CELL))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    let pick = button(face)
        .padding(0)
        .style(move |_, s| button::Style {
            background: (selected || matches!(s, button::Status::Hovered | button::Status::Pressed)).then(|| Background::Color(t::wash(if selected { 0.14 * a } else { 0.08 * a }))),
            border: Border { radius: l::EMOJI_RADIUS.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(Msg::EmojiPick(item.glyph.to_string()));
    with_tip(pick.into(), emoji::title(item.name), a)
}
