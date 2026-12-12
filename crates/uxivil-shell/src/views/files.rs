use iced::widget::{button, column, container, row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Size};
use uxivil_core::files::Entry;
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{action_row, empty, fitted_in, ibtn_tip, icon, padded, scroll_in, search_row, section_at, text_px};
use crate::widgets::presence::{extent, Orientation};
use crate::widgets::{Floor, Transition};

use super::grid;
use super::{presence, FILES_SEARCH_ID};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let p = m.files.view.progress();
    let (out_a, in_a) = crate::widgets::alphas(p);
    let h = list_h(m);
    let outgoing = m.files.view.prev().map(|_| Floor::new(stale(m, a * out_a), h).into());
    let incoming = Floor::new(listing(m, a * in_a), h);
    let pages: Element<'_, Msg> = Transition::new(outgoing, incoming, p, m.files.direction(), l::GRID_PAGE_TRAVEL).into();
    column![header(m, a), Space::new(Length::Fixed(0.0), Length::Fixed(l::HEADER_GAP)), field(m, a), scroll_in(pages, Page::Files, m.paging.list.offset(), h)].into()
}

fn list_h(m: &Model) -> f32 {
    let field = Size::new(0.0, l::SEARCH_ROW_H);
    l::LIST_MAX - extent(m.presences.k(Key::FilesSearch), field, Orientation::Vertical, m.presences.entering(Key::FilesSearch)).height
}

pub fn view_toggle(m: &Model, p: Page, a: f32) -> Element<'_, Msg> {
    let listed = m.listed(p);
    let (glyph, tip) = match listed {
        true => (icons::VIEW_GRID, "Show as a grid"),
        false => (icons::VIEW_LIST, "Show as a list"),
    };
    ibtn_tip(glyph, tip, Msg::SetView(p, usize::from(!listed)), a, false)
}

fn header(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut right = vec![view_toggle(m, Page::Files, a)];
    if let Some(here) = m.files.here().cloned() {
        right.push(ibtn_tip(icons::OPEN_IN, "Show in file manager", Msg::FilesOpen(here.clone()), a, false));
        right.push(ibtn_tip(icons::COPY, "Copy path", Msg::FilesCopy(here), a, false));
    }
    let crumb_w = l::files_crumb_w(right.len());
    let mut crumbs = row![].spacing(l::FILES_CRUMB_GAP).align_y(Alignment::Center).height(Length::Fixed(l::FILES_CRUMB_H));
    let trail = m.files_crumbs();
    let last = trail.len() - 1;
    let natural: Vec<f32> = trail.iter().map(|(label, _)| text_px(label, l::TEXT).ceil()).collect();
    let fold = text_px("…", l::TEXT).ceil();
    let widths = l::crumb_widths(&natural, fold, crumb_w);
    let mut folded: Option<usize> = None;
    for ((i, (label, keep)), width) in trail.into_iter().enumerate().zip(widths) {
        if width == 0.0 {
            folded.get_or_insert(keep);
            continue;
        }
        if i > 0 {
            crumbs = crumbs.push(icon(icons::CHEVRON_RIGHT, l::CHEVRON_ICON, t::faint(a)));
        }
        if let Some(keep) = folded.take() {
            crumbs = crumbs.push(crumb("…".into(), keep, false, a, fold));
            crumbs = crumbs.push(icon(icons::CHEVRON_RIGHT, l::CHEVRON_ICON, t::faint(a)));
        }
        crumbs = crumbs.push(crumb(label, keep, i == last, a, width));
    }
    let mut r = row![ibtn_tip(icons::BACK, "Back", Msg::Back, a, false)].spacing(l::GAP_XS).align_y(Alignment::Center).height(Length::Fixed(l::HEADER_H));
    r = r.push(container(crumbs).width(Length::Fixed(crumb_w)).height(Length::Fixed(l::FILES_CRUMB_H)).align_y(Alignment::Center).clip(true));
    for e in right {
        r = r.push(e);
    }
    padded(r.into())
}

fn crumb<'a>(label: String, keep: usize, here: bool, a: f32, max_w: f32) -> Element<'a, Msg> {
    let fg = if here { t::on_surface(a) } else { t::on_surface_variant(a) };
    let face = container(fitted_in(&label, max_w, max_w, l::TEXT, fg)).align_y(Alignment::Center).height(Length::Fixed(l::PILL_BTN_H)).padding([0.0, l::FILES_CRUMB_PAD]);
    button(face)
        .height(Length::Fixed(l::PILL_BTN_H))
        .padding(0)
        .style(move |_, s| button::Style {
            background: (!here && matches!(s, button::Status::Hovered)).then(|| Background::Color(t::wash(0.06 * a))),
            border: Border { radius: (l::PILL_BTN_H / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .on_press_maybe((!here).then_some(Msg::FilesCrumb(keep)))
        .into()
}

fn field(m: &Model, a: f32) -> Element<'_, Msg> {
    presence(m, Key::FilesSearch, false, a, |ia| search_row("Search files", &m.files.query, FILES_SEARCH_ID, Msg::FilesQuery, None, ia))
}

fn stale(m: &Model, a: f32) -> Element<'_, Msg> {
    let sections = m.files.prev.iter().map(|(label, entries)| (*label, entries.iter().collect())).collect();
    sectioned(m, sections, false, a)
}

fn shaped<'a>(m: &'a Model, hits: &[&'a Entry], at: Option<usize>, a: f32) -> Element<'a, Msg> {
    match m.listed(Page::Files) {
        true => entry_list_of(m, hits, at, a),
        false => entry_grid_of(m, hits, at, a),
    }
}

fn listing(m: &Model, a: f32) -> Element<'_, Msg> {
    sectioned(m, m.files_sections(), true, a)
}

fn sectioned<'a>(m: &'a Model, sections: Vec<(&'static str, Vec<&'a Entry>)>, live: bool, a: f32) -> Element<'a, Msg> {
    let mut body = column![];
    if live {
        body = body.push(presence(m, Key::FilesEmpty, false, a, |k| {
            empty(icons::FOLDER, if m.files.query.is_empty() { "Nothing here" } else { "No match" }, k)
        }));
    }
    let mut at = 0;
    for (label, hits) in sections {
        if !label.is_empty() {
            body = body.push(section_at(label, section_inset(m), a));
        }
        body = body.push(shaped(m, &hits, live.then_some(at), a));
        at += hits.len();
    }
    padded(body.into())
}

fn section_inset(m: &Model) -> f32 {
    match m.listed(Page::Files) {
        true => l::ROW_PAD_H,
        false => 0.0,
    }
}

fn touch(e: &Entry, row: Option<usize>) -> grid::Touch<'static> {
    match row {
        Some(row) => grid::Touch::new(Msg::FilesPress(e.path.clone()), move |over| Msg::FilesHover(row, over)),
        None => grid::Touch::inert(),
    }
}

fn selected(m: &Model, e: &Entry, live: bool) -> f32 {
    match live && !e.dir {
        true => m.presences.k(choices_key(e)),
        false => 0.0,
    }
}

fn entry_list_of<'a>(m: &'a Model, hits: &[&'a Entry], at: Option<usize>, a: f32) -> Element<'a, Msg> {
    let mut rows = column![];
    for (i, e) in hits.iter().enumerate() {
        let row = at.map(|offset| offset + i);
        rows = rows.push(grid::row(entry_icon_sized(e, l::LIST_ICON, a), &e.name, selected(m, e, row.is_some()), touch(e, row), a));
        if at.is_some() && !e.dir {
            let key = choices_key(e);
            rows = rows.push(presence(m, key, false, a, |ka| choices_row(m, e, ka)));
        }
    }
    rows.into()
}

fn entry_grid_of<'a>(m: &'a Model, hits: &[&'a Entry], at: Option<usize>, a: f32) -> Element<'a, Msg> {
    let names: Vec<&str> = hits.iter().map(|e| e.name.as_str()).collect();
    let local_hover = at
        .and_then(|offset| m.files.hover.and_then(|h| h.checked_sub(offset)))
        .filter(|local| *local < hits.len());
    let covered = grid::covered(&names, local_hover, l::APPS_COLS);
    let mut rows = column![].spacing(l::APP_GRID_GAP);
    let mut lit_top = 0.0;
    for (r, chunk) in hits.chunks(l::APPS_COLS).enumerate() {
        let mut line = row![].spacing(l::APP_GRID_GAP);
        for (c, e) in chunk.iter().enumerate() {
            let i = r * l::APPS_COLS + c;
            line = line.push(entry_cell(m, e, at.map(|offset| offset + i), grid::rises(i, hits.len(), l::APPS_COLS), covered == Some(i), a));
        }
        let mut block = column![line];
        for e in chunk.iter().filter(|e| at.is_some() && !e.dir) {
            let key = choices_key(e);
            if local_hover.is_some_and(|h| h / l::APPS_COLS > r) {
                lit_top += m.presences.k(key) * l::files_choices_h();
            }
            block = block.push(presence(m, key, false, a, |ka| choices_row(m, e, ka)));
        }
        rows = rows.push(block);
    }
    let body: Element<'a, Msg> = rows.into();
    let Some(h) = local_hover else { return body };
    let name = names[h];
    let height = if grid::clipped(name) { grid::face_height(grid::lines_of(name)) } else { l::APP_CELL };
    let lift = grid::risen(height, grid::rises(h, hits.len(), l::APPS_COLS));
    let lit = grid::highlight((h % l::APPS_COLS) as f32, (h / l::APPS_COLS) as f32, lit_top + lift, height, 0.0, a);
    crate::widgets::Float::new(body, lit, true).into()
}

fn choices_key(e: &Entry) -> Key {
    Key::FilesChoices(uxivil_model::presence::id_of(&e.path.to_string_lossy()))
}

thread_local! {
    static THUMBS: crate::widgets::kit::Pictures<std::path::PathBuf> = crate::widgets::kit::Pictures::default();
}

fn thumb_handle(e: &Entry) -> Option<iced::widget::image::Handle> {
    let th = e.thumb.as_ref()?;
    Some(THUMBS.with(|p| p.handle(&e.path, th)))
}

fn entry_icon<'a>(e: &Entry, alpha: f32) -> Element<'a, Msg> {
    entry_icon_sized(e, l::APP_ICON, alpha)
}

fn entry_icon_sized<'a>(e: &Entry, side: f32, alpha: f32) -> Element<'a, Msg> {
    if let Some(h) = thumb_handle(e) {
        return iced::widget::image(h).width(Length::Fixed(side)).height(Length::Fixed(side)).opacity(alpha).into();
    }
    let color = if e.dir { t::primary(alpha) } else { t::on_surface_variant(alpha) };
    icon(icons::file_kind(e.kind), side, color)
}

fn choices_row<'a>(m: &Model, e: &Entry, a: f32) -> Element<'a, Msg> {
    let actions = vec![
        (m.files_open_label(e.kind), Msg::FilesOpen(e.path.clone())),
        ("Show in file manager".to_string(), Msg::FilesReveal(e.path.clone())),
        ("Copy path".to_string(), Msg::FilesCopy(e.path.clone())),
    ];
    let row = action_row(actions, l::CONTENT_W, a).expect("a selected file always offers its three choices");
    container(row).padding(Padding { top: l::APP_GRID_GAP, ..Padding::ZERO }).into()
}

fn entry_cell<'a>(m: &'a Model, e: &'a Entry, row: Option<usize>, rise: bool, covered: bool, a: f32) -> Element<'a, Msg> {
    let expand = row.is_some_and(|row| m.files.hover == Some(row)) && grid::clipped(&e.name);
    grid::cell(move |alpha| entry_icon(e, alpha), &e.name, selected(m, e, row.is_some()), touch(e, row), expand, rise, covered, a)
}
