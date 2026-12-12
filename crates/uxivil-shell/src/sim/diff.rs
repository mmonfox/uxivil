#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diff {
    pub bbox: Option<(u32, u32, u32, u32)>,
    pub changed: u64,
    pub total: u64,
}

impl Diff {
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.changed as f64 / self.total as f64
        }
    }

    pub fn describe(&self) -> String {
        match self.bbox {
            None => "identical".into(),
            Some((x0, y0, x1, y1)) => format!("bbox {x0},{y0} {}x{} changed {:.4}", x1 - x0 + 1, y1 - y0 + 1, self.fraction()),
        }
    }
}

pub fn compare(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> Result<Diff, String> {
    if a.width() != b.width() || a.height() != b.height() {
        return Err(format!("size mismatch {}x{} vs {}x{}", a.width(), a.height(), b.width(), b.height()));
    }
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut changed = 0u64;
    let (left, right) = (a.pixels(), b.pixels());
    for y in 0..a.height() {
        for x in 0..a.width() {
            let i = (y * a.width() + x) as usize;
            if left[i] != right[i] {
                changed += 1;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let total = a.width() as u64 * a.height() as u64;
    Ok(Diff { bbox: (changed > 0).then_some((x0, y0, x1, y1)), changed, total })
}

pub fn load(path: &std::path::Path) -> Result<tiny_skia::Pixmap, String> {
    tiny_skia::Pixmap::load_png(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn bbox_of_ink(pixmap: &tiny_skia::Pixmap, background: &tiny_skia::Pixmap) -> Option<(u32, u32, u32, u32)> {
    compare(pixmap, background).ok().and_then(|d| d.bbox)
}

pub fn luminance(shot: &tiny_skia::Pixmap, x: u32, y: u32) -> u32 {
    let p = shot.pixels()[(y * shot.width() + x) as usize];
    (p.red() as u32 * 299 + p.green() as u32 * 587 + p.blue() as u32 * 114) / 1000
}

pub fn lit_pixels(shot: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>, min_lum: u32) -> usize {
    let mut n = 0;
    for y in yr {
        for x in xr.clone() {
            if x >= shot.width() || y >= shot.height() {
                continue;
            }
            if luminance(shot, x, y) >= min_lum {
                n += 1;
            }
        }
    }
    n
}

pub fn ink_rows_in(shot: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>, min_lum: u32) -> Option<(u32, u32)> {
    let lit: Vec<u32> = yr.filter(|y| lit_pixels(shot, xr.clone(), *y..=*y, min_lum) > 0).collect();
    Some((*lit.first()?, *lit.last()?))
}

pub fn ink_rows(shot: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>, background: u32) -> Option<(u32, u32)> {
    let peak = yr.clone().flat_map(|y| xr.clone().map(move |x| (x, y))).filter(|(x, y)| *x < shot.width() && *y < shot.height()).map(|(x, y)| luminance(shot, x, y)).max()?;
    if peak <= background {
        return None;
    }
    ink_rows_in(shot, xr, yr, background + (peak - background) / 2)
}

pub fn ink_span(shot: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>, background: impl Fn(u32, u32) -> u32) -> Option<(f32, f32)> {
    let ink = |x: u32, y: u32| luminance(shot, x, y).saturating_sub(background(x, y));
    let row_peak = |y: u32| xr.clone().filter(|x| *x < shot.width() && y < shot.height()).map(|x| ink(x, y)).max().unwrap_or(0);
    ink_extent(yr, row_peak)
}

pub fn ink_width(shot: &tiny_skia::Pixmap, xr: std::ops::RangeInclusive<u32>, yr: std::ops::RangeInclusive<u32>, background: impl Fn(u32, u32) -> u32) -> Option<(f32, f32)> {
    let ink = |x: u32, y: u32| luminance(shot, x, y).saturating_sub(background(x, y));
    let column_peak = |x: u32| yr.clone().filter(|y| x < shot.width() && *y < shot.height()).map(|y| ink(x, y)).max().unwrap_or(0);
    ink_extent(xr, column_peak)
}

fn ink_extent(lines: std::ops::RangeInclusive<u32>, line_peak: impl Fn(u32) -> u32) -> Option<(f32, f32)> {
    let peak = lines.clone().map(&line_peak).max()?;
    if peak == 0 {
        return None;
    }
    let coverage = |i: u32| line_peak(i) as f32 / peak as f32;
    let inked: Vec<u32> = lines.filter(|i| coverage(*i) > 0.1).collect();
    let (first, last) = (*inked.first()?, *inked.last()?);
    Some((first as f32 + 1.0 - coverage(first), last as f32 + coverage(last)))
}

pub fn card_bottom(shot: &tiny_skia::Pixmap, frame_left: f32) -> f32 {
    let bg = pixel(shot, (frame_left + 3.0) as u32, (crate::layout::CARD_TOP + crate::layout::CARD_RADIUS + 5.0) as u32);
    let x = (frame_left + crate::layout::PANEL_W / 2.0) as u32;
    ((crate::layout::CARD_TOP as u32)..shot.height())
        .rev()
        .find(|&y| diff(pixel(shot, x, y), bg) < 6)
        .map(|y| y as f32 + 1.0)
        .unwrap_or(crate::layout::CARD_TOP)
}

pub fn card_edges(shot: &tiny_skia::Pixmap, y: u32) -> (f32, f32) {
    let plain = super::render::backdrop(shot.width(), shot.height());
    let lit = |x: u32| diff(pixel(shot, x, y), pixel(&plain, x, y)) > 25;
    let left = (0..shot.width()).find(|x| lit(*x)).unwrap_or(0);
    let right = (0..shot.width()).rev().find(|x| lit(*x)).unwrap_or(0);
    (left as f32, right as f32)
}

pub fn diff(a: [u8; 4], b: [u8; 4]) -> i32 {
    let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
    d(a[0], b[0]).max(d(a[1], b[1])).max(d(a[2], b[2]))
}

pub fn pixel(shot: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 4] {
    let p = shot.pixels()[y as usize * shot.width() as usize + x as usize];
    [p.red(), p.green(), p.blue(), p.alpha()]
}
