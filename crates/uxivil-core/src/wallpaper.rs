use std::path::{Path, PathBuf};
use std::time::SystemTime;

use zbus::export::futures_util::StreamExt;

use crate::apps::Icon;
use crate::thumbs::is_image;

pub const THUMB_W: u32 = 126;
pub const THUMB_H: u32 = 71;
pub const THUMB_RADIUS: f32 = 6.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wall {
    pub path: PathBuf,
    pub name: String,
    pub thumb: Option<Icon>,
}

pub fn default_dir() -> PathBuf {
    crate::config::home().join("Pictures").join("Wallpapers")
}

pub fn dir(configured: &str) -> PathBuf {
    if configured.is_empty() {
        return default_dir();
    }
    match configured.strip_prefix("~/") {
        Some(rest) => crate::config::home().join(rest),
        None => PathBuf::from(configured),
    }
}

pub fn name_of(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    stem.replace(['_', '-'], " ")
}

fn thumbnail(path: &Path) -> Option<Icon> {
    crate::thumbs::of(path, THUMB_W, THUMB_H, THUMB_RADIUS)
}

pub fn scan(dir: &Path) -> Vec<Wall> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<(Option<SystemTime>, PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_image(p))
        .map(|p| (p.metadata().and_then(|m| m.modified()).ok(), p))
        .collect();
    paths.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| x.cmp(y)));
    paths.into_iter().map(|(_, path)| Wall { name: name_of(&path), thumb: thumbnail(&path), path }).collect()
}

pub fn black() -> Option<Wall> {
    black_at(crate::config::state_path("black.png"))
}

pub fn black_at(path: PathBuf) -> Option<Wall> {
    if !path.is_file() {
        std::fs::create_dir_all(path.parent()?).ok()?;
        image::RgbImage::new(1, 1).save(&path).ok()?;
    }
    Some(Wall { name: "Black".into(), thumb: thumbnail(&path), path })
}

const GREY_SATURATION: f32 = 0.12;
const BLACK_LIGHTNESS: f32 = 0.08;
const WHITE_LIGHTNESS: f32 = 0.95;
const COLOURFUL_SHARE: f32 = 0.04;
const SAMPLE: u32 = 48;

fn vote(hues: &[f32], r: u8, g: u8, b: u8) -> Option<(usize, f32)> {
    let (h, s, l) = crate::color::hsl_of_rgb(r, g, b);
    (s >= GREY_SATURATION && (BLACK_LIGHTNESS..=WHITE_LIGHTNESS).contains(&l)).then(|| (crate::color::nearest_hue(h, hues), s))
}

pub fn accent_of(pixels: impl IntoIterator<Item = (u8, u8, u8)>) -> u8 {
    let hues = crate::color::accent_hues();
    let mut weight = [0.0f32; crate::color::ACCENT_DARK.len()];
    let mut seen = 0usize;
    for (r, g, b) in pixels {
        seen += 1;
        if let Some((i, s)) = vote(&hues, r, g, b) {
            weight[i] += s;
        }
    }
    let (best, most) = weight.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
    if most <= COLOURFUL_SHARE * seen as f32 {
        return 0;
    }
    best as u8
}

pub fn accent_for(path: &Path) -> Option<u8> {
    let img = image::open(path).ok()?.resize_exact(SAMPLE, SAMPLE, image::imageops::FilterType::Triangle).to_rgb8();
    Some(accent_of(img.pixels().map(|p| (p[0], p[1], p[2]))))
}

fn hyprpaper(args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("hyprctl").arg("hyprpaper").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn swww(args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("swww").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Hyprpaper,
    Swww,
    Swaybg,
}

fn choose_backend(hyprpaper_running: bool, swww_running: bool, has_swaybg: bool) -> Option<Backend> {
    if hyprpaper_running {
        Some(Backend::Hyprpaper)
    } else if swww_running {
        Some(Backend::Swww)
    } else if has_swaybg {
        Some(Backend::Swaybg)
    } else {
        None
    }
}

fn backend() -> Option<Backend> {
    let hyprpaper_running = crate::poll::has_bin("hyprctl") && hyprpaper(&["listactive"]).is_some();
    let swww_running = crate::poll::has_bin("swww") && swww(&["query"]).is_some();
    choose_backend(hyprpaper_running, swww_running, crate::poll::has_bin("swaybg"))
}

pub fn available() -> bool {
    backend().is_some()
}

fn monitors() -> Vec<String> {
    let Ok(out) = std::process::Command::new("hyprctl").args(["monitors", "-j"]).output() else { return Vec::new() };
    let Ok(list) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) else { return Vec::new() };
    list.iter().filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(str::to_string)).filter(|n| !n.is_empty()).collect()
}

pub fn current() -> Option<PathBuf> {
    match backend()? {
        Backend::Hyprpaper => active_in(&hyprpaper(&["listactive"])?),
        Backend::Swww => swww_active_in(&swww(&["query"])?),
        Backend::Swaybg => None,
    }
}

fn active_in(listed: &str) -> Option<PathBuf> {
    listed.lines().find_map(|l| l.split_once([':', '=']).map(|(_, p)| PathBuf::from(p.trim())).filter(|p| p.is_absolute()))
}

fn swww_active_in(listed: &str) -> Option<PathBuf> {
    listed.lines().find_map(|l| l.split_once("image: ").map(|(_, p)| PathBuf::from(p.trim())).filter(|p| p.is_absolute()))
}

fn remember(path: &Path) {
    let conf = crate::config::config_home().join("hypr").join("hyprpaper.conf");
    let Ok(text) = std::fs::read_to_string(&conf) else { return };
    let mut out = String::new();
    let mut replaced = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("path") && trimmed[4..].trim_start().starts_with('=') && !replaced {
            let indent = &line[..line.len() - trimmed.len()];
            out.push_str(&format!("{indent}path = {}\n", path.display()));
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if replaced {
        crate::store::write_soon(conf, out);
    }
}

pub async fn apply(path: PathBuf) -> Result<(), String> {
    match backend() {
        Some(Backend::Hyprpaper) => apply_hyprpaper(path).await,
        Some(Backend::Swww) => apply_swww(path).await,
        Some(Backend::Swaybg) => apply_swaybg(path).await,
        None => Err("no wallpaper daemon is running (hyprpaper, swww or swaybg)".into()),
    }
}

async fn apply_hyprpaper(path: PathBuf) -> Result<(), String> {
    let target = path.to_string_lossy().to_string();
    let shown = target.clone();
    let result = tokio::task::spawn_blocking(move || {
        hyprpaper(&["listactive"]).ok_or("hyprpaper is not running")?;
        let _ = hyprpaper(&["preload", &target]);
        let mons = monitors();
        if mons.is_empty() {
            return Err("no monitors reported by the compositor");
        }
        for mon in &mons {
            hyprpaper(&["wallpaper", &format!("{mon},{target},cover")]).ok_or("hyprpaper refused the wallpaper")?;
        }
        let active = hyprpaper(&["listactive"]).unwrap_or_default();
        if !active.contains(&target) {
            return Err("hyprpaper did not switch the wallpaper");
        }
        remember(Path::new(&target));
        Ok::<(), &str>(())
    })
    .await
    .map_err(|e| e.to_string())?;
    result.map_err(str::to_string)?;
    tracing::info!(wallpaper = %shown, "applied via hyprpaper");
    Ok(())
}

async fn apply_swww(path: PathBuf) -> Result<(), String> {
    let target = path.to_string_lossy().to_string();
    let shown = target.clone();
    let result = tokio::task::spawn_blocking(move || {
        swww(&["query"]).ok_or("swww-daemon is not running")?;
        let out = std::process::Command::new("swww").args(["img", &target]).output().map_err(|_| "swww did not run")?;
        if !out.status.success() {
            return Err("swww refused the wallpaper");
        }
        Ok::<(), &str>(())
    })
    .await
    .map_err(|e| e.to_string())?;
    result.map_err(str::to_string)?;
    tracing::info!(wallpaper = %shown, "applied via swww");
    Ok(())
}

async fn apply_swaybg(path: PathBuf) -> Result<(), String> {
    let target = path.to_string_lossy().to_string();
    let _ = tokio::process::Command::new("pkill").args(["-x", "swaybg"]).output().await;
    tokio::process::Command::new("swaybg")
        .args(["-i", &target, "-m", "fill"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("swaybg: {e}"))?;
    tracing::info!(wallpaper = %target, "applied via swaybg");
    Ok(())
}

pub async fn pick_dir(start: PathBuf) -> Option<PathBuf> {
    if let Some(p) = portal_dir(&start).await {
        return Some(p);
    }
    tokio::task::spawn_blocking(move || {
        let start = start.to_string_lossy().to_string();
        let attempts: [(&str, Vec<String>); 3] = [
            ("kdialog", vec!["--getexistingdirectory".into(), start.clone(), "--title".into(), "Wallpaper folder".into()]),
            ("zenity", vec!["--file-selection".into(), "--directory".into(), format!("--filename={start}/"), "--title=Wallpaper folder".into()]),
            ("yad", vec!["--file".into(), "--directory".into(), format!("--filename={start}/"), "--title=Wallpaper folder".into()]),
        ];
        for (bin, args) in attempts {
            if !crate::poll::has_bin(bin) {
                continue;
            }
            let out = std::process::Command::new(bin).args(&args).output().ok()?;
            if !out.status.success() {
                return None;
            }
            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return (!chosen.is_empty()).then(|| PathBuf::from(chosen));
        }
        None
    })
    .await
    .ok()
    .flatten()
}

async fn portal_dir(start: &Path) -> Option<PathBuf> {
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedObjectPath, Value};
    let conn = zbus::Connection::session().await.ok()?;
    let token = format!("uxivil{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos());
    let sender = conn.unique_name()?.trim_start_matches(':').replace('.', "_");
    let request = OwnedObjectPath::try_from(format!("/org/freedesktop/portal/desktop/request/{sender}/{token}")).ok()?;
    let listener = zbus::Proxy::new(&conn, "org.freedesktop.portal.Desktop", request, "org.freedesktop.portal.Request").await.ok()?;
    let mut responses = listener.receive_signal("Response").await.ok()?;
    let chooser = zbus::Proxy::new(&conn, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser").await.ok()?;
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("directory", Value::from(true));
    options.insert("accept_label", Value::from("Use this folder"));
    let mut folder = start.to_string_lossy().to_string().into_bytes();
    folder.push(0);
    options.insert("current_folder", Value::from(folder));
    chooser.call_method("OpenFile", &("", "Wallpaper folder", options)).await.ok()?;
    let signal = tokio::time::timeout(std::time::Duration::from_secs(600), responses.next()).await.ok()??;
    let (code, results): (u32, HashMap<String, zbus::zvariant::OwnedValue>) = signal.body().deserialize().ok()?;
    if code != 0 {
        return None;
    }
    let Value::Array(arr) = &**results.get("uris")? else { return None };
    let first = arr.iter().find_map(|x| match x {
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    })?;
    let first = &first;
    let path = first.strip_prefix("file://").unwrap_or(first);
    Some(PathBuf::from(crate::url::unpercent(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanning_lists_the_newest_image_first() {
        let dir = std::env::temp_dir().join(format!("uxivil-walls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let base = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        for (name, age) in [("old.png", 0), ("new.png", 500), ("mid.png", 100)] {
            let path = dir.join(name);
            std::fs::write(&path, []).unwrap();
            let f = std::fs::File::options().write(true).open(&path).unwrap();
            f.set_times(std::fs::FileTimes::new().set_modified(base + std::time::Duration::from_secs(age))).unwrap();
        }
        let names: Vec<String> = scan(&dir).into_iter().map(|w| w.name).collect();
        assert_eq!(names, vec!["new".to_string(), "mid".to_string(), "old".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn black_is_an_image_written_once_that_shows_as_black() {
        let dir = std::env::temp_dir().join(format!("uxivil-black-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("state").join("black.png");
        let wall = black_at(path.clone()).expect("a black wallpaper");
        assert_eq!((wall.name.as_str(), wall.path.as_path()), ("Black", path.as_path()));
        let img = image::open(&path).expect("hyprpaper can read it").to_rgba8();
        assert!(img.pixels().all(|p| p.0 == [0, 0, 0, 255]), "every pixel is opaque black");
        let thumb = wall.thumb.expect("a thumbnail like any other wallpaper");
        assert!(thumb.rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]), "the thumbnail is black too");
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        black_at(path.clone()).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), written, "an existing file is used as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_active_wallpaper_is_read_from_either_way_hyprpaper_lists_it() {
        assert_eq!(active_in("FALLBACK: /w/a b=c:d.jpg"), Some(PathBuf::from("/w/a b=c:d.jpg")), "0.8 lists monitor: path");
        assert_eq!(active_in("DP-1 = /w/a.png\nHDMI-A-1 = /w/b.png"), Some(PathBuf::from("/w/a.png")), "before 0.8 it was monitor = path");
        assert_eq!(active_in("no wallpapers active"), None);
        assert_eq!(active_in(""), None);
    }

    #[test]
    fn swww_s_active_wallpaper_is_read_from_its_query_line() {
        assert_eq!(swww_active_in("eDP-1: 1920x1080, scale: 1, currently displaying: image: /w/a.png"), Some(PathBuf::from("/w/a.png")));
        assert_eq!(swww_active_in("eDP-1: 1920x1080, scale: 1, currently displaying: color: 282a36"), None, "a flat colour is not a file the picker can ring");
        assert_eq!(swww_active_in(""), None);
    }

    #[test]
    fn the_backend_prefers_hyprpaper_then_swww_then_swaybg() {
        assert_eq!(choose_backend(true, true, true), Some(Backend::Hyprpaper));
        assert_eq!(choose_backend(false, true, true), Some(Backend::Swww));
        assert_eq!(choose_backend(false, false, true), Some(Backend::Swaybg));
        assert_eq!(choose_backend(false, false, false), None, "no wallpaper daemon on this machine");
    }

    #[test]
    fn names_come_from_the_stem_with_separators_as_spaces() {
        assert_eq!(name_of(Path::new("/x/th_carnival-night.png")), "th carnival night");
        assert!(is_image(Path::new("a.JPG")));
        assert!(!is_image(Path::new("SOURCES.txt")));
    }

    fn solid(dir: &Path, name: &str, rgb: [u8; 3]) -> PathBuf {
        let path = dir.join(name);
        image::RgbImage::from_pixel(4, 4, image::Rgb(rgb)).save(&path).unwrap();
        path
    }

    #[test]
    fn the_pure_accent_pick_is_the_nearest_of_six_by_hue_with_a_grey_or_near_black_fallback_to_violet() {
        assert_eq!(accent_of([(200, 40, 40)]), 4, "red reads closest to the pink hue, the nearest of the six");
        assert_eq!(accent_of([(60, 140, 220)]), 1, "blue reads closest to the blue hue");
        assert_eq!(accent_of([(60, 190, 130)]), 2, "green reads closest to the green hue");
        assert_eq!(accent_of([(128, 128, 128)]), 0, "a grey has no hue to follow, so it keeps violet");
        assert_eq!(accent_of([(0, 0, 0)]), 0, "black has no hue either");
    }

    #[test]
    fn a_wallpaper_whose_colours_average_to_grey_still_follows_the_colour_it_has_most_of() {
        let red = std::iter::repeat((200, 40, 40)).take(60);
        let cyan = std::iter::repeat((40, 200, 200)).take(40);
        assert_eq!(accent_of(red.chain(cyan)), 4, "red and cyan average to grey, but most of the picture is red");
        let sky = std::iter::repeat((128, 128, 128)).take(70).chain(std::iter::repeat((60, 140, 220)).take(30));
        assert_eq!(accent_of(sky), 1, "a grey picture with a blue third is blue");
        let speck = std::iter::repeat((128, 128, 128)).take(99).chain(std::iter::once((60, 190, 130)));
        assert_eq!(accent_of(speck), 0, "one green pixel in a grey picture is not a colour to follow");
        assert_eq!(accent_of(std::iter::repeat((250, 250, 252)).take(10)), 0, "near white has no hue");
        assert_eq!(accent_of(std::iter::empty()), 0);
    }

    #[test]
    fn the_accent_follows_a_real_wallpaper_file_s_sampled_colour() {
        let dir = std::env::temp_dir().join(format!("uxivil-accent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(accent_for(&solid(&dir, "red.png", [200, 40, 40])), Some(4));
        assert_eq!(accent_for(&solid(&dir, "blue.png", [60, 140, 220])), Some(1));
        assert_eq!(accent_for(&solid(&dir, "green.png", [60, 190, 130])), Some(2));
        assert_eq!(accent_for(&solid(&dir, "grey.png", [128, 128, 128])), Some(0));
        assert_eq!(accent_for(&solid(&dir, "black.png", [0, 0, 0])), Some(0));
        assert_eq!(accent_for(&dir.join("missing.png")), None, "a file that cannot be read picks nothing, so the caller keeps the last answer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_configured_dir_expands_the_home_tilde() {
        std::env::set_var("HOME", "/home/t");
        assert_eq!(dir("~/pics/wall"), PathBuf::from("/home/t/pics/wall"));
        assert_eq!(dir("/abs"), PathBuf::from("/abs"));
        assert_eq!(dir(""), PathBuf::from("/home/t/Pictures/Wallpapers"));
    }
}
