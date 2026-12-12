use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use swash::scale::{Render, ScaleContext, Source};
use swash::FontRef;

const REFERENCE_PX: f32 = 512.0;

pub fn font_path(pattern: &str) -> Option<String> {
    static PATHS: OnceLock<Mutex<PathCache>> = OnceLock::new();
    let mut paths = crate::lock::held(PATHS.get_or_init(|| Mutex::new(HashMap::new())));
    paths.entry(pattern.to_string()).or_insert_with(|| fc_match(pattern)).clone()
}

fn fc_match(pattern: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!path.is_empty()).then_some(path)
}

type PathCache = HashMap<String, Option<String>>;
type FontCache = HashMap<String, Option<&'static [u8]>>;
type InkCache = HashMap<(String, char, u32), Option<Ink>>;
type AdvanceCache = HashMap<(String, char), Option<f32>>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    pub ratio: f32,
    pub center: f32,
}

fn font_bytes(pattern: &str) -> Option<&'static [u8]> {
    let file = font_path(pattern)?;
    static FONTS: OnceLock<Mutex<FontCache>> = OnceLock::new();
    let mut fonts = crate::lock::held(FONTS.get_or_init(|| Mutex::new(HashMap::new())));
    *fonts.entry(file).or_insert_with_key(|file| std::fs::read(file).ok().map(|b| &*Box::leak(b.into_boxed_slice())))
}

fn fallback_pattern(family: &str, ch: char) -> String {
    format!("{family}:charset={:x}", ch as u32)
}

fn drawing(family: &str, ch: char) -> Option<(FontRef<'static>, u16)> {
    let found = |pattern: &str| {
        let font = FontRef::from_index(font_bytes(pattern)?, 0)?;
        let id = font.charmap().map(ch);
        (id != 0).then_some((font, id))
    };
    found(family).or_else(|| (!ch.is_ascii()).then(|| found(&fallback_pattern(family, ch))).flatten())
}

fn measure(family: &str, ch: char, px: f32) -> Option<Ink> {
    let (font, id) = drawing(family, ch)?;
    thread_local! {
        static CONTEXT: RefCell<ScaleContext> = RefCell::new(ScaleContext::new());
    }
    let image = CONTEXT.with(|c| {
        let mut ctx = c.borrow_mut();
        let mut scaler = ctx.builder(font).size(px).hint(true).build();
        Render::new(&[Source::Outline]).render(&mut scaler, id)
    })?;
    let height = image.placement.height as f32;
    let top = image.placement.top as f32;
    (height > 0.0).then_some(Ink { ratio: height / px, center: (top - height / 2.0) / px })
}

pub fn ink_at(family: &str, ch: char, px: f32) -> Option<Ink> {
    static INKS: OnceLock<Mutex<InkCache>> = OnceLock::new();
    let inks = INKS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (family.to_string(), ch, px.to_bits());
    let mut inks = crate::lock::held(inks);
    if let Some(i) = inks.get(&key) {
        return *i;
    }
    let i = measure(family, ch, px);
    inks.insert(key, i);
    i
}

pub fn advance_em(family: &str, ch: char) -> Option<f32> {
    static ADVANCES: OnceLock<Mutex<AdvanceCache>> = OnceLock::new();
    let advances = ADVANCES.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (family.to_string(), ch);
    let mut advances = crate::lock::held(advances);
    if let Some(a) = advances.get(&key) {
        return *a;
    }
    let a = measure_advance(family, ch);
    advances.insert(key, a);
    a
}

fn measure_advance(family: &str, ch: char) -> Option<f32> {
    let (font, id) = drawing(family, ch)?;
    let w = font.glyph_metrics(&[]).scale(REFERENCE_PX).advance_width(id);
    (w > 0.0).then_some(w / REFERENCE_PX)
}

pub fn ink(family: &str, ch: char) -> Option<Ink> {
    ink_at(family, ch, REFERENCE_PX)
}

pub fn blank(s: &str) -> bool {
    s.chars().all(|c| c.is_whitespace() || matches!(c, '\u{2800}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{feff}' | '\u{3164}' | '\u{115f}' | '\u{1160}' | '\u{ffa0}' | '\u{180e}' | '\u{034f}' | '\u{17b4}' | '\u{17b5}'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const NERD: &str = "EnvyCodeR Nerd Font Mono";

    #[test]
    fn a_glyph_measures_a_fraction_of_its_em() {
        let Some(i) = ink(NERD, '\u{f057e}') else {
            return;
        };
        assert!(i.ratio > 0.1 && i.ratio < 2.0, "{}", i.ratio);
        assert_eq!(ink(NERD, '\u{f057e}'), Some(i));
    }

    #[test]
    fn accented_latin_letters_are_in_the_default_font() {
        for c in "ąčéñöüßøåłĄČÉÑÖÜØÅŁ".chars() {
            assert!(advance_em("sans-serif", c).is_some(), "{c} is not in Noto Sans, so a name written with it would be measured by guess");
        }
    }

    #[test]
    fn what_the_renderer_falls_back_to_is_what_gets_measured() {
        let full = advance_em("sans-serif", '日').expect("a character that is drawn is a character that can be measured");
        assert!((full - 1.0).abs() < 0.05, "an ideograph is a full em wide: {full}");
        let half = advance_em("sans-serif", 'ｱ').expect("halfwidth katakana");
        assert!(half < 0.6, "halfwidth katakana is half of one, which the old guess of a whole em was not: {half}");
        assert!(ink("sans-serif", '日').is_some(), "and it inks, so anything centring it has a height to centre");
    }

    #[test]
    fn a_font_file_is_read_once_however_many_characters_fall_back_to_it() {
        let ideographs: Vec<char> = ('一'..='龥').step_by(853).collect();
        let files: HashSet<String> = ideographs.iter().map(|&c| fallback_pattern("sans-serif", c)).chain(["sans-serif".to_string()]).filter_map(|p| font_path(&p)).collect();
        let copies: HashSet<*const u8> = ideographs.iter().filter_map(|&c| drawing("sans-serif", c)).map(|(font, _)| font.data.as_ptr()).collect();
        assert!(copies.len() <= files.len(), "{} ideographs drawn from {} font files held {} copies of them", ideographs.len(), files.len(), copies.len());
    }

    #[test]
    fn a_missing_glyph_has_no_measurement() {
        assert_eq!(ink(NERD, '\u{10fffd}'), None);
    }

    #[test]
    fn two_volume_glyphs_ink_to_different_heights_around_one_centre() {
        let Some(quiet) = ink(NERD, '\u{f075f}') else { return };
        let loud = ink(NERD, '\u{f057f}').expect("a measured family measures every glyph it draws");
        assert!((loud.ratio - quiet.ratio).abs() > 0.1, "the two volume glyphs really do ink to different heights");
        assert!((loud.center - quiet.center).abs() < 0.01, "yet both sit at one height above the baseline");
    }

    #[test]
    fn a_full_width_glyph_advances_further_than_a_latin_one() {
        let Some(latin) = advance_em(NERD, 'M') else { return };
        let wide = advance_em(NERD, '\u{3042}').or_else(|| advance_em("sans-serif", '\u{3042}'));
        assert!(latin > 0.2 && latin < 1.5, "a latin advance is about half an em: {latin}");
        if let Some(w) = wide {
            assert!(w >= latin, "a full width glyph is never narrower than a latin one: {w} vs {latin}");
        }
        assert_eq!(advance_em(NERD, 'M'), Some(latin), "the advance is remembered");
        assert_eq!(advance_em(NERD, '\u{10fffd}'), None, "a glyph the family lacks has no advance");
    }

}
