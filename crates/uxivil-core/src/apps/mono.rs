use super::Icon;

pub const SPREAD: f32 = 4.0;
pub const STRONG: f32 = 0.5;
pub const KEYED_MIN: f32 = 0.01;
pub const KEYED_MAX: f32 = 0.9;
pub const OPAQUE: u8 = 40;

fn bucket(p: &[u8]) -> usize {
    let q = |v: u8| (v as usize) >> 5;
    (q(p[0]) << 6) | (q(p[1]) << 3) | q(p[2])
}

fn ground(rgba: &[u8]) -> Option<[f32; 3]> {
    let mut bins = [0u32; 512];
    let mut sums = [[0u32; 3]; 512];
    for p in rgba.chunks(4).filter(|p| p[3] > OPAQUE) {
        let b = bucket(p);
        bins[b] += 1;
        for c in 0..3 {
            sums[b][c] += p[c] as u32;
        }
    }
    let (top, count) = bins.iter().enumerate().max_by_key(|(_, n)| **n).map(|(i, n)| (i, *n))?;
    if count == 0 {
        return None;
    }
    Some([0, 1, 2].map(|c| sums[top][c] as f32 / count as f32))
}

fn distance(p: &[u8], from: [f32; 3]) -> f32 {
    let d = (0..3).map(|c| (p[c] as f32 - from[c]).abs()).fold(0.0, f32::max);
    (d / 255.0 * SPREAD).min(1.0)
}

pub fn mask(icon: &Icon) -> Vec<u8> {
    let pixels = (icon.w * icon.h) as usize;
    if icon.rgba.len() < pixels * 4 || pixels == 0 {
        return Vec::new();
    }
    let silhouette: Vec<u8> = icon.rgba.chunks(4).map(|p| p[3]).collect();
    let Some(ground) = ground(&icon.rgba) else { return silhouette };
    let opaque = icon.rgba.chunks(4).filter(|p| p[3] > OPAQUE).count();
    let strong = icon.rgba.chunks(4).filter(|p| p[3] > OPAQUE && distance(p, ground) > STRONG).count();
    if opaque == 0 {
        return silhouette;
    }
    let share = strong as f32 / opaque as f32;
    if !(KEYED_MIN..=KEYED_MAX).contains(&share) {
        return silhouette;
    }
    icon.rgba.chunks(4).map(|p| (distance(p, ground) * p[3] as f32).round().clamp(0.0, 255.0) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(w: u32, h: u32, px: &[[u8; 4]]) -> Icon {
        Icon { w, h, rgba: px.iter().flatten().copied().collect() }
    }

    #[test]
    fn a_glyph_on_a_flat_background_keys_out_the_background() {
        let bg = [40, 60, 200, 255];
        let fg = [255, 255, 255, 255];
        let art = icon(2, 2, &[bg, fg, bg, bg]);
        let m = mask(&art);
        assert_eq!(m.len(), 4);
        assert_eq!(m[0], 0, "the background is not ink");
        assert_eq!(m[1], 255, "the glyph is ink");
        assert_eq!(m[2], 0);
    }

    #[test]
    fn a_shape_on_transparency_keeps_its_silhouette() {
        let clear = [0, 0, 0, 0];
        let solid = [200, 40, 40, 255];
        let art = icon(2, 2, &[clear, solid, solid, clear]);
        let m = mask(&art);
        assert_eq!(m, vec![0, 255, 255, 0], "a single-colour shape survives as its own alpha");
    }

    #[test]
    fn a_soft_gradient_of_one_hue_stays_a_silhouette_instead_of_vanishing() {
        let px: Vec<[u8; 4]> = (0..16).map(|i| [30 + i, 40 + i, 50 + i, 255]).collect();
        let m = mask(&icon(4, 4, &px));
        assert!(m.iter().all(|a| *a == 255), "{m:?}");
    }

    #[test]
    fn an_empty_or_short_buffer_is_refused() {
        assert!(mask(&Icon { w: 0, h: 0, rgba: Vec::new() }).is_empty());
        assert!(mask(&Icon { w: 4, h: 4, rgba: vec![0; 8] }).is_empty());
    }

    #[test]
    fn a_translucent_glyph_keeps_its_softness() {
        let bg = [10, 10, 10, 255];
        let soft = [250, 250, 250, 128];
        let m = mask(&icon(4, 1, &[bg, bg, bg, soft]));
        assert_eq!(&m[0..3], &[0, 0, 0]);
        assert!((100..=128).contains(&m[3]), "{}", m[3]);
    }
}
