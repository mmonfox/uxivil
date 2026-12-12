use std::cell::Cell;

use iced::Color;
use uxivil_core::color::{ACCENT_DARK, ACCENT_LIGHT};
use uxivil_model::model::{Model, ThemeKey};

use crate::widgets::kit::mix;

fn hex(v: u32, a: f32) -> Color {
    Color::from_rgba8(((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8, a.clamp(0.0, 1.0))
}

thread_local! {
    static CURRENT: Cell<(ThemeKey, Option<ThemeKey>, f32)> = Cell::new((ThemeKey { light: false, accent: 0 }, None, 1.0));
}

pub fn sync(m: &Model) {
    CURRENT.with(|c| c.set(m.settings.theme_blend()));
}

#[derive(Clone, Copy)]
enum Role {
    Surface,
    SurfaceHigh,
    SurfaceHighest,
    OnSurface,
    OnSurfaceVariant,
    Error,
    OnError,
    Wash,
    Primary,
    OnPrimary,
    PrimaryContainer,
    OnPrimaryContainer,
    SecondaryContainer,
    Cal(usize),
}

fn accent_hex(key: ThemeKey, slot: usize) -> u32 {
    let table = if key.light { &ACCENT_LIGHT } else { &ACCENT_DARK };
    table[key.accent as usize % table.len()][slot]
}

fn base_hex(key: ThemeKey, role: Role) -> u32 {
    match role {
        Role::Surface => if key.light { 0xFFFBFE } else { 0x141218 },
        Role::SurfaceHigh => if key.light { 0xECE6F0 } else { 0x2B2930 },
        Role::SurfaceHighest => if key.light { 0xE6E0E9 } else { 0x36343B },
        Role::OnSurface => if key.light { 0x1D1B20 } else { 0xE6E0E9 },
        Role::OnSurfaceVariant => if key.light { 0x49454F } else { 0xCAC4D0 },
        Role::Error => if key.light { 0xB3261E } else { 0xF2B8B5 },
        Role::OnError => if key.light { 0xFFFFFF } else { 0x601410 },
        Role::Wash => if key.light { 0x000000 } else { 0xFFFFFF },
        Role::Primary => accent_hex(key, 0),
        Role::OnPrimary => accent_hex(key, 1),
        Role::PrimaryContainer => accent_hex(key, 2),
        Role::OnPrimaryContainer => accent_hex(key, 3),
        Role::SecondaryContainer => accent_hex(key, 4),
        Role::Cal(i) => accent_hex(ThemeKey { accent: i as u8, ..key }, 0),
    }
}

fn is_ink(role: Role) -> bool {
    matches!(role, Role::OnSurface | Role::OnSurfaceVariant | Role::OnPrimary | Role::OnPrimaryContainer | Role::OnError)
}

fn themed(a: f32, role: Role) -> Color {
    let (cur, prev, k) = CURRENT.with(|c| c.get());
    let k = if is_ink(role) { uxivil_model::motion::ramp(k, 0.0, 0.5) } else { k };
    let at = |key: ThemeKey| hex(base_hex(key, role), a);
    match prev {
        Some(p) => mix(at(p), at(cur), k),
        None => at(cur),
    }
}

pub fn surface(a: f32) -> Color { themed(a, Role::Surface) }
pub fn surface_container_high(a: f32) -> Color { themed(a, Role::SurfaceHigh) }
pub fn surface_container_highest(a: f32) -> Color { themed(a, Role::SurfaceHighest) }
pub fn on_surface(a: f32) -> Color { themed(a, Role::OnSurface) }
pub fn on_surface_variant(a: f32) -> Color { themed(a, Role::OnSurfaceVariant) }
pub fn outline(a: f32) -> Color { on_surface_variant(a * 0.14) }
pub fn primary(a: f32) -> Color { themed(a, Role::Primary) }
pub fn on_primary(a: f32) -> Color { themed(a, Role::OnPrimary) }
pub fn primary_container(a: f32) -> Color { themed(a, Role::PrimaryContainer) }
pub fn on_primary_container(a: f32) -> Color { themed(a, Role::OnPrimaryContainer) }
pub fn secondary_container(a: f32) -> Color { themed(a, Role::SecondaryContainer) }
pub fn error(a: f32) -> Color { themed(a, Role::Error) }
pub fn on_error(a: f32) -> Color { themed(a, Role::OnError) }
pub fn faint(a: f32) -> Color { on_surface_variant(a * 0.28) }
pub fn dim(a: f32) -> Color { on_surface_variant(a * 0.8) }
pub fn wash(a: f32) -> Color { themed(a, Role::Wash) }

pub fn accent_swatch(accent: u8, light: bool, a: f32) -> Color {
    hex(accent_hex(ThemeKey { light, accent }, 0), a)
}

pub fn calendar(name: &str, a: f32) -> Color {
    themed(a, Role::Cal((uxivil_core::config::fingerprint(name) % ACCENT_DARK.len() as u64) as usize))
}
