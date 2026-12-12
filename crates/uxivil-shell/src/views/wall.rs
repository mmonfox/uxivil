use std::path::PathBuf;

use iced::widget::{button, container, image, row, Space};
use iced::{Alignment, Border, Element, Length};
use uxivil_core::wallpaper::{Wall, THUMB_H, THUMB_RADIUS, THUMB_W};
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{Pictures, listing, empty, ibtn_tip, padded};

use super::Spaced;

const COLS: usize = 2;

thread_local! {
    static THUMBS: Pictures<PathBuf> = Pictures::default();
}

fn handle(w: &Wall) -> Option<image::Handle> {
    let th = w.thumb.as_ref()?;
    Some(THUMBS.with(|p| p.handle(&w.path, th)))
}

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let cell_w = THUMB_W as f32 + 2.0 * (l::WALL_RING + l::WALL_GAP);
    let gap = (l::CONTENT_W - COLS as f32 * cell_w) / (COLS as f32 - 1.0);
    let mut grid = Spaced::new(gap);
    grid = grid.present(m, Key::WallEmpty, a, |k| empty(icons::WALL, "No images in the wallpaper folder", k));
    let walls: Vec<&Wall> = m.wall.black.iter().chain(&m.wall.list).collect();
    for chunk in walls.chunks(COLS) {
        let mut r = row![].spacing(gap).align_y(Alignment::Start);
        for w in chunk {
            r = r.push(cell(w, m.wall.current.as_ref() == Some(&w.path), a));
        }
        grid = grid.row(r);
    }
    let right = vec![ibtn_tip(icons::FOLDER, "Choose folder", Msg::WallPickDir, a, false)];
    listing("Wallpaper", right, a, padded(grid.into()), Page::Wall, m.paging.list.offset())
}

fn cell(w: &Wall, current: bool, a: f32) -> Element<'_, Msg> {
    let pic: Element<'_, Msg> = match handle(w) {
        Some(h) => image(h).width(Length::Fixed(THUMB_W as f32)).height(Length::Fixed(THUMB_H as f32)).opacity(a).into(),
        None => Space::new(Length::Fixed(THUMB_W as f32), Length::Fixed(THUMB_H as f32)).into(),
    };
    let ring = l::WALL_RING + l::WALL_GAP;
    let frame = container(pic).padding(ring).style(move |_| container::Style {
        border: Border { radius: (THUMB_RADIUS + ring).into(), width: l::WALL_RING, color: if current { t::primary(a) } else { iced::Color::TRANSPARENT } },
        ..Default::default()
    });
    button(frame).padding(0).style(|_, _| button::Style { background: None, ..Default::default() }).on_press(Msg::WallPick(w.path.clone())).into()
}
