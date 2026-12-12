

use crate::poll::{cmd, has_bin};

const HISTORY_MAX: usize = 12;
const SETTLE_MS: u64 = 320;

pub fn available() -> bool {
    has_bin("hyprpicker") || (has_bin("grim") && has_bin("slurp"))
}

pub async fn pick() -> Option<String> {
    tokio::time::sleep(std::time::Duration::from_millis(SETTLE_MS)).await;
    let raw = if has_bin("hyprpicker") {
        cmd("hyprpicker", &["-f", "hex", "-b"]).await?
    } else {
        let geom = pick_region().await?;
        let ppm = grab_region(&geom, "ppm").await?;
        ppm_pixel(&ppm)?
    };
    let hex = parse_hex(&raw);
    tracing::debug!(?raw, ?hex, "colour picked");
    let hex = hex?;
    remember(&hex);
    copy(&hex);
    Some(hex)
}

pub async fn pick_region() -> Option<String> {
    cmd("slurp", &["-p"]).await
}

pub async fn drag_region() -> Option<String> {
    cmd("slurp", &[]).await
}

pub async fn grab_region(geom: &str, format: &str) -> Option<Vec<u8>> {
    let out = tokio::process::Command::new("grim").args(["-g", geom, "-t", format, "-"]).output().await.ok()?;
    out.status.success().then_some(out.stdout)
}

fn ppm_pixel(ppm: &[u8]) -> Option<String> {
    let mut fields = ppm.splitn(5, |c: &u8| c.is_ascii_whitespace());
    if fields.next()? != b"P6" {
        return None;
    }
    let (_w, _h, _max) = (fields.next()?, fields.next()?, fields.next()?);
    let px = fields.next()?;
    Some(format!("#{:02X}{:02X}{:02X}", px.first()?, px.get(1)?, px.get(2)?))
}

pub fn parse_hex(s: &str) -> Option<String> {
    s.split_whitespace().filter(|t| t.contains('#')).filter_map(one_hex).next_back().or_else(|| s.split_whitespace().filter_map(one_hex).next_back())
}

fn one_hex(token: &str) -> Option<String> {
    let t = token.trim_start_matches('\u{1b}');
    let t = t.rsplit('m').next().unwrap_or(t).trim_start_matches('#');
    let digits: String = t.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if digits.len() != t.chars().count() && !t[digits.len()..].is_empty()
        && !t[digits.len()..].chars().all(|c| matches!(c, ',' | ';' | ')' | '"' | '\'')) {
            return None;
        }
    let full: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits[..6].to_string(),
        _ => return None,
    };
    Some(format!("#{}", full.to_uppercase()))
}

pub fn rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h.get(..6).unwrap_or("000000"), 16).unwrap_or(0);
    (((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8)
}

pub fn rgb_string(hex: &str) -> String {
    let (r, g, b) = rgb(hex);
    format!("rgb({r}, {g}, {b})")
}

pub fn hsl_of_rgb(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    (h, s, l)
}

pub const ACCENT_DARK: [[u32; 5]; 6] = [
    [0xD0BCFF, 0x381E72, 0x4F378B, 0xEADDFF, 0x4A4458],
    [0x9ECAFF, 0x00315C, 0x11467E, 0xD6E3FF, 0x3C4858],
    [0x7FD8B4, 0x00391E, 0x0C522F, 0x9AF4C5, 0x3D4A40],
    [0xFFD08A, 0x452B00, 0x673F00, 0xFFDEA6, 0x4D4233],
    [0xFFB1C8, 0x5E1133, 0x7D2A48, 0xFFD9E4, 0x4C3B40],
    [0xB9E27C, 0x2F3300, 0x445000, 0xD4ED9C, 0x454A39],
];

pub const ACCENT_LIGHT: [[u32; 5]; 6] = [
    [0x6750A4, 0xFFFFFF, 0xEADDFF, 0x21005D, 0xE8DEF8],
    [0x0057A6, 0xFFFFFF, 0xD6E3FF, 0x001C3A, 0xDAE2F9],
    [0x1E7D4D, 0xFFFFFF, 0xB6F2C9, 0x00210F, 0xD9E8DD],
    [0x8A5300, 0xFFFFFF, 0xFFDEA6, 0x2B1700, 0xF0E3D0],
    [0xA3134F, 0xFFFFFF, 0xFFD9E4, 0x3E0021, 0xF2E0E6],
    [0x5B6900, 0xFFFFFF, 0xE3F58E, 0x1A1F00, 0xE3E8D3],
];

pub fn accent_hues() -> [f32; 6] {
    ACCENT_DARK.map(|row| hsl_of_rgb((row[0] >> 16) as u8, (row[0] >> 8) as u8, row[0] as u8).0)
}

pub fn nearest_hue(h: f32, hues: &[f32]) -> usize {
    let dist = |a: f32, b: f32| {
        let d = (a - b).abs() % 360.0;
        d.min(360.0 - d)
    };
    hues.iter().enumerate().min_by(|(_, a), (_, b)| dist(h, **a).total_cmp(&dist(h, **b))).map(|(i, _)| i).unwrap_or(0)
}

pub fn hsl_string(hex: &str) -> String {
    let (r, g, b) = rgb(hex);
    let (h, s, l) = hsl_of_rgb(r, g, b);
    format!("hsl({}, {}%, {}%)", h.round(), (s * 100.0).round(), (l * 100.0).round())
}

pub fn is_dark(hex: &str) -> bool {
    let (r, g, b) = rgb(hex);
    let luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
    luma < 140.0
}

pub fn copy(text: &str) {
    if !can_copy() {
        return;
    }
    let _ = std::process::Command::new("wl-copy")
        .args(["--", text])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

pub fn can_copy() -> bool {
    has_bin("wl-copy")
}

const HISTORY: &str = "colors";

pub fn history() -> Vec<String> {
    crate::mru::load_with(HISTORY, HISTORY_MAX, parse_hex)
}

pub fn remember(hex: &str) {
    crate::mru::remember_soon(HISTORY, hex, HISTORY_MAX, parse_hex);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grabbed_ppm_reads_as_the_colour_of_its_one_pixel() {
        let ppm = [b"P6\n1 1\n255\n".as_slice(), &[0x1a, 0x2b, 0x3c]].concat();
        assert_eq!(ppm_pixel(&ppm).as_deref(), Some("#1A2B3C"));
        assert_eq!(ppm_pixel(b"not a ppm at all"), None);
        assert_eq!(ppm_pixel(b""), None);
    }

    #[test]
    fn hex_shapes() {
        assert_eq!(parse_hex("#d0bcff").as_deref(), Some("#D0BCFF"));
        assert_eq!(parse_hex("d0bcff\n").as_deref(), Some("#D0BCFF"));
        assert_eq!(parse_hex("#abc").as_deref(), Some("#AABBCC"));
        assert_eq!(parse_hex("#d0bcffff").as_deref(), Some("#D0BCFF"));
        assert_eq!(parse_hex("nope"), None);
        assert_eq!(parse_hex(""), None);
    }

    #[tokio::test]
    async fn history_keeps_the_newest_first_without_repeats() {
        let dir = std::env::temp_dir().join(format!("uxivil-colors-{}", std::process::id()));
        let path = dir.join("colors");
        let _ = std::fs::remove_dir_all(&dir);
        let save = |hex: String| {
            let path = path.clone();
            async move { crate::mru::remember_at(path, &hex, HISTORY_MAX, parse_hex).await }
        };
        let read = || crate::mru::load_at(&path, HISTORY_MAX, parse_hex);

        save("#112233".to_string()).await;
        save("#445566".to_string()).await;
        save("#112233".to_string()).await;
        assert_eq!(read(), ["#112233", "#445566"], "picking a colour again moves it back to the front");

        for i in 0..HISTORY_MAX + 4 {
            save(format!("#0000{i:02X}")).await;
        }
        assert_eq!(read().len(), HISTORY_MAX);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hex_survives_chatter_around_it() {
        assert_eq!(parse_hex("[picker] picking\n#d0bcff\n").as_deref(), Some("#D0BCFF"));
        assert_eq!(parse_hex("rgb(1, 2, 3)"), None);
        assert_eq!(parse_hex("decade #ff0000").as_deref(), Some("#FF0000"));
    }

    #[test]
    fn conversions() {
        assert_eq!(rgb("#D0BCFF"), (208, 188, 255));
        assert_eq!(rgb_string("#000000"), "rgb(0, 0, 0)");
        assert_eq!(hsl_string("#FF0000"), "hsl(0, 100%, 50%)");
        assert_eq!(hsl_string("#FFFFFF"), "hsl(0, 0%, 100%)");
        assert!(is_dark("#141218"));
        assert!(!is_dark("#D0BCFF"));
    }

    #[test]
    fn the_nearest_hue_wraps_past_the_top_of_the_circle() {
        let hues = [10.0, 170.0, 350.0];
        assert_eq!(nearest_hue(358.0, &hues), 2, "358 sits only 8 away from 350 once the circle wraps, closer than straight-line 10");
        assert_eq!(nearest_hue(5.0, &hues), 0);
        assert_eq!(nearest_hue(180.0, &hues), 1);
        assert_eq!(nearest_hue(90.0, &[]), 0, "nothing to compare against never panics");
    }
}
