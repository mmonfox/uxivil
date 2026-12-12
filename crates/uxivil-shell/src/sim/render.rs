use std::sync::Once;

use iced::advanced::graphics::Viewport;
use iced::advanced::renderer;
use iced::{Color, Font, Pixels, Rectangle, Size, Theme};
use iced_runtime::UserInterface;
use uxivil_model::model::Msg;

pub const TEXT_SIZE: f32 = 16.0;
pub const DEFAULT_FAMILY: &str = "Noto Sans";

pub type Ui<'a> = UserInterface<'a, Msg, Theme, iced::Renderer>;

static FONTS: Once = Once::new();

fn fc_match(pattern: &str, must_contain: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() || !path.contains(must_contain) {
        return None;
    }
    std::fs::read(path).ok()
}

pub fn install_fonts() {
    FONTS.call_once(|| {
        let mut system = iced_graphics::text::font_system().write().expect("font system");
        for bytes in crate::color_emoji() {
            system.load_font(bytes);
        }
        if let Some(bytes) = fc_match(crate::icons::FAMILY, "") {
            system.load_font(std::borrow::Cow::Owned(bytes));
        }
    });
}

pub struct Canvas {
    renderer: iced::Renderer,
    viewport: Viewport,
    theme: Theme,
}

impl Canvas {
    pub fn new(width: u32, height: u32, scale: f32) -> Self {
        install_fonts();
        let inner = iced_tiny_skia::Renderer::new(Font::with_name(DEFAULT_FAMILY), Pixels(TEXT_SIZE));
        Self {
            renderer: iced_renderer::fallback::Renderer::Secondary(inner),
            viewport: Viewport::with_physical_size(Size::new((width as f32 * scale).round() as u32, (height as f32 * scale).round() as u32), scale as f64),
            theme: Theme::Dark,
        }
    }

    pub fn logical_size(&self) -> Size {
        self.viewport.logical_size()
    }

    pub fn renderer(&mut self) -> &mut iced::Renderer {
        &mut self.renderer
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn present(&mut self, ui: &mut Ui<'_>, cursor: iced::mouse::Cursor) -> tiny_skia::Pixmap {
        let style = renderer::Style { text_color: self.theme.palette().text };
        let _ = ui.draw(&mut self.renderer, &self.theme, &style, cursor);
        self.present_raw()
    }

    pub fn present_raw(&mut self) -> tiny_skia::Pixmap {
        let size = self.viewport.physical_size();
        let mut surface = tiny_skia::Pixmap::new(size.width, size.height).expect("pixmap");
        let mut mask = tiny_skia::Mask::new(size.width, size.height).expect("mask");
        let damage = [Rectangle::with_size(self.viewport.logical_size())];
        let overlay: &[&str] = &[];
        match &mut self.renderer {
            iced_renderer::fallback::Renderer::Secondary(inner) => {
                inner.draw(&mut surface.as_mut(), &mut mask, &self.viewport, &damage, Color::TRANSPARENT, overlay);
            }
            iced_renderer::fallback::Renderer::Primary(_) => unreachable!("the simulator always renders with tiny-skia"),
        }
        let mut out = backdrop(size.width, size.height);
        out.draw_pixmap(0, 0, surface.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        out
    }
}

pub fn backdrop(width: u32, height: u32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(width, height).expect("pixmap");
    let shader = tiny_skia::LinearGradient::new(
        tiny_skia::Point::from_xy(0.0, 0.0),
        tiny_skia::Point::from_xy(width as f32, height as f32),
        vec![
            tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(0x7a, 0x7a, 0x7a, 0xff)),
            tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(0x46, 0x46, 0x46, 0xff)),
        ],
        tiny_skia::SpreadMode::Pad,
        tiny_skia::Transform::identity(),
    )
    .expect("gradient");
    let rect = tiny_skia::Rect::from_xywh(0.0, 0.0, width as f32, height as f32).expect("rect");
    pixmap.fill_rect(rect, &tiny_skia::Paint { shader, anti_alias: false, ..Default::default() }, tiny_skia::Transform::identity(), None);
    pixmap
}

pub fn save_png(pixmap: &tiny_skia::Pixmap, path: &std::path::Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut rgba = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        let a = px.alpha();
        let unmul = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
        rgba.extend_from_slice(&[unmul(px.blue()), unmul(px.green()), unmul(px.red()), a]);
    }
    let buffer: image::RgbaImage = image::ImageBuffer::from_raw(pixmap.width(), pixmap.height(), rgba).expect("buffer");
    buffer.save_with_format(path, image::ImageFormat::Png).map_err(|e| std::io::Error::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::presence::Orientation;
    use crate::widgets::Presence;
    use iced::widget::{column, container};

    fn ink_past_the_box(k: f32, from_end: bool) -> Vec<u32> {
        let ink = crate::theme::on_surface(1.0);
        let content: iced::Element<'_, Msg> = column![
            crate::widgets::kit::icon(crate::icons::MESSAGE, crate::layout::POPUP_ICON, ink),
            crate::widgets::kit::line("Chat", crate::layout::TEXT, ink),
            crate::widgets::kit::line("New message", crate::layout::TEXT, ink),
        ]
        .into();
        let cut = Presence::new(content, k, Orientation::Vertical, true);
        let cut: iced::Element<'_, Msg> = if from_end { cut.anchored_to_end().into() } else { cut.into() };
        let plate = Color::from_rgb(0.25, 0.0, 0.25);
        let plated = container(cut).style(move |_| container::Style { background: Some(iced::Background::Color(plate)), ..Default::default() });
        let (w, h) = (200u32, 200u32);
        let placed: iced::Element<'_, Msg> = container(plated).padding(iced::Padding { top: 80.0, left: 20.0, ..iced::Padding::ZERO }).into();
        let mut canvas = Canvas::new(w, h, 1.0);
        let mut ui = UserInterface::build(placed, Size::new(w as f32, h as f32), iced_runtime::user_interface::Cache::default(), canvas.renderer());
        let shot = canvas.present(&mut ui, iced::mouse::Cursor::Unavailable);
        let plain = backdrop(w, h);
        let on_plate = |y: u32| {
            (0..w)
                .filter(|&x| {
                    let [r, g, b, _] = super::super::diff::pixel(&shot, x, y);
                    r.min(b) as i32 > g as i32 + 30
                })
                .count()
                > 10
        };
        (0..h).filter(|&y| !on_plate(y) && (0..w).any(|x| super::super::diff::diff(super::super::diff::pixel(&shot, x, y), super::super::diff::pixel(&plain, x, y)) > 40)).collect()
    }

    #[test]
    fn a_box_that_cuts_its_content_from_either_end_shows_no_ink_past_its_edge_glyphs_and_text_alike() {
        let mut escaped = Vec::new();
        for from_end in [false, true] {
            for k in [0.3, 0.5, 0.7] {
                let rows = ink_past_the_box(k, from_end);
                if !rows.is_empty() {
                    escaped.push(format!("cut {} the end, k={k}: ink on rows {rows:?}", if from_end { "from" } else { "toward" }));
                }
            }
        }
        assert!(escaped.is_empty(), "the simulator draws content past the box that cuts it, which the screen does not: {escaped:#?}");
    }
}

