
use iced::Font;

pub const FAMILY: &str = "EnvyCodeR Nerd Font Mono";
pub const FONT: Font = Font::with_name(FAMILY);
pub const SCALE: f32 = 1.5;
pub const INK: f32 = 0.75;
const REFITS: usize = 4;

pub const BELL: &str = "\u{f009a}";
pub const BELL_OFF: &str = "\u{f009b}";
pub const KEYBOARD: &str = "\u{f030c}";
pub const VPN: &str = "\u{f0582}";
pub const BLUETOOTH: &str = "\u{f00af}";
pub const BLUETOOTH_OFF: &str = "\u{f00b2}";
pub const BLUETOOTH_CONNECTED: &str = "\u{f00b1}";
pub const ETHERNET: &str = "\u{f0200}";
pub const WIFI_OFF: &str = "\u{f05aa}";
pub const LOCK: &str = "\u{f033e}";
pub const POWER: &str = "\u{f0425}";
pub const SLEEP: &str = "\u{f0904}";
pub const RESTART: &str = "\u{f0709}";
pub const MIC: &str = "\u{f036c}";
pub const MIC_OFF: &str = "\u{f036d}";
pub const AIRPLANE: &str = "\u{f001d}";
pub const DND: &str = "\u{f0377}";
pub const NIGHT: &str = "\u{f0594}";
pub const BRIGHTNESS: &str = "\u{f00df}";
pub const CHEVRON_DOWN: &str = "\u{f0140}";
pub const CHEVRON_RIGHT: &str = "\u{f0142}";
pub const CHEVRON_LEFT: &str = "\u{f0141}";
pub const BACK: &str = "\u{f004d}";
pub const REFRESH: &str = "\u{f0450}";
pub const RADIO_OFF: &str = "\u{f043d}";
pub const RADIO_ON: &str = "\u{f043e}";
pub const HEADPHONES: &str = "\u{f02cb}";
pub const MOUSE: &str = "\u{f037d}";
pub const PHONE: &str = "\u{f011c}";
pub const LAPTOP: &str = "\u{f0322}";
pub const GAMEPAD: &str = "\u{f0296}";
pub const WATCH: &str = "\u{f0589}";
pub const DEVICE: &str = "\u{f0fb0}";
pub const SPEAKER: &str = "\u{f04c3}";
pub const TV: &str = "\u{f0502}";
pub const CLOSE: &str = "\u{f0156}";
pub const LOCK_SMALL: &str = "\u{f033e}";
pub const EYE: &str = "\u{f0208}";
pub const EYE_OFF: &str = "\u{f0209}";
pub const ALERT: &str = "\u{f05d6}";

pub fn wifi(signal: u8) -> &'static str {
    match signal {
        0..=20 => "\u{f092f}",
        21..=40 => "\u{f091f}",
        41..=60 => "\u{f0922}",
        61..=80 => "\u{f0925}",
        _ => "\u{f0928}",
    }
}

pub fn volume(vol: u8, muted: bool) -> &'static str {
    if muted { return "\u{f075f}"; }
    match vol {
        0 => "\u{f0581}",
        1..=33 => "\u{f057f}",
        34..=66 => "\u{f0580}",
        _ => "\u{f057e}",
    }
}

pub fn battery(pct: u8, charging: bool) -> &'static str {
    if charging { return "\u{f0084}"; }
    match pct {
        0..=10 => "\u{f007a}",
        11..=30 => "\u{f007c}",
        31..=50 => "\u{f007e}",
        51..=70 => "\u{f0080}",
        71..=90 => "\u{f0082}",
        _ => "\u{f0079}",
    }
}

pub fn bt_device(icon: &str) -> &'static str {
    match icon {
        "audio-headset" | "audio-headphones" | "audio-card" => HEADPHONES,
        "input-mouse" => MOUSE,
        "input-keyboard" => KEYBOARD,
        "input-gaming" => GAMEPAD,
        "phone" => PHONE,
        "computer" => LAPTOP,
        "multimedia-player" | "audio-speakers" => SPEAKER,
        "video-display" => TV,
        s if s.contains("watch") => WATCH,
        _ => DEVICE,
    }
}

pub fn audio_node(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n.contains("hdmi") || n.contains("displayport") { TV } else if n.contains("headphone") || n.contains("headset") { HEADPHONES } else { SPEAKER }
}

pub const MUSIC: &str = "\u{f075a}";
pub const PLAY: &str = "\u{f040a}";
pub const PAUSE: &str = "\u{f03e4}";
pub const NEXT: &str = "\u{f04ad}";
pub const PREV: &str = "\u{f04ae}";
pub const CLEAR_ALL: &str = "\u{f039f}";
pub const BELL_RING: &str = "\u{f009e}";
pub const MESSAGE: &str = "\u{f0365}";
pub const CAMERA: &str = "\u{f0d5d}";
pub const EYEDROPPER: &str = "\u{f020a}";
pub const COPY: &str = "\u{f018f}";
pub const PENCIL: &str = "\u{f03eb}";
pub const WALL: &str = "\u{f021f}";
pub const CALENDARS: &str = "\u{f0102}";
pub const CALENDAR: &str = "\u{f00ed}";
pub const CLOCK: &str = "\u{f0150}";
pub const PLUS: &str = "\u{f0415}";
pub const FOLDER: &str = "\u{f024b}";
pub const DRAG: &str = "\u{f035c}";
pub const APPS: &str = "\u{f003b}";
pub const WINDOW: &str = "\u{f05af}";
pub const TERMINAL: &str = "\u{f018d}";
pub const SEARCH: &str = "\u{f0349}";
pub const MORE: &str = "\u{f01d9}";
pub const STATUS: &str = "\u{f056e}";
pub const DASHBOARD: &str = "\u{f0a1d}";
pub const VIEW_GRID: &str = "\u{f0570}";
pub const VIEW_LIST: &str = "\u{f0572}";
pub const TRAY: &str = "\u{f1296}";
pub const COG: &str = "\u{f0493}";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub px: f32,
    pub ink: f32,
    pub drawn: f32,
    pub nudge: f32,
}

impl Cell {
    pub fn draw_y(&self, center_y: f32) -> f32 {
        (center_y + self.nudge).round()
    }

    pub fn ink_centre(&self, center_y: f32) -> f32 {
        self.draw_y(center_y) - self.nudge
    }

    pub fn ink_top(&self, center_y: f32) -> f32 {
        self.ink_centre(center_y) - self.drawn / 2.0
    }
}

fn measured(glyph: &str) -> Option<uxivil_core::glyphs::Ink> {
    let ch = glyph.chars().next()?;
    uxivil_core::glyphs::ink(FAMILY, ch).filter(|i| i.ratio > 0.0)
}

fn rendered(glyph: &str, px: f32) -> Option<(f32, f32)> {
    let side = px.ceil() as u32 * 3 + 16;
    let bare = Cell { px, ink: px, drawn: px, nudge: 0.0 };
    let ink = crate::widgets::probe::inked((glyph.to_string(), px.to_bits()), side, side, || crate::widgets::Icon::bare(glyph, bare, iced::Color::WHITE).into())?;
    Some((bare.draw_y(side as f32 / 2.0) - ink.centre, ink.height))
}

pub fn cell(glyph: &str, size: f32) -> Cell {
    cell_capped(glyph, size, None)
}

pub fn cell_bounded(glyph: &str, size: f32, max_px: f32) -> Cell {
    cell_capped(glyph, size, Some(max_px))
}

fn cell_capped(glyph: &str, size: f32, max_px: Option<f32>) -> Cell {
    let ink = (size * INK).round();
    let plain = Cell { px: size * SCALE, ink, drawn: ink, nudge: 0.0 };
    let Some(reference) = measured(glyph) else { return plain };
    let max = max_px.unwrap_or(f32::INFINITY);
    let mut px = (ink / reference.ratio).min(max);
    let Some((mut nudge, mut drawn)) = rendered(glyph, px) else { return plain };
    for _ in 0..REFITS {
        if (drawn - ink).abs() < 0.5 || (px >= max && drawn < ink) {
            break;
        }
        px = (px * ink / drawn).min(max);
        let Some(again) = rendered(glyph, px) else { break };
        (nudge, drawn) = again;
    }
    Cell { px, ink, drawn, nudge }
}

pub const EMOTICON: &str = "\u{f118}";

pub const RAIL_RECENT: &str = "\u{f1da}";
pub const RAIL_SMILEYS: &str = "\u{f118}";
pub const RAIL_PEOPLE: &str = "\u{f0c0}";
pub const RAIL_NATURE: &str = "\u{f1b0}";
pub const RAIL_FOOD: &str = "\u{f0f5}";
pub const RAIL_TRAVEL: &str = "\u{f072}";
pub const RAIL_ACTIVITY: &str = "\u{f1e3}";
pub const RAIL_OBJECTS: &str = "\u{f0eb}";
pub const RAIL_SYMBOLS: &str = "\u{f004}";
pub const RAIL_FLAGS: &str = "\u{f024}";

pub fn rail(label: &str) -> &'static str {
    match label {
        "Smileys & Emotion" => RAIL_SMILEYS,
        "People & Body" => RAIL_PEOPLE,
        "Animals & Nature" => RAIL_NATURE,
        "Food & Drink" => RAIL_FOOD,
        "Travel & Places" => RAIL_TRAVEL,
        "Activities" => RAIL_ACTIVITY,
        "Objects" => RAIL_OBJECTS,
        "Flags" => RAIL_FLAGS,
        _ => RAIL_SYMBOLS,
    }
}

pub const FILE: &str = "\u{f0224}";
pub const FILE_IMAGE: &str = "\u{f021f}";
pub const FILE_VIDEO: &str = "\u{f022b}";
pub const FILE_AUDIO: &str = "\u{f0221}";
pub const FILE_ARCHIVE: &str = "\u{f05c0}";
pub const FILE_TEXT: &str = "\u{f0219}";
pub const FILE_PDF: &str = "\u{f0226}";
pub const HOME: &str = "\u{f02dc}";
pub const DRIVE: &str = "\u{f0538}";
pub const OPEN_IN: &str = "\u{f0770}";

pub fn file_kind(kind: uxivil_core::files::Kind) -> &'static str {
    use uxivil_core::files::Kind;
    match kind {
        Kind::Folder => FOLDER,
        Kind::Home => HOME,
        Kind::Drive => DRIVE,
        Kind::Image => FILE_IMAGE,
        Kind::Video => FILE_VIDEO,
        Kind::Audio => FILE_AUDIO,
        Kind::Archive => FILE_ARCHIVE,
        Kind::Text => FILE_TEXT,
        Kind::Pdf => FILE_PDF,
        Kind::File => FILE,
    }
}

pub const CLOUD: &str = "\u{f015f}";
pub const MAIL: &str = "\u{f01ee}";
pub const APPLE: &str = "\u{f0035}";
pub const GOOGLE: &str = "\u{f02ad}";
pub const SERVER: &str = "\u{f048d}";
pub const LINK: &str = "\u{f0339}";
pub const CHECK: &str = "\u{f012c}";

pub fn provider(p: uxivil_core::caldav::Provider) -> &'static str {
    use uxivil_core::caldav::Provider as P;
    match p {
        P::Nextcloud => CLOUD,
        P::Fastmail => MAIL,
        P::Icloud => APPLE,
        P::Google => GOOGLE,
        P::CalDav => SERVER,
        P::Ics => LINK,
        P::File => FILE,
    }
}

pub const COFFEE: &str = "\u{f0176}";
pub const CLIPBOARD: &str = "\u{f0148}";
pub const HOURGLASS: &str = "\u{f051f}";
pub const GAUGE: &str = "\u{f04c5}";
pub const CHIP: &str = "\u{f061a}";
pub const MEMORY: &str = "\u{f035b}";
pub const HARDDISK: &str = "\u{f02ca}";
pub const THERMOMETER: &str = "\u{f050f}";
pub const RECORD: &str = "\u{f044a}";

#[cfg(test)]
mod tests {
    use super::*;

    fn island_glyphs() -> Vec<&'static str> {
        let mut all = vec![APPS, CALENDARS, CALENDAR, CLOCK, KEYBOARD, MUSIC, BLUETOOTH, BLUETOOTH_OFF, BLUETOOTH_CONNECTED, ETHERNET, WIFI_OFF, VPN, BELL, BELL_OFF, BELL_RING, MORE, STATUS, DASHBOARD, TRAY];
        all.extend([0u8, 1, 33, 34, 66, 67, 100].map(|v| volume(v, false)));
        all.push(volume(50, true));
        all.extend([0u8, 20, 21, 40, 41, 60, 61, 80, 81, 100].map(wifi));
        all.extend([0u8, 10, 11, 30, 31, 50, 51, 70, 71, 90, 91, 100].map(|p| battery(p, false)));
        all.push(battery(50, true));
        all
    }

    #[test]
    fn every_quick_action_glyph_is_drawn_by_the_nerd_font() {
        for (name, glyph) in [("coffee", COFFEE), ("clipboard", CLIPBOARD), ("hourglass", HOURGLASS), ("gauge", GAUGE), ("play", PLAY), ("pause", PAUSE), ("close", CLOSE), ("clear all", CLEAR_ALL), ("window", WINDOW), ("view grid", VIEW_GRID), ("view list", VIEW_LIST)] {
            let ch = glyph.chars().next().expect("one glyph");
            match uxivil_core::glyphs::ink(FAMILY, ch) {
                Some(i) => assert!(i.ratio > 0.1 && i.ratio < 2.0, "{name} inks {}", i.ratio),
                None => assert!(uxivil_core::glyphs::ink(FAMILY, 'A').is_none(), "{name} is missing from an installed {FAMILY}"),
            }
        }
    }

    #[test]
    fn every_provider_card_has_its_own_glyph_and_the_font_draws_it() {
        let all: Vec<&str> = uxivil_core::caldav::ALL.into_iter().map(provider).collect();
        for (i, g) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(g), "two providers share one glyph");
            let ch = g.chars().next().expect("one glyph");
            match uxivil_core::glyphs::ink(FAMILY, ch) {
                Some(ink) => assert!(ink.ratio > 0.1 && ink.ratio < 2.0, "{:x} inks {}", ch as u32, ink.ratio),
                None => assert!(uxivil_core::glyphs::ink(FAMILY, 'A').is_none(), "{:x} is missing from an installed {FAMILY}", ch as u32),
            }
        }
        assert!(uxivil_core::glyphs::ink(FAMILY, CHECK.chars().next().expect("one glyph")).is_some() || uxivil_core::glyphs::ink(FAMILY, 'A').is_none());
    }

    #[test]
    fn every_island_glyph_inks_one_cell_height_centred_on_any_row() {
        for size in [crate::layout::STATUS_ICON, crate::layout::BELL_ICON, crate::layout::BADGE_ICON, crate::layout::ICON] {
            let first = cell(BELL, size);
            for glyph in island_glyphs() {
                let c = cell(glyph, size);
                let name = format!("{:x}", glyph.chars().next().unwrap() as u32);
                assert_eq!(c.ink, first.ink, "{name} at {size} is asked for a different ink height");
                assert!((c.drawn - c.ink).abs() <= 1.0, "{name} at {size} inks {} rows where the cell asks for {}", c.drawn, c.ink);
                for center_y in [12.0, 12.5, 31.25, 40.7] {
                    assert_eq!(c.draw_y(center_y), c.draw_y(center_y).round(), "{name} is drawn from a whole pixel, the way the rasteriser will snap it anyway");
                    assert!((c.ink_centre(center_y) - center_y).abs() <= 0.5, "{name} at {size} centres its ink {:+.2}px off row {center_y}", c.ink_centre(center_y) - center_y);
                }
            }
        }
    }

    #[test]
    fn a_cell_scales_each_glyph_by_its_own_em_so_every_glyph_inks_one_height() {
        let Some(_) = measured(BELL) else { return };
        let ems: Vec<f32> = island_glyphs().iter().map(|g| cell(g, crate::layout::STATUS_ICON).px).collect();
        let widest = ems.iter().cloned().fold(f32::MIN, f32::max);
        let narrowest = ems.iter().cloned().fold(f32::MAX, f32::min);
        assert!(widest - narrowest > 2.0, "the ink scale really does hand the glyphs em boxes of different sizes: {narrowest} to {widest}");
        let muted = cell(volume(50, true), crate::layout::STATUS_ICON);
        let loud = cell(volume(100, false), crate::layout::STATUS_ICON);
        assert!((muted.px - loud.px).abs() > 1.0, "muted and loud are drawn at different em sizes");
        assert_eq!(muted.ink, loud.ink, "yet both ink one cell height");
        assert!((muted.drawn - loud.drawn).abs() <= 1.0, "and land within a row of each other: {} against {}", muted.drawn, loud.drawn);
    }

    #[test]
    fn an_unmeasured_glyph_keeps_the_plain_scale_and_is_never_nudged() {
        let c = cell("\u{10fffd}", 10.0);
        assert_eq!(c.px, 10.0 * SCALE);
        assert_eq!(c.nudge, 0.0);
        assert_eq!(c.drawn, c.ink);
        assert_eq!(c.ink, (10.0 * INK).round());
        assert_eq!(cell("", 10.0), c);
    }

    #[test]
    fn cell_bounded_keeps_clear_all_inside_the_same_square_as_bell_while_cell_stays_uncapped() {
        let Some(_) = measured(BELL) else { return };
        let size = crate::layout::ICON;
        let ceiling = size * SCALE;
        let bell = cell_bounded(BELL, size, ceiling);
        let clear_all = cell_bounded(CLEAR_ALL, size, ceiling);
        assert!(bell.px <= ceiling, "BELL already fits the {ceiling} square an icon button is bound by, at {}", bell.px);
        assert!(clear_all.px <= ceiling, "CLEAR_ALL must fit the same {ceiling} square BELL does inside an icon button, not the wider em its low ink ratio would otherwise demand, at {}", clear_all.px);
        assert!(cell(CLEAR_ALL, size).px > ceiling, "the plain cell(), used outside icon buttons, must stay uncapped so glyphs like the island's KEYBOARD keep their landed pixels");
    }

    #[test]
    fn a_row_lead_glyph_is_never_a_flat_bar_that_the_ink_scale_would_blow_up() {
        for (name, glyph) in [("window", WINDOW), ("folder", FOLDER), ("terminal", TERMINAL), ("apps", APPS), ("file", FILE)] {
            let Some(ink) = uxivil_core::glyphs::ink(FAMILY, glyph.chars().next().expect("one glyph")) else { continue };
            let ratio = ink.ratio;
            assert!(ratio > 0.4, "{name} inks {ratio} of its em, so scaling it to a constant ink height would spill it across the row");
        }
    }
}
