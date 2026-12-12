use std::cell::RefCell;
use std::sync::OnceLock;

use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::shape::ShapeContext;
use swash::scale::image::Content;
use swash::FontRef;

const REFERENCE_PX: f32 = 64.0;

pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub fn font_path() -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", "Noto Color Emoji"]).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    path.contains("Emoji").then_some(path)
}

fn font_bytes() -> Option<&'static [u8]> {
    static BYTES: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    BYTES.get_or_init(|| std::fs::read(font_path()?).ok()).as_deref()
}

thread_local! {
    static CONTEXT: RefCell<ScaleContext> = RefCell::new(ScaleContext::new());
}

thread_local! {
    static SHAPER: RefCell<ShapeContext> = RefCell::new(ShapeContext::new());
}

pub fn glyph_id(font: FontRef<'_>, cluster: &str) -> Option<u16> {
    let mut ids = Vec::new();
    SHAPER.with(|s| {
        let mut ctx = s.borrow_mut();
        let mut shaper = ctx.builder(font).size(REFERENCE_PX).build();
        shaper.add_str(cluster);
        shaper.shape_with(|frag| {
            for g in frag.glyphs {
                ids.push(g.id);
            }
        });
    });
    match ids.as_slice() {
        [id] if *id != 0 => Some(*id),
        _ => None,
    }
}

pub fn renders(glyph: &str) -> bool {
    let Some(bytes) = font_bytes() else { return false };
    let Some(font) = FontRef::from_index(bytes, 0) else { return false };
    glyph_id(font, glyph).is_some()
}

pub fn raster(glyph: &str, px: u32) -> Option<Bitmap> {
    let bytes = font_bytes()?;
    let font = FontRef::from_index(bytes, 0)?;
    let id = glyph_id(font, glyph)?;
    let image = CONTEXT.with(|c| {
        let mut ctx = c.borrow_mut();
        let mut scaler = ctx.builder(font).size(px as f32).hint(false).build();
        Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline]).render(&mut scaler, id)
    })?;
    let (w, h) = (image.placement.width, image.placement.height);
    if w == 0 || h == 0 {
        return None;
    }
    let Content::Color = image.content else { return None };
    let rgba = image.data;
    (rgba.len() as u32 == w * h * 4).then_some(Bitmap { w, h, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequences_shape_to_one_glyph_when_the_font_has_them() {
        if font_path().is_none() {
            return;
        }
        assert!(renders("🔥"));
        assert!(renders("✌️"));
        assert!(renders("🏳️‍🌈"));
        assert!(!renders(""));
        assert!(!renders("not an emoji"));
    }

    #[test]
    fn a_glyph_rasterises_to_a_full_rgba_buffer_when_the_font_is_installed() {
        let Some(bitmap) = raster("🔥", 32) else {
            assert!(font_path().is_none(), "the emoji font is installed but rasterising failed");
            return;
        };
        assert_eq!(bitmap.rgba.len() as u32, bitmap.w * bitmap.h * 4);
        assert!(bitmap.w > 8 && bitmap.h > 8, "{}x{}", bitmap.w, bitmap.h);
        assert!(bitmap.rgba.chunks(4).any(|p| p[3] > 0), "every pixel is transparent");
    }
}
