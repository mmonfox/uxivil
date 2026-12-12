use iced::widget::{button, column, container, row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use uxivil_model::model::{Knob, Model, Msg, ACCENT_LABELS, ACCENT_SWATCHES, ANIM_LABELS, ANIM_SCALES, POSITION_LABELS, THEME_LABELS, VIEW_LABELS};
use uxivil_model::nav::Page;
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::widgets::kit::{fit_px, icon, line, pill_button, scroll_in, screen, section_at, segmented, stepper, with_tip};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let mut col = column![].width(Length::Fill);
    col = col.push(row_of("Time", segmented(m.time_samples().into_iter().zip(0..).map(|(s, i)| (s, Msg::SetTimeFormat(i))).collect(), m.settings.time_index(), a), a));
    col = col.push(row_of("Date", segmented(m.date_samples().into_iter().zip(0..).map(|(s, i)| (s, Msg::SetDateFormat(i))).collect(), m.settings.date_index(), a), a));
    let places = POSITION_LABELS.iter().zip(0..).map(|(p, i)| (p.to_string(), Msg::SetPosition(i))).collect();
    col = col.push(row_of("Position", segmented(places, m.settings.position_index(), a), a));
    let themes = THEME_LABELS.iter().zip(0..).map(|(s, i)| (s.to_string(), Msg::SetTheme(i))).collect();
    col = col.push(row_of("Theme", segmented(themes, m.settings.theme_index(), a), a));
    col = col.push(row_of("Accent", accents(m, a), a));
    col = col.push(row_of("Columns", step(Knob::Columns, m, a), a));
    for (name, page) in [("Apps", Page::Apps), ("Files", Page::Files)] {
        let shapes = VIEW_LABELS.iter().zip(0..).map(|(v, i)| (v.to_string(), Msg::SetView(page, i))).collect();
        col = col.push(row_of(name, segmented(shapes, m.view_index(page), a), a));
    }
    let speeds = ANIM_LABELS.iter().zip(ANIM_SCALES).map(|(s, v)| (s.to_string(), Msg::SetAnimScale(v))).collect();
    col = col.push(row_of("Motion", segmented(speeds, m.settings.anim_index(), a), a));
    col = col.push(row_of("Peeks", steps(&Knob::PEEKS, m, a), a));
    col = col.push(row_of("Idle close", step(Knob::IdleClose, m, a), a));
    if m.idle.available {
        col = col.push(row_of("Lock after", step(Knob::LockAfter, m, a), a));
        col = col.push(row_of("Suspend after", step(Knob::SuspendAfter, m, a), a));
    }
    if m.caps.night {
        col = col.push(row_of("Night light", steps(&Knob::NIGHT, m, a), a));
    }
    col = col.push(row_of("Do not disturb", steps(&Knob::QUIET, m, a), a));
    col = col.push(row_of("Wallpapers", tail_text(&start_ellipsis(&m.settings.cfg.wallpaper_dir), a), a));
    if m.settings.picks_screens() {
        let screens = m.settings.screen_choices().into_iter().zip(0..).map(|(s, i)| (s, Msg::SetScreen(i))).collect();
        col = col.push(row_of("Screen", segmented(screens, m.settings.screen_index(), a), a));
    }
    col = col.push(row_of("Default apps", pill("Apps…", Msg::Go(Page::Defaults), a), a));
    col = col.push(section_at("Layout", l::SETTINGS_LEAD, a));
    col = col.push(row_of("Edit layout", pill("Edit", Msg::EditLayout, a), a));
    col = col.push(row_of("Reset layout", reset(m, a), a));
    col = col.push(row_of("Layout list", pill("Rows…", Msg::Go(Page::Tiles), a), a));
    let body = container(col).padding([0.0, l::PAD]).into();
    screen("Settings", Page::Settings, Vec::new(), a, scroll_in(body, Page::Settings, m.paging.list.offset(), l::page_body_h()))
}

fn pill<'a>(label: &'a str, msg: Msg, a: f32) -> Element<'a, Msg> {
    pill_button(line(label, l::CONTROL_TEXT, t::on_surface(a)).line_height(1.0).into(), Some(msg), a, 0.0)
}

fn reset(m: &Model, a: f32) -> Element<'_, Msg> {
    let k = m.presences.k(Key::LayoutReset);
    if k <= 0.0 {
        return pill("Reset", Msg::ResetLayout, a);
    }
    let (out_a, in_a) = crate::widgets::swap_alphas(k);
    let ask = pill_button(line("Reset?", l::CONTROL_TEXT, t::error(a * in_a)).line_height(1.0).into(), Some(Msg::ResetLayout), a, 0.0);
    crate::widgets::Transition::new(Some(pill("Reset", Msg::ResetLayout, a * out_a)), ask, k, 0.0, 0.0).into()
}

fn accents<'a>(m: &Model, a: f32) -> Element<'a, Msg> {
    let light = m.settings.cfg.theme == "light";
    let sel = m.settings.accent_index();
    let mut r = row![].spacing(l::RECENT_GAP);
    for i in 0..ACCENT_SWATCHES {
        let (fill, label, mark) = match ACCENT_LABELS.get(i) {
            Some(label) => (i as u8, *label, None),
            None => (m.settings.wallpaper_accent, "Wallpaper", Some(icons::WALL)),
        };
        r = r.push(with_tip(accent_dot(fill, mark, light, sel == Some(i), i, a), label.to_string(), a));
    }
    r.into()
}

fn accent_dot<'a>(accent: u8, mark: Option<&'static str>, light: bool, selected: bool, pick: usize, a: f32) -> Element<'a, Msg> {
    let fill = t::accent_swatch(accent, light, a);
    let ring = l::WALL_RING;
    let side = Length::Fixed(l::RECENT_SWATCH - 2.0 * ring);
    let face: Element<'a, Msg> = match mark {
        Some(glyph) => icon(glyph, l::ICON_S, t::on_primary(a)).into(),
        None => Space::new(side, side).into(),
    };
    let dot = container(face).width(side).height(side).align_x(Alignment::Center).align_y(Alignment::Center).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: (l::RECENT_SWATCH / 2.0).into(), ..Default::default() },
        ..Default::default()
    });
    button(container(dot).padding(ring))
        .padding(0)
        .style(move |_, s| button::Style {
            background: None,
            border: Border {
                radius: (l::RECENT_SWATCH / 2.0).into(),
                width: if selected { ring } else if matches!(s, button::Status::Hovered) { 1.0 } else { 0.0 },
                color: t::on_surface(a),
            },
            ..Default::default()
        })
        .on_press(Msg::SetAccent(pick))
        .into()
}

fn steps<'a>(knobs: &[Knob], m: &Model, a: f32) -> Element<'a, Msg> {
    let mut r = row![].spacing(l::GAP_S).align_y(Alignment::Center);
    for k in knobs {
        r = r.push(with_tip(step(*k, m, a), k.label(), a));
    }
    r.into()
}

fn step<'a>(k: Knob, m: &Model, a: f32) -> Element<'a, Msg> {
    stepper(k.shown(k.get(&m.settings.cfg)), Msg::SettingsStep(k, -1), Msg::SettingsStep(k, 1), a)
}

fn tail_text<'a>(s: &str, a: f32) -> Element<'a, Msg> {
    line(fit_px(s, l::SETTINGS_CONTROL_W * 0.62, l::CONTROL_TEXT), l::CONTROL_TEXT, t::on_surface_variant(a)).line_height(1.0).into()
}

fn row_of<'a>(label: &'a str, control: Element<'a, Msg>, a: f32) -> Element<'a, Msg> {
    let body = row![
        container(line(label, l::TEXT, t::on_surface(a)).line_height(1.0)).width(Length::Fill).clip(true),
        control,
    ]
    .spacing(l::GAP_S)
    .align_y(Alignment::Center);
    container(body)
        .width(Length::Fill)
        .height(Length::Fixed(l::SETTINGS_ROW_H))
        .padding(Padding { left: l::SETTINGS_LEAD, ..Padding::ZERO })
        .align_y(Alignment::Center)
        .into()
}

pub fn start_ellipsis(path: &str) -> String {
    if path.is_empty() {
        return "Not set".to_string();
    }
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 2 {
        return path.to_string();
    }
    format!("…/{}", parts[parts.len() - 2..].join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_wallpaper_path_keeps_its_last_two_names() {
        assert_eq!(start_ellipsis("/home/user/pics/wall"), "…/pics/wall");
        assert_eq!(start_ellipsis("/home/user/pics/wall/"), "…/pics/wall");
        assert_eq!(start_ellipsis("/srv/pics"), "/srv/pics");
        assert_eq!(start_ellipsis(""), "Not set");
    }
}
