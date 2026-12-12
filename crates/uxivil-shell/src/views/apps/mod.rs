mod extras;

use super::grid;

use iced::widget::{button, column, container, mouse_area, row, stack, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_core::apps::App;
use uxivil_model::model::{Model, Msg};
use uxivil_model::nav::Page;
use uxivil_model::motion::lerp;
use uxivil_model::presence::{dot_widths, Key};

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{app_icon, empty, mix, padded, search_row};
use crate::widgets::Transition;

fn covered_slot(shown: &[&App], lit: Option<usize>) -> Option<usize> {
    let names: Vec<&str> = shown.iter().map(|a| a.name.as_str()).collect();
    grid::covered(&names, lit, l::APPS_COLS)
}

fn app_cell<'a>(app: &'a App, slot: Option<usize>, lit: Option<usize>, count: usize, selected: bool, covered: bool, a: f32) -> Element<'a, Msg> {
    let rise = slot.is_some_and(|s| grid::rises(s, count, l::APPS_COLS));
    let expand = slot.is_some() && lit == slot && grid::clipped(&app.name);
    let icon = move |alpha: f32| app_icon(app, l::APP_ICON, selected, alpha);
    let touch = match slot {
        Some(at) => grid::Touch::new(Msg::AppsLaunch(app.id.clone()), move |over| Msg::HoverApp(at, over)),
        None => grid::Touch::inert(),
    };
    grid::cell(icon, &app.name, f32::from(u8::from(selected)), touch, expand, rise, covered, a)
}

fn page_apps<'a>(hits: &[&'a App], page: usize) -> Vec<&'a App> {
    hits.iter().skip(page * l::APPS_PER_PAGE).take(l::APPS_PER_PAGE).copied().collect()
}

fn grid<'a>(m: &'a Model, hits: &[&'a App], page: usize, a: f32) -> Element<'a, Msg> {
    let body = if page == m.launcher.page.get() { animated(m, a) } else { fixed(m, hits, page, a) };
    container(body).width(Length::Fixed(l::CONTENT_W)).into()
}

fn animated(m: &Model, a: f32) -> Element<'_, Msg> {
    let cells = m.animated_cells();
    let shown: Vec<&App> = cells.iter().filter(|c| c.slot.is_some()).map(|c| c.app).collect();
    let lit = m.lit_slot_on(m.launcher.page.get());
    let covered = covered_slot(&shown, lit);
    let placed = cells.into_iter().map(|c| {
        let is_covered = covered.is_some() && covered == c.slot;
        (app_cell(c.app, c.slot, lit, shown.len(), c.selected, is_covered, a * c.k), l::cell_xy(c.x, c.y))
    });
    placed_in(l::app_grid_h_f(m.app_grid_h()), placed.collect())
}

fn placed_in<'a>(height: f32, cells: Vec<(Element<'a, Msg>, (f32, f32))>) -> Element<'a, Msg> {
    let mut layers: Vec<Element<'a, Msg>> = vec![Space::new(Length::Fixed(l::CONTENT_W), Length::Fixed(height)).into()];
    for (body, (left, top)) in cells {
        layers.push(container(body).padding(Padding { top, left, ..Padding::ZERO }).into());
    }
    container(stack(layers).width(Length::Fixed(l::CONTENT_W))).height(Length::Fixed(height)).clip(true).into()
}

fn fixed<'a>(m: &'a Model, hits: &[&'a App], page: usize, a: f32) -> Element<'a, Msg> {
    let first = page * l::APPS_PER_PAGE;
    let shown = page_apps(hits, page);
    let lit = m.lit_slot_on(page);
    let covered = covered_slot(&shown, lit);
    let mut rows = column![].spacing(l::APP_GRID_GAP);
    for (r, chunk) in shown.chunks(l::APPS_COLS).enumerate() {
        let mut line = row![].spacing(l::APP_GRID_GAP);
        for (c, app) in chunk.iter().enumerate() {
            let i = r * l::APPS_COLS + c;
            line = line.push(app_cell(app, Some(i), lit, shown.len(), m.launcher.focus && m.launcher_app_sel() == Some(first + i), covered == Some(i), a));
        }
        for _ in chunk.len()..l::APPS_COLS {
            line = line.push(Space::new(Length::Fixed(l::APP_CELL), Length::Fixed(l::APP_CELL)));
        }
        rows = rows.push(line);
    }
    rows.into()
}

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let listed = m.listed(Page::Apps);
    let body: Element<'_, Msg> = match listed {
        true => rolled(m, a),
        false => strip(m, a),
    };
    let tail: Element<'_, Msg> = match listed {
        true => Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into(),
        false => dots(m, a),
    };
    column![search(m, a), extras::answer(m, a), extras::quick(m, a), extras::windows(m, a), blank(m, a), body, extras::files(m, a), tail].into()
}

fn rolled(m: &Model, a: f32) -> Element<'_, Msg> {
    super::presence(m, Key::AppsGrid, false, a, |ga| {
        let mut rows = column![];
        for (i, app) in m.app_cells().iter().enumerate() {
            let selected = f32::from(u8::from(m.launcher.focus && m.launcher_app_sel() == Some(i)));
            let touch = grid::Touch::new(Msg::AppsLaunch(app.id.clone()), move |over| Msg::HoverApp(i, over));
            rows = rows.push(grid::row(app_icon(app, l::LIST_ICON, selected > 0.5, ga), &app.name, selected, touch, ga));
        }
        padded(rows.into())
    })
}

fn search(m: &Model, a: f32) -> Element<'_, Msg> {
    super::presence(m, Key::Search, false, a, |ia| search_row("Search apps", &m.launcher.query, super::SEARCH_ID, Msg::AppsQuery, Some(Msg::Submit), ia))
}

fn blank(m: &Model, a: f32) -> Element<'_, Msg> {
    let no_apps = m.launcher.apps.is_empty();
    super::presence(m, Key::AppsEmpty, false, a, move |k| padded(empty(icons::SEARCH, if no_apps { "No apps found" } else { "No match" }, k)))
}

fn strip(m: &Model, a: f32) -> Element<'_, Msg> {
    let hits = m.app_cells();

    super::presence(m, Key::AppsGrid, false, a, |ga| {
        let p = m.launcher.page.progress();
        let dir = match m.launcher.page.prev() {
            Some(x) if x > m.launcher.page.get() => -1.0,
            _ => 1.0,
        };
        let (out_a, in_a) = crate::widgets::alphas(p);
        let outgoing = m.launcher.page.prev().map(|pg| padded(grid(m, &hits, pg, ga * out_a)));
        let incoming = padded(grid(m, &hits, m.launcher.page.get(), ga * in_a));
        let pages: Element<'_, Msg> = Transition::new(outgoing, incoming, p, dir, l::GRID_PAGE_TRAVEL).into();
        let filled = |page: usize, slot: usize| hits.len() > page * l::APPS_PER_PAGE + slot;
        let lit: Element<'_, Msg> = match m.lit_slot() {
            Some(slot) => {
                let page = m.launcher.page.get();
                let on = |pg: usize| m.lit_slot_on(pg).filter(|s| filled(pg, *s));
                let (here_slot, there_slot) = (on(page), m.launcher.page.prev().and_then(on));
                let here = if here_slot.is_some() { in_a } else { 0.0 };
                let there = if there_slot.is_some() { out_a } else { 0.0 };
                let tall = |pg: usize, at: Option<usize>| {
                    at.and_then(|s| hits.get(pg * l::APPS_PER_PAGE + s))
                        .filter(|app| grid::clipped(&app.name))
                        .map(|app| grid::face_height(grid::lines_of(&app.name)))
                        .unwrap_or(l::APP_CELL)
                };
                let height = lerp(m.launcher.page.prev().map(|pg| tall(pg, there_slot)).unwrap_or_else(|| tall(page, here_slot)), tall(page, here_slot), p);
                let count = |pg: usize| hits.len().saturating_sub(pg * l::APPS_PER_PAGE).min(l::APPS_PER_PAGE);
                let lift = |pg: usize, at: Option<usize>| at.map_or(0.0, |s| grid::risen(tall(pg, at), grid::rises(s, count(pg), l::APPS_COLS)));
                let below = lerp(m.launcher.page.prev().map(|pg| lift(pg, there_slot)).unwrap_or_else(|| lift(page, here_slot)), lift(page, here_slot), p);
                let resting = m.launcher.page.prev().is_none().then(|| m.animated_cells().into_iter().find(|c| c.slot.is_some() && c.slot == here_slot).map(|c| (c.x, c.y))).flatten();
                let (x, y) = resting.unwrap_or(((slot % l::APPS_COLS) as f32, wash_row(m, slot, p, dir)));
                grid::highlight(x, y, below, height, l::PAD, ga * (here + there).min(1.0))
            }
            None => Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into(),
        };
        let clipped_pages: Element<'_, Msg> = container(pages).clip(true).into();
        let floated: Element<'_, Msg> = crate::widgets::Float::new(clipped_pages, lit, m.lit_slot().is_some()).into();
        let swipe = crate::widgets::DragArea::new(floated, |p| Msg::PageDragStart(p.x), |p| Msg::PageDragMove(p.x), Msg::PageDragEnd)
            .axis(crate::widgets::Axis::Horizontal);
        mouse_area(swipe).on_scroll(|d| Msg::Wheel(crate::widgets::kit::wheel_px(d), 0.0)).into()
    })
}

fn wash_row(m: &Model, slot: usize, p: f32, dir: f32) -> f32 {
    let row = (slot / l::APPS_COLS) as f32;
    if !m.settings.cfg.at_bottom() {
        return row;
    }
    let incoming = iced::Size::new(l::CONTENT_W, l::app_grid_h_f(m.app_grid_h()));
    let outgoing = m.launcher.page.prev().map_or(incoming, |pg| iced::Size::new(l::CONTENT_W, l::app_grid_h(m.page_rows(pg))));
    let now = crate::widgets::transition::metrics(p, dir, outgoing, incoming, l::GRID_PAGE_TRAVEL).size.height;
    let under = l::app_grid_h(m.lit_rows()) - row * l::APP_PITCH;
    (now - under) / l::APP_PITCH
}

fn dots(m: &Model, a: f32) -> Element<'_, Msg> {
    super::presence(m, Key::AppsDots, false, a, |da| {
        let mut r = row![].spacing(l::APPS_DOT_GAP).align_y(Alignment::Center);
        for (i, w) in dot_widths(m.app_pages(), m.launcher.dot.get(), l::APPS_DOT_W, l::APPS_DOT_ACTIVE_W).into_iter().enumerate() {
            let f = (w - l::APPS_DOT_W) / (l::APPS_DOT_ACTIVE_W - l::APPS_DOT_W);
            let dot = container(Space::new(Length::Fixed(w), Length::Fixed(l::APPS_DOT_W))).style(move |_| container::Style {
                background: Some(Background::Color(mix(t::faint(da), t::primary(da), f))),
                border: Border { radius: l::APPS_DOT_RADIUS.into(), ..Default::default() },
                ..Default::default()
            });
            r = r.push(
                button(container(dot).width(Length::Fixed(w)).height(Length::Fixed(l::DOTS_H)).align_x(Alignment::Center).align_y(Alignment::Center))
                    .padding(0)
                    .style(|_, _| button::Style::default())
                    .on_press(Msg::AppsGoto(i)),
            );
        }
        let bar = mouse_area(container(r).width(Length::Fill).height(Length::Fixed(l::DOTS_H)).align_x(Alignment::Center).align_y(Alignment::Center))
            .on_scroll(|d| Msg::Wheel(crate::widgets::kit::wheel_px(d), 0.0));
        container(bar).padding(Padding { top: l::APP_GRID_GAP, ..Padding::ZERO }).into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{diff, render};

    fn ink_top(height: f32) -> f32 {
        let app: &'static App = Box::leak(Box::new(App { id: "terminal".into(), name: "Terminal".into(), ..Default::default() }));
        let (w, h) = (l::CONTENT_W as u32, (l::APP_CELL + 40.0) as u32);
        let grid = placed_in(height, vec![(app_cell(app, Some(0), None, 1, false, false, 1.0), (0.0, 0.0))]);
        let mut canvas = render::Canvas::new(w, h, 1.0);
        let mut ui = iced_runtime::UserInterface::build(grid, iced::Size::new(w as f32, h as f32), iced_runtime::user_interface::Cache::default(), canvas.renderer());
        let shot = canvas.present(&mut ui, iced::mouse::Cursor::Unavailable);
        let plain = render::backdrop(w, h);
        diff::ink_span(&shot, 0..=l::APP_CELL as u32, 0..=h - 1, |x, y| diff::luminance(&plain, x, y)).expect("the cell paints").0
    }

    #[test]
    fn a_cell_moving_through_a_grid_too_short_for_it_keeps_its_own_layout_and_is_only_cut() {
        let roomy = ink_top(l::APP_CELL + 20.0);
        for short in [l::APP_CELL - 2.0, l::APP_CELL - 8.0, l::APP_CELL - 16.0] {
            let top = ink_top(short);
            assert!((top - roomy).abs() < 0.5, "in a grid {short}px tall the cell is laid out again and its face moves from {roomy} to {top}, instead of being cut by the grid");
        }
    }
}
