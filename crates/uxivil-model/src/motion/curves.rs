
pub fn out_quart(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(4)
}

pub fn in_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
}

pub(super) const EPS: f32 = 1e-5;
pub const HANDOVER: f32 = 0.25;
pub const SIZE_START: f32 = 0.35;
pub const SIZE_END: f32 = 0.65;

pub fn dur(scale: f32, base: u64) -> u64 {
    if scale <= 0.0 {
        return 1;
    }
    ((base as f32 * scale).round() as u64).max(1)
}

pub fn tau(scale: f32, base: f32) -> f32 {
    if scale <= 0.0 {
        return f32::EPSILON;
    }
    base * scale
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

pub fn fade_in(p: f32) -> f32 {
    in_out(p)
}

pub fn fade_out(p: f32) -> f32 {
    1.0 - fade_in(p)
}

pub fn ramp(x: f32, from: f32, to: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

