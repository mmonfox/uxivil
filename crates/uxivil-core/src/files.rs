use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tokio::sync::watch;

use crate::xml;

pub const LIST_MAX: usize = 500;
pub const RECENT_MAX: usize = 15;
pub const DOWNLOADS_MAX: usize = 10;
pub const THUMB: u32 = 60;
pub const THUMB_RADIUS: f32 = 8.0;
pub const THUMB_MAX: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    Folder,
    Home,
    Drive,
    Image,
    Video,
    Audio,
    Archive,
    Text,
    Pdf,
    #[default]
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub hidden: bool,
    pub size: u64,
    pub kind: Kind,
    pub thumb: Option<crate::apps::Icon>,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Files {
    pub gen: u64,
    pub dir: Option<PathBuf>,
    pub entries: Vec<Entry>,
    pub recent: Vec<Entry>,
    pub downloads: Vec<Entry>,
    pub places: Vec<Entry>,
}

pub fn home() -> PathBuf {
    crate::config::home_opt().unwrap_or_else(|| PathBuf::from("/"))
}

pub fn kind_of(name: &str, dir: bool) -> Kind {
    if dir {
        return Kind::Folder;
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "avif" | "tif" | "tiff" | "heic" | "ico" => Kind::Image,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "flv" | "mpg" | "mpeg" => Kind::Video,
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" | "wma" | "aiff" => Kind::Audio,
        "zip" | "tar" | "gz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "tgz" | "iso" | "deb" | "rpm" => Kind::Archive,
        "pdf" => Kind::Pdf,
        "txt" | "md" | "rs" | "toml" | "json" | "yaml" | "yml" | "sh" | "py" | "js" | "ts" | "c" | "h" | "cpp" | "hpp" | "go" | "lua" | "nix" | "html" | "css" | "xml" | "ini" | "conf" | "log" | "csv" => Kind::Text,
        _ => Kind::File,
    }
}

pub fn size_text(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;
    let (value, unit) = match bytes {
        b if b < KB => return format!("{b} B"),
        b if b < MB => (b as f64 / KB as f64, "KB"),
        b if b < GB => (b as f64 / MB as f64, "MB"),
        b if b < TB => (b as f64 / GB as f64, "GB"),
        b => (b as f64 / TB as f64, "TB"),
    };
    if value < 10.0 {
        format!("{value:.1} {unit}")
    } else {
        format!("{} {unit}", value.round() as u64)
    }
}

pub fn user_dirs(text: &str, home: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim();
        if !key.starts_with("XDG_") {
            continue;
        }
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if value.is_empty() {
            continue;
        }
        let path = match value.strip_prefix("$HOME/").or_else(|| value.strip_prefix("${HOME}/")) {
            Some(rest) => home.join(rest),
            None if value == "$HOME" || value == "${HOME}" => home.to_path_buf(),
            None => PathBuf::from(value),
        };
        out.insert(key.to_string(), path);
    }
    out
}

pub fn user_dir(dirs: &HashMap<String, PathBuf>, key: &str, home: &Path, fallback: &str) -> PathBuf {
    dirs.get(key).cloned().unwrap_or_else(|| home.join(fallback))
}

pub fn recent_paths(xbel: &str) -> Vec<PathBuf> {
    let Some(doc) = xml::parse(xbel) else { return Vec::new() };
    let mut marks: Vec<(String, PathBuf)> = Vec::new();
    for b in doc.every("bookmark") {
        let Some(href) = b.attr("href").and_then(|h| h.strip_prefix("file://")) else { continue };
        let stamp = b.attr("visited").or_else(|| b.attr("modified")).or_else(|| b.attr("added")).unwrap_or("").to_string();
        marks.push((stamp, PathBuf::from(crate::url::unpercent(href))));
    }
    marks.sort_by(|a, b| b.0.cmp(&a.0));
    let mut seen: Vec<PathBuf> = Vec::new();
    for (_, p) in marks {
        if !seen.contains(&p) {
            seen.push(p);
        }
    }
    seen
}

pub fn removable(mounts: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in mounts.lines() {
        let Some(point) = line.split_whitespace().nth(1) else { continue };
        let point = unescape_mount(point);
        if point.starts_with("/run/media/") || point.starts_with("/media/") {
            let p = PathBuf::from(point);
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn unescape_mount(s: &str) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('\\') {
        out.extend_from_slice(&rest.as_bytes()[..at]);
        let code = rest.get(at + 1..at + 4).and_then(|d| u8::from_str_radix(d, 8).ok());
        match code {
            Some(b) => {
                out.push(b);
                rest = &rest[at + 4..];
            }
            None => {
                out.push(b'\\');
                rest = &rest[at + 1..];
            }
        }
    }
    out.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&out).into_owned()
}

fn entry_of(path: PathBuf) -> Option<Entry> {
    let meta = std::fs::metadata(&path).or_else(|_| std::fs::symlink_metadata(&path)).ok()?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned());
    let dir = meta.is_dir();
    let at = meta.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    Some(Entry { hidden: name.starts_with('.'), kind: kind_of(&name, dir), size: if dir { 0 } else { meta.len() }, name, path, dir, thumb: None, at })
}

fn named(path: PathBuf, name: &str, kind: Kind) -> Option<Entry> {
    path.is_dir().then(|| Entry { name: name.to_string(), path, dir: true, hidden: false, size: 0, kind, thumb: None, at: 0 })
}

pub fn pictured(entries: &mut [Entry]) {
    for e in entries.iter_mut().filter(|e| !e.dir && crate::thumbs::is_image(&e.path)).take(THUMB_MAX) {
        e.thumb = crate::thumbs::of(&e.path, THUMB, THUMB, THUMB_RADIUS);
    }
}

pub fn sort(entries: &mut [Entry]) {
    entries.sort_by_key(|e| (e.hidden, !e.dir, e.name.to_lowercase(), e.name.clone()));
}

pub fn list(dir: &Path) -> Vec<Entry> {
    let Ok(reader) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Entry> = reader.flatten().filter_map(|e| entry_of(e.path())).collect();
    sort(&mut out);
    out.truncate(LIST_MAX);
    pictured(&mut out);
    out
}

pub fn newest(dir: &Path, limit: usize) -> Vec<Entry> {
    let Ok(reader) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Entry> = reader.flatten().filter_map(|e| entry_of(e.path())).filter(|e| !e.hidden).collect();
    out.sort_by_key(|e| (std::cmp::Reverse(e.at), e.name.clone()));
    out.truncate(limit);
    pictured(&mut out);
    out
}

pub fn places() -> Vec<Entry> {
    let home = home();
    let dirs = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).map(|t| user_dirs(&t, &home)).unwrap_or_default();
    let mut out: Vec<Entry> = Vec::new();
    out.extend(named(home.clone(), "Home", Kind::Home));
    for (key, label, fallback) in [
        ("XDG_DESKTOP_DIR", "Desktop", "Desktop"),
        ("XDG_DOCUMENTS_DIR", "Documents", "Documents"),
        ("XDG_PICTURES_DIR", "Pictures", "Pictures"),
        ("XDG_MUSIC_DIR", "Music", "Music"),
        ("XDG_VIDEOS_DIR", "Videos", "Videos"),
        ("XDG_DOWNLOAD_DIR", "Downloads", "Downloads"),
    ] {
        out.extend(named(user_dir(&dirs, key, &home, fallback), label, Kind::Folder));
    }
    let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    for p in removable(&mounts) {
        let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned());
        out.extend(named(p, &label, Kind::Drive));
    }
    out
}

pub fn downloads_dir() -> PathBuf {
    let home = home();
    let dirs = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).map(|t| user_dirs(&t, &home)).unwrap_or_default();
    user_dir(&dirs, "XDG_DOWNLOAD_DIR", &home, "Downloads")
}

pub fn recent() -> Vec<Entry> {
    let path = home().join(".local/share/recently-used.xbel");
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut out: Vec<Entry> = recent_paths(&text).into_iter().filter_map(entry_of).take(RECENT_MAX).collect();
    pictured(&mut out);
    out
}

pub fn sample(gen: u64, dir: Option<PathBuf>) -> Files {
    match dir {
        Some(d) => Files { gen, entries: list(&d), dir: Some(d), ..Default::default() },
        None => Files { gen, dir: None, entries: Vec::new(), recent: recent(), downloads: newest(&downloads_dir(), DOWNLOADS_MAX), places: places() },
    }
}

pub fn spawn(mut want: watch::Receiver<(u64, Option<PathBuf>)>) -> watch::Receiver<Files> {
    let (tx, rx) = watch::channel(Files::default());
    tokio::task::spawn_blocking(|| {
        let gone = crate::thumbs::tidy(crate::thumbs::BUDGET);
        if gone > 0 {
            tracing::info!(gone, budget = crate::thumbs::BUDGET, "thumbnails swept");
        }
    });
    tokio::spawn(async move {
        loop {
            let (gen, dir) = want.borrow_and_update().clone();
            let v = tokio::task::spawn_blocking(move || sample(gen, dir)).await.unwrap_or_default();
            crate::poll::publish(&tx, v);
            if want.changed().await.is_err() {
                break;
            }
        }
    });
    rx
}

pub async fn open(path: PathBuf) {
    let _ = tokio::process::Command::new("xdg-open").arg(path).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dirs_expand_home_and_ignore_comments() {
        let text = "# Generated\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"$HOME/dl\"\n# XDG_MUSIC_DIR=\"$HOME/nope\"\nXDG_VIDEOS_DIR=\"/mnt/video\"\nXDG_PICTURES_DIR=\"$HOME\"\nJUNK=\"x\"\n";
        let home = PathBuf::from("/home/user");
        let d = user_dirs(text, &home);
        assert_eq!(d.get("XDG_DOWNLOAD_DIR"), Some(&PathBuf::from("/home/user/dl")));
        assert_eq!(d.get("XDG_DESKTOP_DIR"), Some(&PathBuf::from("/home/user/Desktop")));
        assert_eq!(d.get("XDG_VIDEOS_DIR"), Some(&PathBuf::from("/mnt/video")));
        assert_eq!(d.get("XDG_PICTURES_DIR"), Some(&home));
        assert_eq!(d.get("XDG_MUSIC_DIR"), None);
        assert_eq!(d.get("JUNK"), None);
        assert_eq!(user_dir(&d, "XDG_MUSIC_DIR", &home, "Music"), PathBuf::from("/home/user/Music"));
        assert_eq!(user_dir(&d, "XDG_DOWNLOAD_DIR", &home, "Downloads"), PathBuf::from("/home/user/dl"));
    }

    #[test]
    fn recent_bookmarks_come_back_newest_first_without_repeats() {
        let xbel = r#"<?xml version="1.0" encoding="UTF-8"?>
            <xbel version="1.0">
              <bookmark href="file:///home/user/a%20b.pdf" added="2026-01-01T00:00:00Z" modified="2026-01-01T00:00:00Z" visited="2026-01-01T00:00:00Z"/>
              <bookmark href="file:///home/user/new.png" added="2026-03-02T00:00:00Z" modified="2026-03-02T00:00:00Z" visited="2026-03-02T00:00:00Z"/>
              <bookmark href="file:///home/user/mid.txt" visited="2026-02-01T00:00:00Z"/>
              <bookmark href="file:///home/user/new.png" visited="2026-01-15T00:00:00Z"/>
              <bookmark href="sftp://elsewhere/x" visited="2026-09-01T00:00:00Z"/>
            </xbel>"#;
        let got = recent_paths(xbel);
        assert_eq!(
            got,
            vec![PathBuf::from("/home/user/new.png"), PathBuf::from("/home/user/mid.txt"), PathBuf::from("/home/user/a b.pdf")],
            "newest first, percent decoded, non-file schemes dropped"
        );
        assert!(recent_paths("not xml at all").is_empty());
    }

    #[test]
    fn sizes_read_as_short_human_numbers() {
        let cases = [(0u64, "0 B"), (999, "999 B"), (1024, "1.0 KB"), (12_288, "12 KB"), (3_565_158, "3.4 MB"), (1_073_741_824, "1.0 GB"), (1_099_511_627_776, "1.0 TB")];
        for (bytes, want) in cases {
            assert_eq!(size_text(bytes), want, "{bytes}");
        }
    }

    #[test]
    fn a_name_picks_its_kind_from_the_extension() {
        let cases = [
            ("photo.PNG", Kind::Image),
            ("clip.mkv", Kind::Video),
            ("song.flac", Kind::Audio),
            ("backup.tar.gz", Kind::Archive),
            ("paper.pdf", Kind::Pdf),
            ("notes.md", Kind::Text),
            ("main.rs", Kind::Text),
            ("thing", Kind::File),
            ("archive.tar.unknown", Kind::File),
        ];
        for (name, want) in cases {
            assert_eq!(kind_of(name, false), want, "{name}");
        }
        assert_eq!(kind_of("Downloads", true), Kind::Folder);
        assert_eq!(kind_of("photo.png", true), Kind::Folder, "a directory is a folder whatever it is called");
    }

    #[test]
    fn removable_volumes_come_from_the_media_mount_points() {
        let mounts = "/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /run/media/user/My\\040Stick vfat rw 0 0\n/dev/sdc1 /media/usb ext4 rw 0 0\ntmpfs /run/user/1000 tmpfs rw 0 0\n";
        assert_eq!(removable(mounts), vec![PathBuf::from("/run/media/user/My Stick"), PathBuf::from("/media/usb")]);
        assert!(removable("").is_empty());
        let named = "/dev/sdb1 /run/media/user/Nu\\303\\253ve\\040K\\303\\274che ext4 rw 0 0\n";
        assert_eq!(removable(named), vec![PathBuf::from("/run/media/user/Nuëve Küche")], "an escaped byte is a byte of UTF-8, not a character of its own");
    }

    #[test]
    fn a_listing_reads_what_it_sorts_by_once() {
        let root = std::env::temp_dir().join(format!("uxivil-files-newest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a scratch directory");
        for (i, name) in ["old.txt", "middle.txt", "new.txt"].iter().enumerate() {
            std::fs::write(root.join(name), "x").expect("a file");
            let when = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + i as u64 * 60);
            let file = std::fs::File::options().write(true).open(root.join(name)).expect("the file opens");
            file.set_modified(when).expect("a time can be set");
        }
        let newest = newest(&root, 10);
        assert_eq!(newest.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["new.txt", "middle.txt", "old.txt"]);
        assert!(newest[0].at > newest[1].at, "each entry carries the time it was written, so the sort asks the filesystem nothing");
        assert_eq!(newest[2].at, 1_700_000_000);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_link_with_nothing_at_the_end_of_it_is_still_listed() {
        let root = std::env::temp_dir().join(format!("uxivil-files-dangling-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a scratch directory");
        std::fs::write(root.join("real.txt"), "x").expect("a file");
        std::os::unix::fs::symlink(root.join("gone.txt"), root.join("broken.txt")).expect("a link to nowhere");
        let names: Vec<String> = list(&root).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["broken.txt", "real.txt"], "a name in the directory is a name in the list");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_listing_puts_directories_first_then_names_then_hidden_and_caps_itself() {
        let root = std::env::temp_dir().join(format!("uxivil-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp dir");
        for name in ["zeta.txt", "Alpha.txt", ".secret", "beta.txt"] {
            std::fs::write(root.join(name), b"x").expect("write");
        }
        for name in ["sub", ".hidden-dir"] {
            std::fs::create_dir(root.join(name)).expect("mkdir");
        }
        for i in 0..LIST_MAX + 40 {
            std::fs::write(root.join(format!("pad-{i:04}.bin")), b"xx").expect("write");
        }
        let got = list(&root);
        assert_eq!(got.len(), LIST_MAX, "the listing is capped");
        assert_eq!(got[0].name, "sub", "directories lead");
        assert!(got[0].dir);
        assert_eq!(got[1].name, "Alpha.txt", "then names, case insensitively");
        assert_eq!(got[2].name, "beta.txt");
        assert!(got.iter().all(|e| !e.hidden), "hidden entries sort last, so the cap keeps the visible ones");
        assert_eq!(got.iter().find(|e| e.name == "Alpha.txt").map(|e| e.size), Some(1));
        assert!(got.iter().all(|e| e.thumb.is_none()), "nothing here is a picture, so nothing was decoded");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_pictures_are_given_a_thumbnail_and_never_more_than_the_cap() {
        let mut entries: Vec<Entry> = (0..THUMB_MAX + 5)
            .map(|i| Entry { name: format!("{i}.png"), path: PathBuf::from(format!("/does/not/exist/{i}.png")), kind: Kind::Image, ..Default::default() })
            .collect();
        entries.push(Entry { name: "notes.md".into(), path: PathBuf::from("/does/not/exist/notes.md"), kind: Kind::Text, ..Default::default() });
        entries.push(Entry { name: "sub".into(), path: PathBuf::from("/does/not/exist/sub.png"), dir: true, ..Default::default() });
        pictured(&mut entries);
        assert!(entries.iter().all(|e| e.thumb.is_none()), "a path that cannot be read leaves the kind icon in place");
        assert_eq!(THUMB, 60, "the grid draws a thumbnail at twice the icon size it is given");
    }
}
