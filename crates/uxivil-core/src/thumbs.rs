use std::path::{Path, PathBuf};

use crate::apps::Icon;

const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "bmp"];

pub fn is_image(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

fn cache_dir() -> PathBuf {
    crate::config::cache_home().join("uxivil").join("thumbs")
}

pub const BUDGET: u64 = 48 << 20;

fn cache_key(path: &Path, w: u32, h: u32, r: f32) -> Option<PathBuf> {
    if path.starts_with(std::env::temp_dir()) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let name = path.file_name()?.to_str()?;
    let whole = crate::config::fingerprint(path.to_string_lossy().as_bytes());
    Some(cache_dir().join(format!("{name}-{whole:x}-{modified}-{w}x{h}r{}.rgba", r as u32)))
}

const SWEEP_EVERY: usize = 500;
static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn tidy(budget: u64) -> usize {
    MADE.store(0, std::sync::atomic::Ordering::Relaxed);
    tidy_in(&cache_dir(), budget)
}

fn made_one() -> bool {
    MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 >= SWEEP_EVERY
}

fn tidy_in(dir: &Path, budget: u64) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut made: Vec<(u64, u64, PathBuf)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "rgba"))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let at = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some((at, meta.len(), e.path()))
        })
        .collect();
    made.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    let mut spoken = 0u64;
    let mut gone = 0;
    for (_, len, path) in made {
        spoken = spoken.saturating_add(len);
        if spoken > budget && std::fs::remove_file(&path).is_ok() {
            gone += 1;
        }
    }
    gone
}

fn read_cached(key: &Path, w: u32, h: u32) -> Option<Icon> {
    let bytes = std::fs::read(key).ok()?;
    (bytes.len() == (w * h * 4) as usize).then_some(Icon { w, h, rgba: bytes })
}

pub fn corner_alpha(x: u32, y: u32, w: u32, h: u32, r: f32) -> f32 {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let cx = px.clamp(r, w as f32 - r);
    let cy = py.clamp(r, h as f32 - r);
    let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
    (r + 0.5 - d).clamp(0.0, 1.0)
}

pub fn round_corners(rgba: &mut [u8], w: u32, h: u32, r: f32) {
    for y in 0..h {
        for x in 0..w {
            let a = corner_alpha(x, y, w, h, r);
            if a < 1.0 {
                let i = ((y * w + x) * 4 + 3) as usize;
                rgba[i] = (rgba[i] as f32 * a).round() as u8;
            }
        }
    }
}

pub fn of(path: &Path, w: u32, h: u32, r: f32) -> Option<Icon> {
    let key = cache_key(path, w, h, r);
    if let Some(hit) = key.as_deref().and_then(|k| read_cached(k, w, h)) {
        return Some(hit);
    }
    let img = image::open(path).ok()?;
    let mut rgba = img.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8().into_raw();
    round_corners(&mut rgba, w, h, r);
    let icon = Icon { w, h, rgba };
    if let Some(key) = key {
        if let Some(parent) = key.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(key, &icon.rgba);
        if made_one() {
            tidy(BUDGET);
        }
    }
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_fade_out_and_the_middle_stays_opaque() {
        assert_eq!(corner_alpha(0, 0, 126, 71, 6.0), 0.0);
        assert_eq!(corner_alpha(60, 35, 126, 71, 6.0), 1.0);
        assert_eq!(corner_alpha(0, 35, 126, 71, 6.0), 1.0);
        assert!(corner_alpha(1, 1, 126, 71, 6.0) < 1.0);
    }

    #[test]
    fn only_pictures_are_worth_a_thumbnail() {
        assert!(is_image(Path::new("a.JPG")));
        assert!(is_image(Path::new("/x/y/photo.webp")));
        assert!(!is_image(Path::new("SOURCES.txt")));
        assert!(!is_image(Path::new("no-extension")));
    }

    fn wrote(dir: &Path, name: &str, bytes: usize, at: std::time::SystemTime) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, vec![0u8; bytes]).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(at).unwrap();
        path
    }

    #[test]
    fn two_pictures_sharing_a_name_and_a_moment_are_cached_apart() {
        let a = cache_key(Path::new("/etc/hostname"), 60, 60, 8.0).unwrap();
        let b = cache_key(Path::new("/etc/../etc/hostname"), 60, 60, 8.0).unwrap();
        assert_ne!(a, b, "the same basename in two places is two thumbnails, not one");
        assert!(a.to_string_lossy().contains("hostname-"), "the name stays readable: {a:?}");
    }

    #[test]
    fn a_picture_that_is_passing_through_the_temp_directory_is_not_filed_away() {
        let passing = std::env::temp_dir().join("uxivil-thumbs-test-picture.png");
        assert_eq!(cache_key(&passing, 60, 60, 8.0), None, "nothing under /tmp earns a cache file");
        assert!(cache_key(Path::new("/etc/hostname"), 60, 60, 8.0).is_some(), "and everything else still does");
    }

    #[test]
    fn the_oldest_thumbnails_go_when_the_cache_outgrows_its_budget() {
        let dir = std::env::temp_dir().join(format!("uxivil-thumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let epoch = std::time::UNIX_EPOCH;
        let old = wrote(&dir, "old.rgba", 400, epoch + std::time::Duration::from_secs(1000));
        let new = wrote(&dir, "new.rgba", 400, epoch + std::time::Duration::from_secs(2000));
        let spared = wrote(&dir, "notes.txt", 400, epoch + std::time::Duration::from_secs(10));
        assert_eq!(tidy_in(&dir, 4096), 0, "a cache inside its budget is left alone");
        assert_eq!(tidy_in(&dir, 500), 1);
        assert!(!old.exists(), "the oldest thumbnail is the one that goes");
        assert!(new.exists(), "the newest is kept even when it alone fills the budget");
        assert!(spared.exists(), "only thumbnails are swept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_picture_at_two_sizes_is_cached_under_two_names() {
        let a = cache_key(Path::new("/etc/hostname"), 60, 60, 8.0);
        let b = cache_key(Path::new("/etc/hostname"), 126, 71, 6.0);
        if let (Some(a), Some(b)) = (a, b) {
            assert_ne!(a, b, "a thumbnail cached at one size is never read back at another");
            assert!(a.to_string_lossy().ends_with("60x60r8.rgba"), "{a:?}");
        }
    }
}
