use iced::widget::{column, container, row, stack, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Size, Vector};
use uxivil_model::blocks::{self, Block};
use uxivil_model::model::{block_key, day_weeks, pal_key, tile_key, DayCell, Geom, Item, Meter, Model, Msg, Rect, Which};
use uxivil_model::motion::lerp;
use uxivil_model::tiles::{span_w, spans, Tile};
use uxivil_model::nav::Page;
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{chev, empty, empty_line, face_btn, fitted, fitted_in, focus_ring, section_air, ibtn, ibtn_sized, ibtn_tip_sized, icon, line, mix, pill_button, slot_outline, text_px, tile, tile_fg, with_tip, with_tip_when, Shape, TileFace};
use crate::widgets::{Hover, Inert, Slide, Transition};
use crate::widgets::ring::Ring;
use crate::widgets::slider::Slider;

use super::presence;

const ART_CACHE: usize = 8;

pub const PALETTE_FOOTER: [(&str, &str, Page); 2] = [(icons::DRAG, "Layout", Page::Tiles), (icons::COG, "Settings", Page::Settings)];

thread_local! {
    static ART: std::cell::RefCell<std::collections::HashMap<String, Option<iced::widget::image::Handle>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

fn media_text_px(w: f32) -> f32 {
    w - 4.0 * l::ICON_BTN - 4.0 * l::GAP_XS
}

pub fn page(m: &Model, n: u8, a: f32) -> Element<'_, Msg> {
    let editing = m.drag.live && n == m.board();
    let k = if editing { m.palette_k() } else { 0.0 };
    let w = l::CONTENT_W;
    let cells = block_cells(m, n);
    let body: Element<'_, Msg> = if editing { stacked(m, n, &cells, w, k, a) } else { flowed(m, n, &cells, w, k, a) };
    let filled = column![body, presence(m, Key::DashEmpty(n), false, a, |ka| empty(icons::DASHBOARD, "Drag widgets in from the editor", ka))];
    container(filled).padding([0.0, l::PAD]).into()
}

fn flowed<'a>(m: &'a Model, n: u8, cells: &[(Block, f32, f32)], w: f32, k: f32, a: f32) -> Element<'a, Msg> {
    let mut col = column![].width(Length::Fill);
    for (b, _, gap) in cells {
        col = col.push(with_gap(*gap, block(m, n, *b, w, k, a)));
    }
    col.into()
}

fn stacked<'a>(m: &'a Model, n: u8, cells: &[(Block, f32, f32)], w: f32, k: f32, a: f32) -> Element<'a, Msg> {
    let slots = blocks::stack(&stack_cells(cells));
    let mut layers: Vec<Element<'a, Msg>> = vec![Space::new(Length::Fill, Length::Fixed(blocks::span(&stack_cells(cells)))).into()];
    for ((b, h, _), slot) in cells.iter().zip(&slots) {
        let y = (slot.y + m.offset(Item::Block(*b)).1).round();
        let shape = Shape::row(*h);
        let body: Element<'a, Msg> = if m.busy(Item::Block(*b)) {
            slot_outline(shape, a)
        } else {
            outlined(m, Item::Block(*b), true, block(m, n, *b, w, k, a), shape, a)
        };
        layers.push(container(body).padding(Padding { top: y, ..Padding::ZERO }).into());
    }
    stack(layers).width(Length::Fill).into()
}

fn stack_cells(cells: &[(Block, f32, f32)]) -> Vec<(f32, f32)> {
    cells.iter().map(|(_, h, gap)| (*gap, *h)).collect()
}

fn with_gap<'a>(gap: f32, inner: Element<'a, Msg>) -> Element<'a, Msg> {
    if gap <= 0.0 {
        return inner;
    }
    container(inner).padding(Padding { top: gap, ..Padding::ZERO }).into()
}

type Ks<'a> = &'a dyn Fn(Key) -> f32;

fn now(m: &Model) -> impl Fn(Key) -> f32 + '_ {
    |k| m.presences.k(k)
}

pub fn block_cells(m: &Model, n: u8) -> Vec<(Block, f32, f32)> {
    block_cells_at(m, n, &now(m))
}

fn block_cells_at(m: &Model, n: u8, ks: Ks) -> Vec<(Block, f32, f32)> {
    let mut out = Vec::new();
    let mut above = 0.0f32;
    for b in m.shown_blocks_on(n) {
        let k = ks(block_key(n, b));
        out.push((b, (body_h(m, b) * k).round(), (l::BLOCK_GAP * above * k).round()));
        above = above.max(k);
    }
    out
}

fn body_h(m: &Model, b: Block) -> f32 {
    m.block_h(b, rest_h(m, b)).round()
}

fn rest_h(m: &Model, b: Block) -> f32 {
    if m.drag.live && !m.item_available(Item::Block(b)) {
        return l::ROW_H;
    }
    match b {
        Block::Tiles => {
            let shown = m.shown_tiles().len();
            if shown == 0 {
                return l::EMPTY_LINE_H;
            }
            l::grid_h(shown.div_ceil(m.tile_columns().max(1)), l::TILE_H)
        }
        Block::Media => l::media_block_h(),
        Block::Script(name) => l::script_block_h(script_detail(m, name).is_some(), script_weeks(m, name).is_some()),
        _ => l::ROW_H,
    }
}

fn block<'a>(m: &'a Model, n: u8, b: Block, w: f32, k: f32, a: f32) -> Element<'a, Msg> {
    presence(m, block_key(n, b), false, a, move |ba| {
        let body = container(block_body(m, b, w, ba)).width(Length::Fixed(w));
        if k <= 0.0 {
            return body.into();
        }
        draggable(m, Item::Block(b), Inert::new(body, true).into(), l::PALETTE_ROW_RADIUS, ba)
    })
}

fn plate<'a>(body: Element<'a, Msg>, k: f32, a: f32, radius: f32) -> Element<'a, Msg> {
    if k <= 0.0 {
        return body;
    }
    container(body)
        .style(move |_| container::Style {
            background: Some(Background::Color(t::surface_container_highest(0.92 * a * k))),
            border: Border { radius: radius.into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.38 * k), offset: Vector::new(0.0, 4.0 * k), blur_radius: 16.0 * k },
            ..Default::default()
        })
        .into()
}

fn draggable<'a>(m: &'a Model, item: Item, body: Element<'a, Msg>, radius: f32, a: f32) -> Element<'a, Msg> {
    Hover::new(plate(body, m.cue(item), a, radius), move |over| Msg::HoverItem(item, over)).into()
}

fn hollow<'a>(m: &'a Model, b: Block, a: f32) -> Element<'a, Msg> {
    row![lead(icon(block_glyph(m, b), l::ICON, t::faint(a))), line(m.item_label(Item::Block(b)), l::TEXT, t::faint(a)).line_height(1.0)]
        .spacing(l::GAP_S)
        .align_y(Alignment::Center)
        .height(Length::Fixed(l::ROW_H))
        .into()
}

fn block_body<'a>(m: &'a Model, b: Block, w: f32, a: f32) -> Element<'a, Msg> {
    if m.drag.live && !m.item_available(Item::Block(b)) {
        return hollow(m, b, a);
    }
    let focus = m.dash_focus() == Some(Item::Block(b));
    let body = match b {
        Block::Volume => level_row(
            with_tip(ibtn(icons::volume(m.audio.volume, m.audio.muted), Msg::ToggleMute, a, false), if m.audio.muted { "Unmute" } else { "Mute" }, a),
            m.levels.vol_shown.get(),
            Which::Vol,
            true,
            chev(Msg::Go(Page::Audio), a),
            a,
        ),
        Block::Mic => {
            let level = m.audio.mic.as_ref();
            let muted = level.is_some_and(|x| x.muted);
            let value = level.map(|x| x.volume as f32 / 100.0).unwrap_or(0.0);
            level_row(with_tip(ibtn(if muted { icons::MIC_OFF } else { icons::MIC }, Msg::ToggleMicMute, a, false), if muted { "Unmute microphone" } else { "Mute microphone" }, a), value, Which::Mic, false, chev(Msg::Go(Page::Input), a), a)
        }
        Block::Brightness => level_row(
            lead(icon(icons::BRIGHTNESS, l::ICON, t::on_surface_variant(a))),
            m.backlight.percent as f32 / 100.0,
            Which::Bright,
            false,
            Space::new(Length::Fixed(l::CHEVRON_W), Length::Fixed(0.0)).into(),
            a,
        ),
        Block::Media => media(m, w, a),
        Block::Tiles => tile_grid(m, w, a),
        Block::System => system_row(m, w, a),
        Block::Script(name) => script_row(m, name, a),
    };
    container(body)
        .style(move |_| container::Style {
            background: focus.then(|| Background::Color(t::wash(0.06 * a))),
            border: focus_ring(focus, l::ROW_H / 2.0, a),
            ..Default::default()
        })
        .into()
}

fn level_row<'a>(lead: Element<'a, Msg>, value: f32, which: Which, eared: bool, tail: Element<'a, Msg>, a: f32) -> Element<'a, Msg> {
    row![
        lead,
        Slider::new(value, a, eared, move |v| Msg::Drag(which, 0, v), move |v| Msg::Release(which, 0, v)).view(),
        tail,
    ]
    .spacing(l::GAP_S)
    .align_y(Alignment::Center)
    .into()
}

fn media(m: &Model, w: f32, a: f32) -> Element<'_, Msg> {
    let Some(p) = m.player() else {
        return Space::new(Length::Fill, Length::Fixed(l::ROW_H)).into();
    };
    let times = times_row(m, a);
    let px = media_text_px(w) - times.0;
    let pr = m.playback.who.progress();
    let (out_a, in_a) = crate::widgets::swap_alphas(pr);
    let outgoing = m.playback.who.prev().and_then(|k| m.player_of(k)).map(|q| titles(q, px, a * out_a));
    let text: Element<'_, Msg> = Transition::new(outgoing, titles(p, px, a * in_a), pr, 0.0, 0.0).into();
    let head = row![
        art(m, p, a),
        container(row![container(text).width(Length::Fill).clip(true), times.1].align_y(Alignment::Center)).width(Length::Fill),
        ibtn_tip_sized(icons::PREV, l::MEDIA_ICON, l::ICON_BTN, "Previous", p.can_prev.then_some(Msg::MediaPrev), a, false),
        play_ring(m, p.playing, a),
        ibtn_tip_sized(icons::NEXT, l::MEDIA_ICON, l::ICON_BTN, "Next", p.can_next.then_some(Msg::MediaNext), a, false),
    ]
    .spacing(l::GAP_XS)
    .align_y(Alignment::Center);
    head.into()
}

fn play_ring(m: &Model, playing: bool, a: f32) -> Element<'_, Msg> {
    let button = ibtn_tip_sized(if playing { icons::PAUSE } else { icons::PLAY }, l::MEDIA_ICON, l::MEDIA_RING - 2.0 * l::MEDIA_RING_W, if playing { "Pause" } else { "Play" }, Some(Msg::MediaPlayPause), a, false);
    let centred = container(button).width(Length::Fixed(l::MEDIA_RING)).height(Length::Fixed(l::MEDIA_RING)).align_x(Alignment::Center).align_y(Alignment::Center);
    let k = m.presences.k(Key::MediaTrack);
    if k <= 0.0 {
        return centred.into();
    }
    let ring = Ring::new(m.media_fraction(), a * k, l::MEDIA_RING).seek(Msg::MediaPress, Msg::MediaDrag, Msg::MediaRelease).view();
    stack![ring, centred].into()
}

fn titles<'a>(p: &uxivil_core::media::Player, px: f32, a: f32) -> Element<'a, Msg> {
    let title = if p.title.is_empty() { &p.identity } else { &p.title };
    let sub = if p.artist.is_empty() { &p.identity } else { &p.artist };
    column![
        fitted(title, px, l::TEXT, t::on_surface(a)),
        fitted(sub, px, l::TEXT_S, t::on_surface_variant(a)),
    ]
    .spacing(l::ROW_GAP)
    .into()
}

fn times_row(m: &Model, a: f32) -> (f32, Element<'_, Msg>) {
    let (played, total) = m.media_times();
    let label = format!("{played} / {total}");
    let px = text_px(&label, l::MEDIA_TIME_TEXT) + l::GAP_XS;
    let k = m.presences.k(Key::MediaTimes);
    let body = presence(m, Key::MediaTimes, true, a, move |ka| {
        container(line(label, l::MEDIA_TIME_TEXT, t::on_surface_variant(ka)).line_height(1.0)).padding(Padding { left: l::GAP_XS, ..Padding::ZERO }).into()
    });
    (px * k, body)
}

fn art<'a>(m: &'a Model, p: &uxivil_core::media::Player, a: f32) -> Element<'a, Msg> {
    let body = media_face(m, p, l::MEDIA_ART, l::ICON, a);
    let tip = if m.media.count() > 1 { "Next player" } else { "Show the player" };
    with_tip(face_btn(body, l::ICON_BTN, Msg::MediaIcon, a), tip, a)
}

pub(crate) fn media_face<'a>(m: &'a Model, p: &uxivil_core::media::Player, size: f32, icon_size: f32, a: f32) -> Element<'a, Msg> {
    let pr = m.playback.art.progress();
    let (out_a, in_a) = crate::widgets::swap_alphas(pr);
    let outgoing = m.playback.art.prev().and_then(|k| m.art_of(k)).map(|q| face(q, size, icon_size, a * out_a));
    Transition::new(outgoing, face(p, size, icon_size, a * in_a), pr, 0.0, 0.0).into()
}

fn face<'a>(p: &uxivil_core::media::Player, size: f32, icon_size: f32, a: f32) -> Element<'a, Msg> {
    match thumb(&p.art_url) {
        Some(h) => iced::widget::image(h).width(Length::Fixed(size)).height(Length::Fixed(size)).opacity(a).into(),
        None => icon(icons::MUSIC, icon_size, if p.playing { t::primary(a) } else { t::on_surface_variant(a) }),
    }
}

pub(crate) fn thumb(url: &str) -> Option<iced::widget::image::Handle> {
    if url.is_empty() {
        return None;
    }
    ART.with(|c| {
        if let Some(h) = c.borrow().get(url) {
            return h.clone();
        }
        let made = uxivil_core::media::art(url, (l::MEDIA_ART * 2.0) as u32, l::MEDIA_ART_RADIUS * 2.0)
            .map(|i| iced::widget::image::Handle::from_rgba(i.w, i.h, i.rgba));
        let mut cache = c.borrow_mut();
        if cache.len() >= ART_CACHE {
            let oldest = cache.keys().next().cloned();
            if let Some(k) = oldest {
                cache.remove(&k);
            }
        }
        cache.insert(url.to_string(), made.clone());
        made
    })
}

fn lead(inner: Element<'_, Msg>) -> Element<'_, Msg> {
    container(inner)
        .width(Length::Fixed(l::ICON_BTN))
        .height(Length::Fixed(l::ICON_BTN))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

pub fn grid_cells(m: &Model) -> Vec<uxivil_model::tiles::Cell> {
    let w = l::CONTENT_W;
    let shown = m.shown_tiles().len();
    let cols = m.tile_columns();
    uxivil_model::tiles::cells(shown, cols, l::tile_cell_in(w, cols), l::TILE_GAP, l::TILE_H)
}

pub(crate) fn tile_grid(m: &Model, w: f32, a: f32) -> Element<'_, Msg> {
    let shown = m.shown_tiles();
    if shown.is_empty() {
        return empty_line("No tiles — long-press to edit", a);
    }
    let cols = m.tile_columns();
    let cell = l::tile_cell_in(w, cols);
    let rows = tile_rows(&shown, cols);
    if m.drag.live {
        return arranged(m, rows, cell, w, a);
    }
    let h = l::TILE_H;
    let mut grid = column![].spacing(l::TILE_GAP);
    for (ri, tiles) in rows.into_iter().enumerate() {
        let last = tiles.len().saturating_sub(1);
        let mut r = row![].spacing(l::TILE_GAP).align_y(Alignment::Center);
        for (ci, (t, col)) in tiles.into_iter().enumerate() {
            let k = m.tile_span_k(t);
            let wide = span_w(cell, l::TILE_GAP, col, 2);
            let tw = lerp(span_w(cell, l::TILE_GAP, col, 1), wide, k);
            let label = l::tile_label(wide, tw, h, k);
            let corner = ri == 0 && ci == last;
            r = r.push(presence(m, tile_key(t), true, a, move |ta| {
                let body = a_tile(m, t, tw, h, label, k, ta);
                if !corner {
                    return body;
                }
                let pencil = presence(m, Key::TilesEdit, true, ta, |k| ibtn_tip_sized(icons::PENCIL, l::ICON_S, l::ICON_BTN_S, "Edit layout", Some(Msg::GridEdit(true)), k, false));
                let edit = container(pencil).width(Length::Fill).height(Length::Fill).align_x(Alignment::End).align_y(Alignment::Start);
                Hover::new(stack![body, edit], Msg::HoverTiles).into()
            }));
        }
        grid = grid.push(r);
    }
    grid.into()
}

fn tile_rows(shown: &[Tile], cols: usize) -> Vec<Vec<(Tile, usize)>> {
    let mut it = shown.iter().copied();
    spans(shown.len(), cols)
        .into_iter()
        .map(|row| {
            let mut col = 0;
            row.into_iter()
                .filter_map(|span| {
                    let at = (it.next()?, col);
                    col += span;
                    Some(at)
                })
                .collect()
        })
        .collect()
}

fn arranged<'a>(m: &'a Model, rows: Vec<Vec<(Tile, usize)>>, cell: f32, w: f32, a: f32) -> Element<'a, Msg> {
    let mut layers: Vec<Element<'a, Msg>> = vec![Space::new(Length::Fixed(w), Length::Fixed(body_h(m, Block::Tiles))).into()];
    for ((t, col), rest) in rows.into_iter().flatten().zip(grid_cells(m)) {
        let r = m.tile_drawn(t, rest);
        let k = m.tile_span_k(t);
        let label = l::tile_label(span_w(cell, l::TILE_GAP, col, 2), r.w, r.h, k);
        let face = presence(m, tile_key(t), true, a, move |ta| Inert::new(a_tile(m, t, r.w, r.h, label, k, ta), true).into());
        layers.push(placed(m, t, r, face, a));
    }
    stack(layers).into()
}

fn placed<'a>(m: &'a Model, t: Tile, r: Rect, body: Element<'a, Msg>, a: f32) -> Element<'a, Msg> {
    let item = Item::Tile(t);
    let shape = Shape::soft(Length::Fixed(r.w), r.h);
    let body = if m.busy(item) { slot_outline(shape, a) } else { outlined(m, item, true, draggable(m, item, body, l::PALETTE_ROW_RADIUS, a), shape, a) };
    Slide::new(body, r.x).lift(r.y).into()
}

pub fn outlined<'a>(m: &Model, item: Item, at_home: bool, body: Element<'a, Msg>, shape: Shape, a: f32) -> Element<'a, Msg> {
    if !m.drag.live {
        return body;
    }
    let k = if m.is_on(item) == at_home { m.outline_k(item) } else { 0.0 };
    stack![body, slot_outline(shape, a * k)].into()
}

fn full_form<'a>(m: &'a Model, item: Item, a: f32) -> Element<'a, Msg> {
    let w = l::CONTENT_W;
    match item {
        Item::Pill(i) => container(super::pill::face(m, i, a)).height(Length::Fixed(l::PILL_BTN_H)).into(),
        Item::Tile(t) => {
            let (tw, th) = m.geom().form(Item::Tile(t));
            a_tile(m, t, tw, th, (0.0, 0.0), 0.0, a)
        }
        Item::Block(b) => container(block_body(m, b, w, a)).width(Length::Fixed(w)).height(Length::Fixed(rest_h(m, b))).into(),
    }
}

pub fn ghost(m: &Model, a: f32) -> Option<Element<'_, Msg>> {
    let (item, x, y) = m.ghost()?;
    let f = m.morph();
    let lift = m.lift(item);
    let (w, h) = m.held_size();
    let (full_a, icon_a) = match item {
        Item::Tile(_) => (0.0, a),
        _ => (a * (1.0 - uxivil_model::motion::ramp(f, 0.5, 1.0)), a * uxivil_model::motion::ramp(f, 0.0, 0.5)),
    };
    let (fw, fh) = m.geom().form(item);
    let mut layers: Vec<Element<'_, Msg>> = vec![Space::new(Length::Fixed(w), Length::Fixed(h)).into()];
    if full_a > 0.0 {
        let boxed = container(full_form(m, item, full_a)).width(Length::Fixed(fw)).height(Length::Fixed(fh));
        layers.push(crate::widgets::Presence::window(boxed, Size::new(fw, fh), Size::new(w, h)).centered().into());
    }
    if icon_a > 0.0 {
        let glyph = match item {
            Item::Tile(t) => {
                let wide = m.geom().cells.iter().map(|c| c.w).fold(w, f32::max);
                let k = m.tile_span_k(t);
                a_tile(m, t, w, h, l::tile_label(wide, w, h, k), k, icon_a)
            }
            Item::Block(b) => glyph_face(block_glyph(m, b), w, h, icon_a),
            Item::Pill(i) => glyph_face(super::pill::chip_icon(m, i), w, h, icon_a),
        };
        layers.push(glyph);
    }
    let on = match item {
        Item::Tile(t) => m.tile_on_k(t),
        _ => 0.0,
    };
    let carried = mix(t::wash(0.06 * a), t::primary_container(0.8 * a), on);
    let landed = mix(t::wash(0.02 * a), t::primary_container(0.65 * a), on);
    let fill = mix(carried, landed, f);
    let held = container(Inert::new(stack(layers).width(Length::Fixed(w)).height(Length::Fixed(h)), true))
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius: (h / 3.0).into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.38 * lift), offset: Vector::new(0.0, 4.0 * lift), blur_radius: 16.0 * lift },
            ..Default::default()
        });
    Some(container(held).padding(Padding { left: x, top: y, ..Padding::ZERO }).into())
}

fn a_tile(m: &Model, t: Tile, w: f32, h: f32, (label_w, label_box): (f32, f32), k: f32, a: f32) -> Element<'_, Msg> {
    let Some(press) = m.tile_press(t) else { return Space::new(Length::Fixed(w), Length::Fixed(h)).into() };
    let px = l::tile_icon(h);
    let on = m.tile_on_k(t);
    let focus = m.dash_focus() == Some(Item::Tile(t));
    let face = TileFace { width: w, height: h, on, alpha: a, label_w, label_box, span: k, stacked: false, focus };
    let named = |s: &str| (s.to_string(), s.to_string());
    let (g, (label, tip)): (&str, (String, String)) = match t {
        Tile::Wifi => {
            let n = &m.net;
            let tip = match (&n.wifi, n.wifi_enabled, n.wired) {
                (Some(w), _, _) => w.ssid.clone(),
                (None, false, _) => "Wi-Fi off".to_string(),
                (None, true, true) => "Wired".to_string(),
                (None, true, false) => "Wi-Fi".to_string(),
            };
            (if n.wifi_enabled { icons::wifi(n.wifi.as_ref().map(|w| w.signal).unwrap_or(100)) } else { icons::WIFI_OFF }, (tip.clone(), tip))
        }
        Tile::Bt => {
            let tip = match (m.bt.powered, m.bt.devices.iter().find(|d| d.connected)) {
                (false, _) => "Bluetooth off".to_string(),
                (true, Some(d)) => d.name.clone(),
                (true, None) => "Bluetooth".to_string(),
            };
            (if m.bt.powered { icons::BLUETOOTH } else { icons::BLUETOOTH_OFF }, (tip.clone(), tip))
        }
        Tile::Air => (icons::AIRPLANE, ("Airplane".into(), "Airplane mode".into())),
        Tile::Dnd => (icons::DND, named("Do not disturb")),
        Tile::Kb => {
            let layout = m.kb.layouts.get(m.kb.index);
            (icons::KEYBOARD, (layout.map(|l| l.name()).unwrap_or_default(), format!("Keyboard layout · {}", layout.map(|l| l.badge()).unwrap_or_default())))
        }
        Tile::Night => (icons::NIGHT, named("Night light")),
        Tile::Shot => (icons::CAMERA, ("Screenshot".into(), "Screenshot region".into())),
        Tile::Record => (icons::RECORD, ("Record".into(), if m.rec.on { "Stop recording" } else { "Record a region" }.into())),
        Tile::Pick => (icons::EYEDROPPER, ("Pick a color".into(), m.color.recents.first().map(|c| format!("Pick a color · last {c}")).unwrap_or_else(|| "Pick a color".to_string()))),
        Tile::Vpn => {
            let name = m.net.vpns.iter().find(|v| v.active).or_else(|| m.net.vpns.first()).map(|v| v.name.clone()).unwrap_or_default();
            (icons::VPN, (name.clone(), name))
        }
        Tile::Power => (icons::POWER, named("Power")),
        Tile::Wall => (icons::WALL, named("Wallpaper")),
        Tile::Emoji => (icons::EMOTICON, named("Emoji")),
        Tile::Settings => (icons::COG, named("Settings")),
        Tile::Files => (icons::FOLDER, named("Files")),
        Tile::Caffeine => (icons::COFFEE, ("Caffeine".into(), if m.caffeine.on { "Caffeine · keeping awake" } else { "Caffeine" }.into())),
        Tile::Clipboard => (icons::CLIPBOARD, named("Clipboard")),
        Tile::Timer => (icons::HOURGLASS, ("Timer".into(), if m.timer.armed() { format!("Timer · {} left", m.timer_text()) } else { "Timer".to_string() })),
        Tile::Profile => {
            let current = m.profile_label();
            let tip = if current.is_empty() { "Power profile".to_string() } else { format!("Power profile · {current}") };
            (icons::GAUGE, (current, tip))
        }
        Tile::Script(name) => {
            let said = m.script_of(name);
            let title = said.map(|s| s.label.clone()).unwrap_or_default();
            let tip = match said.map(|s| s.text.trim()).filter(|x| !x.is_empty()) {
                Some(text) => format!("{title} · {text}"),
                None => title.clone(),
            };
            (script_glyph(m, name), (title, tip))
        }
    };
    tile(face, icon(g, px, tile_fg(on, a)), Some(label), tip, press, m.tile_page(t))
}

fn system_row(m: &Model, w: f32, a: f32) -> Element<'_, Msg> {
    let cell = l::tile_cell_in(w, Meter::ALL.len());
    let gauges = Meter::ALL.into_iter().enumerate().map(|(i, g)| gauge(m, g, span_w(cell, l::TILE_GAP, i, 1), a));
    Row::with_children(gauges).spacing(l::TILE_GAP).align_y(Alignment::Center).height(Length::Fixed(l::ROW_H)).into()
}

fn gauge(m: &Model, g: Meter, w: f32, a: f32) -> Element<'_, Msg> {
    let text = m.meter_text(g);
    let tip = format!("{} · {text}", g.label());
    let warns = m.meter_warns(g);
    let ring = Ring::new(m.meter_shown(g), a, l::MEDIA_RING).color(if warns { t::error(a) } else { t::primary(a) });
    let ink = if warns { t::error(a) } else { t::on_surface(a) };
    let glyph = container(icon(meter_glyph(g), l::MEDIA_ICON, t::on_surface_variant(a))).center(Length::Fixed(l::MEDIA_RING));
    let room = l::gauge_text_w(w);
    let face = row![stack![ring.view(), glyph], fitted_in(&text, room, room, l::TEXT_S, ink)].spacing(l::GAP_XS).align_y(Alignment::Center);
    with_tip(container(face).width(Length::Fixed(w)).into(), tip, a)
}

fn meter_glyph(g: Meter) -> &'static str {
    match g {
        Meter::Cpu => icons::CHIP,
        Meter::Memory => icons::MEMORY,
        Meter::Disk => icons::HARDDISK,
        Meter::Heat => icons::THERMOMETER,
    }
}

fn script_detail<'a>(m: &'a Model, name: &str) -> Option<&'a str> {
    m.script_of(name).map(|s| s.detail.as_str()).filter(|d| !d.trim().is_empty())
}

fn script_weeks(m: &Model, name: &str) -> Option<Vec<[Option<DayCell>; 7]>> {
    let said = m.script_of(name).filter(|s| !s.days.is_empty())?;
    Some(day_weeks(&said.days, said.day?, l::DAY_WEEKS))
}

fn script_row<'a>(m: &'a Model, name: &'static str, a: f32) -> Element<'a, Msg> {
    if let Some(weeks) = script_weeks(m, name) {
        return day_grid(weeks, a);
    }
    let said = m.script_of(name);
    let title = said.map(|s| s.label.clone()).unwrap_or_default();
    let value = said.map(|s| s.text.clone()).unwrap_or_default();
    let detail = script_detail(m, name);
    let mut left = column![line(title, l::TEXT, t::on_surface(a)).line_height(1.0)].spacing(1);
    if let Some(detail) = detail {
        left = left.push(line(detail, l::TEXT_S, t::dim(a)).line_height(1.0));
    }
    row![
        lead(icon(script_glyph(m, name), l::ICON, t::on_surface_variant(a))),
        container(left).width(Length::Fill).clip(true),
        container(line(value, l::TEXT, t::on_surface_variant(a)).line_height(1.0)).align_y(Alignment::Center),
    ]
    .spacing(l::GAP_S)
    .align_y(Alignment::Center)
    .into()
}

fn day_grid<'a>(weeks: Vec<[Option<DayCell>; 7]>, a: f32) -> Element<'a, Msg> {
    let columns = weeks.into_iter().map(|week| Column::with_children(week.into_iter().map(|day| day_cell(day, a))).spacing(l::DAY_GAP).into());
    Row::with_children(columns).spacing(l::DAY_GAP).into()
}

fn day_cell<'a>(day: Option<DayCell>, a: f32) -> Element<'a, Msg> {
    let side = Length::Fixed(l::DAY_CELL);
    let Some(day) = day else { return Space::new(side, side).into() };
    let fill = match day.level {
        0 => t::wash(l::QUICK_IDLE_WASH * a),
        n => t::primary(a * l::DAY_SHADES[(n as usize).min(l::DAY_SHADES.len()) - 1]),
    };
    let face = container(Space::new(side, side)).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: l::DAY_RADIUS.into(), ..Default::default() },
        ..Default::default()
    });
    with_tip(face.into(), day.said(), a)
}

fn card_h_at(m: &Model, ks: Ks) -> f32 {
    let mut cells = stack_cells(&block_cells_at(m, m.board(), ks));
    cells.push((0.0, (l::EMPTY_H * ks(Key::DashEmpty(m.board()))).round()));
    blocks::span(&cells) + 2.0 * l::PAD
}

fn section_rows(items: &[Item], ks: Ks) -> Vec<f32> {
    items.chunks(l::PALETTE_COLS).map(|c| c.iter().map(|i| ks(pal_key(*i))).fold(0.0, f32::max)).collect()
}

fn palette_content_at(m: &Model, ks: Ks) -> f32 {
    let sections = m.palette_sections();
    let rows: Vec<Vec<f32>> = sections.iter().map(|(_, items)| section_rows(items, ks)).collect();
    let parts: Vec<&[f32]> = rows.iter().map(|r| r.as_slice()).collect();
    l::palette_h_with_empty(&parts, ks(Key::PalEmpty))
}

pub fn item_label(m: &Model, item: Item) -> String {
    let name = m.item_label(item);
    match item {
        Item::Tile(_) => name,
        Item::Block(_) => format!("{name} · dashboard"),
        Item::Pill(_) => format!("{name} · island"),
    }
}

fn block_glyph(m: &Model, b: Block) -> &'static str {
    match b {
        Block::Volume => icons::volume(m.audio.volume, m.audio.muted),
        Block::Mic => {
            if m.audio.mic.as_ref().is_some_and(|x| x.muted) {
                icons::MIC_OFF
            } else {
                icons::MIC
            }
        }
        Block::Brightness => icons::BRIGHTNESS,
        Block::Media => icons::MUSIC,
        Block::System => icons::CHIP,
        Block::Tiles => icons::APPS,
        Block::Script(name) => script_glyph(m, name),
    }
}

fn script_glyph(m: &Model, name: &'static str) -> &'static str {
    match m.script_of(name).map(|s| s.icon.trim()).filter(|i| !i.is_empty()) {
        Some(i) => uxivil_model::scripts::intern(i),
        None => icons::TERMINAL,
    }
}

fn glyph_face<'a>(glyph: &'a str, w: f32, h: f32, a: f32) -> Element<'a, Msg> {
    container(icon(glyph, l::tile_icon(h), tile_fg(0.0, a)))
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(t::wash(0.02 * a))),
            border: Border { radius: (h / 3.0).into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

pub fn action_face<'a>(m: &'a Model, item: Item, w: f32, h: f32, a: f32) -> Element<'a, Msg> {
    match item {
        Item::Tile(t) => a_tile(m, t, w, h, (0.0, 0.0), 0.0, a),
        Item::Block(b) => glyph_face(block_glyph(m, b), w, h, a),
        Item::Pill(i) => glyph_face(super::pill::chip_icon(m, i), w, h, a),
    }
}

pub fn pair_target(m: &Model) -> f32 {
    let at = |ks: Ks| palette_content_at(m, ks).max(card_h_at(m, ks));
    let before = |k| m.presences.rest(k, false);
    let after = |k| m.presences.rest(k, true);
    at(&now(m)).max(at(&before).min(at(&after)))
}

pub fn pair_h(m: &Model) -> f32 {
    m.pair_reached().max(pair_target(m))
}

pub fn palette(m: &Model, a: f32) -> Element<'_, Msg> {
    let sections = m.palette_sections();
    let h = pair_h(m);
    let tips = !m.dragging();
    let mut col = column![];
    col = col.push(presence(m, Key::PalEmpty, false, a, |k| empty_line("Everything is on the dashboard", k)));
    let mut above = 0.0f32;
    for (label, items) in &sections {
        if items.is_empty() {
            continue;
        }
        let lk = items.iter().map(|i| m.presences.k(pal_key(*i))).fold(0.0, f32::max);
        let coming = items.iter().any(|i| m.presences.entering(pal_key(*i)));
        let head = section_air(label, l::PALETTE_SECTION_INSET, above * l::PALETTE_SECTION_AIR, a * lk);
        col = col.push(crate::widgets::presence(head, lk, false, coming));
        above = above.max(lk);
        for chunk in items.chunks(l::PALETTE_COLS) {
            let mut r = row![].spacing(l::TILE_GAP).align_y(Alignment::Center);
            for item in chunk {
                let face = presence(m, pal_key(*item), true, a, move |ka| {
                    let shape = Shape::soft(Length::Fixed(l::PALETTE_CELL), l::PALETTE_CELL);
                    if m.busy(*item) {
                        return slot_outline(shape, ka);
                    }
                    outlined(m, *item, false, Inert::new(action_face(m, *item, l::PALETTE_CELL, l::PALETTE_CELL, ka), true).into(), shape, ka)
                });
                r = r.push(with_tip_when(tips, face, item_label(m, *item), a));
            }
            let rk = chunk.iter().map(|i| m.presences.k(pal_key(*i))).fold(0.0, f32::max);
            let coming = chunk.iter().any(|i| m.presences.entering(pal_key(*i)));
            let row_body = container(r).padding(Padding { top: l::TILE_GAP, ..Padding::ZERO });
            col = col.push(crate::widgets::presence(row_body.into(), rk, false, coming));
        }
    }
    let done = pill_button(line("Done", l::TEXT, t::on_surface(a)).line_height(1.0).into(), Some(Msg::GridEdit(false)), a, 0.0);
    let mut bar = row![].align_y(Alignment::Center);
    for (glyph, tip, page) in PALETTE_FOOTER {
        bar = bar.push(with_tip_when(tips, ibtn_sized(glyph, l::ICON_S, l::PILL_BTN_H, Some(Msg::Go(page)), a, false), tip, a));
    }
    let bar = bar.push(Space::new(Length::Fill, Length::Fixed(0.0))).push(done);
    container(column![col, Space::new(Length::Fill, Length::Fill), container(bar).padding(Padding { top: l::BLOCK_GAP, ..Padding::ZERO })])
        .width(Length::Fixed(l::PALETTE_W))
        .height(Length::Fixed(h))
        .padding(l::PAD)
        .into()
}

pub fn geometry(m: &Model) -> Geom {
    let k = m.palette_k();
    let x = l::card_x(k);
    let cells = block_cells(m, m.board());
    let (pill, chips) = super::pill::geometry(m);
    let slots = blocks::stack(&stack_cells(&cells));
    let card_h = card_h_at(m, &now(m));
    let card_y = l::card_top(m.settings.cfg.at_bottom(), card_h);
    let top = card_y + l::PAD;
    let body_x = x + l::PAD;
    let mut out = Geom {
        card: Rect { x, y: card_y, w: l::PANEL_W, h: card_h },
        palette: Rect::default(),
        grid: (body_x, top),
        cells: grid_cells(m),
        tiles: Vec::new(),
        blocks: cells.iter().zip(&slots).map(|((b, _, _), s)| (*b, Rect { x: x + l::PAD, y: top + s.y, w: l::CONTENT_W, h: s.h })).collect(),
        pal: Vec::new(),
        pal_cell: (l::PALETTE_CELL, l::PALETTE_CELL),
        forms: Vec::new(),
        pill,
        chips,
        board: m.board(),
    };
    match out.blocks.iter().find(|(b, _)| *b == Block::Tiles) {
        Some((_, r)) => out.grid = (body_x, r.y),
        None => out.cells.clear(),
    }
    let (gx, gy) = out.grid;
    out.tiles = m
        .shown_tiles()
        .into_iter()
        .zip(&out.cells)
        .map(|(t, c)| (t, Rect { x: gx + c.x, y: gy + c.y, w: c.w, h: c.h }))
        .collect();
    out.forms = forms(m, &out);
    if k <= 0.0 {
        return out;
    }
    let px = l::palette_x(k);
    let ph = pair_h(m);
    let pair_y = if m.settings.cfg.at_bottom() { card_y + card_h - ph } else { card_y };
    let sections = m.palette_sections();
    let counts: Vec<usize> = sections.iter().map(|(_, items)| items.len()).collect();
    out.pal = sections
        .into_iter()
        .flat_map(|(_, items)| items)
        .zip(l::palette_slots(&counts))
        .map(|(item, (x, y))| (item, Rect { x: px + x, y: pair_y + y, w: l::PALETTE_CELL, h: l::PALETTE_CELL }))
        .collect();
    out.palette = Rect { x: px, y: pair_y, w: l::PALETTE_W, h: ph };
    out
}

fn forms(m: &Model, g: &Geom) -> Vec<(Item, (f32, f32))> {
    let w = l::CONTENT_W;
    let side = l::TILE_H;
    m.every_item()
        .into_iter()
        .map(|item| {
            let drawn = |r: &Rect| (r.w, r.h);
            let size = match item {
                Item::Tile(t) => g.tiles.iter().find(|(x, _)| *x == t).map(|(_, r)| drawn(r)).unwrap_or((side, side)),
                Item::Block(b) => (w, rest_h(m, b)),
                Item::Pill(i) => Some(g.rect(item)).filter(|r| r.w > 0.0).map(|r| drawn(&r)).unwrap_or((super::pill::item_px(m, i), l::PILL_BTN_H)),
            };
            (item, size)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dashboard_block_leaving_from_the_top_takes_the_gap_under_it_along() {
        let sim = crate::sim::Sim::new(&crate::sim::Options::default());
        let m = &sim.model;
        let shown = m.shown_blocks();
        assert!(shown.len() >= 2, "a dashboard with a block under the first one: {shown:?}");
        let first = block_key(0, shown[0]);
        let gap_under = |k: f32| block_cells_at(m, 0, &|key| if key == first { k } else { 1.0 })[1].2;
        assert_eq!(gap_under(1.0), l::BLOCK_GAP, "at rest the second block keeps one gap from the first");
        let mut last = gap_under(1.0);
        for i in (0..=20).rev() {
            let g = gap_under(i as f32 / 20.0);
            assert!(g <= last, "the gap only closes while the first block leaves");
            last = g;
        }
        assert_eq!(gap_under(0.0), 0.0, "with the first block gone to nothing the second is the first, so dropping it moves nothing");
    }
    use std::time::{Duration, Instant};
    use uxivil_core::media;
    use uxivil_model::model::{Features, Msg};

    fn dashboard() -> Model {
        let now = Instant::now();
        let mut m = Model::new(Features::default(), now);
        m.update(Msg::Start, now);
        m.update(
            Msg::Media(media::Media {
                players: vec![media::Player {
                    bus: "a".into(),
                    identity: "a".into(),
                    title: "One".into(),
                    playing: true,
                    can_seek: true,
                    track: "/t".into(),
                    length: Duration::from_secs(200),
                    ..Default::default()
                }],
            }),
            now,
        );
        m.update(Msg::GridEdit(true), now);
        for i in 1..200 {
            m.update(Msg::Tick, now + Duration::from_millis(16 * i));
        }
        m
    }

    #[test]
    fn a_block_reports_the_rect_its_body_fills_with_the_gaps_between_the_rects() {
        let m = dashboard();
        let g = geometry(&m);
        assert!(g.blocks.len() >= 3, "{:?}", g.blocks.iter().map(|(b, _)| b.name()).collect::<Vec<_>>());
        let tall = g.blocks.iter().map(|(_, r)| r.h).fold(0.0_f32, f32::max);
        let short = g.blocks.iter().map(|(_, r)| r.h).fold(f32::MAX, f32::min);
        assert!(tall > short, "the dashboard mixes block heights, so a swap has something to get wrong");
        for (b, r) in &g.blocks {
            assert_eq!((r.w, r.h), g.form(Item::Block(*b)), "{} rests in exactly the form it is drawn as", b.name());
        }
        for w in g.blocks.windows(2) {
            assert_eq!(w[1].1.y - (w[0].1.y + w[0].1.h), l::BLOCK_GAP, "one gap between neighbours, outside both rects");
        }
        assert_eq!(g.blocks[0].1.y, l::CARD_TOP + l::PAD, "the first block sits one frame pad from the top");
        let last = g.blocks.last().expect("a block").1;
        assert_eq!(g.card.y + g.card.h - (last.y + last.h), l::PAD, "and the last the same pad from the bottom");
    }

    #[test]
    fn the_tile_grid_starts_at_the_top_of_the_tiles_block_body() {
        let m = dashboard();
        let g = geometry(&m);
        let tiles = g.blocks.iter().find(|(b, _)| *b == Block::Tiles).expect("the tiles block").1;
        assert_eq!(g.grid, (tiles.x, tiles.y), "the grid is the tiles block body, not a guess offset from its slot");
        for (_, r) in &g.tiles {
            assert!(r.y >= tiles.y && r.y + r.h <= tiles.y + tiles.h + 0.5, "every cell lands inside the block that holds it");
        }
    }

    #[test]
    fn an_island_item_reports_the_rect_its_chip_fills() {
        use uxivil_model::pill_items::PillItem;
        let m = dashboard();
        let g = geometry(&m);
        assert!(g.pill.len() >= 3, "{:?}", g.pill.len());
        let wide = g.pill.iter().map(|(_, r)| r.w).fold(0.0_f32, f32::max);
        let narrow = g.pill.iter().map(|(_, r)| r.w).fold(f32::MAX, f32::min);
        assert!(wide > narrow, "the island mixes chip widths, so a swap has something to get wrong");
        for (i, r) in &g.pill {
            assert_eq!((r.w, r.h), g.form(Item::Pill(*i)), "{i:?} rests in exactly the chip it is drawn as");
        }
        for (n, c, r) in &g.chips {
            assert_eq!((r.w, r.h), g.form(Item::Pill(*c)), "{c:?} on tab {n} rests in exactly the chip it is drawn as");
        }
        for w in g.pill.windows(2) {
            assert!(w[1].1.x >= w[0].1.x + w[0].1.w, "tabs never overlap: {:?} then {:?}", w[0].0, w[1].0);
        }
        let tab = g.rect(Item::Pill(PillItem::Dash(0)));
        let chips: Vec<(PillItem, Rect)> = g.chips.iter().filter(|(n, _, _)| *n == 0).map(|(_, c, r)| (*c, *r)).collect();
        assert!(chips.len() >= 2, "the stub machine shows several chips");
        for w in chips.windows(2) {
            assert!(w[1].1.x >= w[0].1.x + w[0].1.w, "chips never overlap: {:?} then {:?}", w[0].0, w[1].0);
        }
        for (i, r) in &chips {
            assert!(r.x >= tab.x + l::PILL_BTN_PAD && r.x + r.w <= tab.x + tab.w - l::PILL_BTN_PAD, "{i:?} sits inside the status tab's padding");
        }
        assert_eq!(crate::views::pill::item_px(&m, PillItem::Dash(0)), tab.w, "the tab's resting width is the width its chips add up to");
    }

    use super::PALETTE_FOOTER;

    #[test]
    fn every_palette_footer_button_carries_a_tooltip_label() {
        assert!(!PALETTE_FOOTER.is_empty());
        for (glyph, tip, _) in PALETTE_FOOTER {
            assert!(!glyph.is_empty());
            assert!(!tip.trim().is_empty(), "icon-only footer button without a label");
        }
    }
}
