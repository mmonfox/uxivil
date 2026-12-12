use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{watch, Notify};

use crate::poll::{cmd, has_bin};

pub const MAX_ENTRIES: usize = 30;
pub const MAX_BYTES: usize = 2048;
pub const EVERY: Duration = Duration::from_secs(1);
pub const MAX_IMAGE_BYTES: usize = 32 << 20;
const IMAGE: &str = "\u{1}image:";
const FOLLOW_AGAIN: Duration = Duration::from_secs(5);
const WATCH: &str = "trap '' PIPE; echo || kill $PPID";

pub const THUMB: u32 = 36;
const THUMB_RADIUS: f32 = 8.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub entry: String,
    pub w: u32,
    pub h: u32,
    pub thumb: Option<crate::apps::Icon>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Clipboard {
    pub available: bool,
    pub entries: Vec<String>,
    pub pictures: Vec<Picture>,
}

pub fn available() -> bool {
    has_bin("wl-paste") && has_bin("wl-copy")
}

pub fn path() -> PathBuf {
    crate::config::state_path("clipboard")
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn images() -> PathBuf {
    crate::config::state_path("clipboard-images")
}

pub fn is_image(entry: &str) -> bool {
    entry.starts_with(IMAGE)
}

pub fn image_of(entry: &str) -> Option<PathBuf> {
    let name = entry.strip_prefix(IMAGE)?;
    (!name.is_empty() && !name.contains('/') && name != "..").then(|| images().join(name))
}

fn image_entry(bytes: &[u8]) -> String {
    format!("{IMAGE}{:016x}.png", crate::config::fingerprint(bytes))
}

fn keepable(entry: &str) -> bool {
    textual(entry) || image_of(entry).is_some()
}

pub fn textual(s: &str) -> bool {
    !s.trim().is_empty() && !s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}

pub fn clip(s: &str) -> String {
    if s.len() <= MAX_BYTES {
        return s.to_string();
    }
    let mut end = MAX_BYTES;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

pub fn push(entries: &mut Vec<String>, text: &str) -> bool {
    if !keepable(text) {
        return false;
    }
    let entry = if textual(text) { clip(text) } else { text.to_string() };
    if entries.first().is_some_and(|f| *f == entry) {
        return false;
    }
    entries.retain(|e| *e != entry);
    entries.insert(0, entry);
    entries.truncate(MAX_ENTRIES);
    true
}

pub fn encode(entries: &[String]) -> String {
    entries.iter().map(|e| escape(e)).collect::<Vec<String>>().join("\n") + "\n"
}

pub fn decode(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let raw = unescape(line);
        let entry = if textual(&raw) { clip(&raw) } else { raw };
        if keepable(&entry) && !out.contains(&entry) {
            out.push(entry);
        }
    }
    out.truncate(MAX_ENTRIES);
    out
}

pub fn load() -> Vec<String> {
    decode(&std::fs::read_to_string(path()).unwrap_or_default())
}

pub async fn save(entries: Vec<String>) {
    crate::store::write(path(), encode(&entries)).await;
    let files = std::fs::read_dir(images()).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    for stale in unkept(&entries, files.into_iter()) {
        crate::store::remove(stale).await;
    }
}

pub async fn selection() -> Option<String> {
    cmd("wl-paste", &["--no-newline", "--type", "text"]).await.filter(|s| textual(s))
}

pub fn secret(types: &str) -> bool {
    types.lines().any(|t| t.to_ascii_lowercase().contains("passwordmanagerhint"))
}

async fn offered() -> String {
    cmd("wl-paste", &["--list-types"]).await.unwrap_or_default()
}

pub async fn copy_png(bytes: Vec<u8>) {
    use tokio::io::AsyncWriteExt;
    let child = tokio::process::Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&bytes).await;
    }
    let _ = child.wait().await;
}

pub async fn copy(text: String) {
    match image_of(&text) {
        Some(path) => {
            if let Ok(bytes) = tokio::fs::read(&path).await {
                copy_png(bytes).await;
            }
        }
        None => {
            let _ = tokio::process::Command::new("wl-copy").arg("--").arg(text).stdin(std::process::Stdio::null()).spawn();
        }
    }
}

fn picture(types: &str) -> bool {
    let offered: Vec<&str> = types.lines().map(str::trim).collect();
    offered.contains(&"image/png") && !offered.iter().any(|t| t.starts_with("text/plain") || *t == "UTF8_STRING")
}

async fn now_copied() -> Option<String> {
    let types = offered().await;
    if secret(&types) {
        return None;
    }
    if !picture(&types) {
        return selection().await;
    }
    let out = tokio::process::Command::new("wl-paste").args(["--type", "image/png"]).output().await.ok()?;
    if !out.status.success() || out.stdout.is_empty() || out.stdout.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let entry = image_entry(&out.stdout);
    let path = image_of(&entry)?;
    if !path.exists() {
        crate::store::write_bytes(path, out.stdout).await;
    }
    Some(entry)
}

fn pictures(entries: &[String]) -> Vec<Picture> {
    entries
        .iter()
        .filter_map(|entry| {
            let path = image_of(entry)?;
            let (w, h) = image::image_dimensions(&path).ok()?;
            Some(Picture { entry: entry.clone(), w, h, thumb: crate::thumbs::of(&path, THUMB, THUMB, THUMB_RADIUS) })
        })
        .collect()
}

fn unkept(entries: &[String], files: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    let kept: Vec<PathBuf> = entries.iter().filter_map(|e| image_of(e)).collect();
    files.filter(|f| f.extension().is_some_and(|e| e == "png") && !kept.contains(f)).collect()
}

async fn remember(entry: &str) -> bool {
    let mut entries = tokio::task::spawn_blocking(load).await.unwrap_or_default();
    if !push(&mut entries, entry) {
        return false;
    }
    save(entries).await;
    true
}

async fn follow(following: Arc<AtomicBool>, kick: Arc<Notify>) {
    use tokio::io::AsyncBufReadExt;
    loop {
        let watcher = tokio::process::Command::new("wl-paste")
            .args(["--watch", "sh", "-c", WATCH])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn();
        let Ok(mut watcher) = watcher else { return };
        let Some(out) = watcher.stdout.take() else { return };
        let mut changes = tokio::io::BufReader::new(out).lines();
        while let Ok(Some(_)) = changes.next_line().await {
            following.store(true, Ordering::Relaxed);
            if let Some(entry) = now_copied().await {
                if remember(&entry).await {
                    kick.notify_one();
                }
            }
        }
        following.store(false, Ordering::Relaxed);
        let _ = watcher.wait().await;
        tokio::time::sleep(FOLLOW_AGAIN).await;
    }
}

pub fn spawn(want: watch::Receiver<bool>) -> (watch::Receiver<Clipboard>, Arc<Notify>) {
    let usable = available();
    let following = Arc::new(AtomicBool::new(false));
    let last: Arc<std::sync::Mutex<Option<String>>> = Arc::new(std::sync::Mutex::new(None));
    let followed = following.clone();
    let (rx, kick) = crate::poll::spawn_gated(EVERY, want, move |watching| {
        let (last, followed) = (last.clone(), followed.clone());
        async move {
            if watching && usable && !followed.load(Ordering::Relaxed) {
                if let Some(entry) = now_copied().await {
                    let fresh = crate::lock::held(&last).as_deref() != Some(entry.as_str());
                    if fresh {
                        *crate::lock::held(&last) = Some(entry.clone());
                        remember(&entry).await;
                    }
                }
            }
            let (entries, pictures) = tokio::task::spawn_blocking(|| {
                let entries = load();
                let pictures = pictures(&entries);
                (entries, pictures)
            })
            .await
            .unwrap_or_default();
            (Clipboard { available: usable, entries, pictures }, watching)
        }
    });
    if usable {
        tokio::spawn(follow(following, kick.clone()));
    }
    (rx, kick)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newlines_and_tabs_survive_a_round_trip_on_one_line() {
        let entry = "a\nb\tc\\d\re";
        let line = escape(entry);
        assert!(!line.contains('\n'), "{line}");
        assert_eq!(line, "a\\nb\\tc\\\\d\\re");
        assert_eq!(unescape(&line), entry);
        let list = vec![entry.to_string(), "plain".to_string()];
        assert_eq!(decode(&encode(&list)), list);
        assert_eq!(decode(""), Vec::<String>::new());
    }

    #[test]
    fn a_repeat_moves_to_the_front_instead_of_stacking_up() {
        let mut list = Vec::new();
        assert!(push(&mut list, "one"));
        assert!(push(&mut list, "two"));
        assert!(!push(&mut list, "two"), "the same text twice in a row is one entry");
        assert!(push(&mut list, "one"));
        assert_eq!(list, vec!["one", "two"]);
    }

    #[test]
    fn the_store_keeps_thirty_newest_entries() {
        let mut list = Vec::new();
        for i in 0..40 {
            assert!(push(&mut list, &format!("e{i}")));
        }
        assert_eq!(list.len(), MAX_ENTRIES);
        assert_eq!(list[0], "e39");
        assert_eq!(list[MAX_ENTRIES - 1], "e10");
        assert_eq!(decode(&encode(&list)).len(), MAX_ENTRIES);
    }

    #[test]
    fn what_a_password_manager_marks_as_a_secret_is_not_kept() {
        let plain = "text/plain;charset=utf-8\nUTF8_STRING\ntext/plain\nSTRING\n";
        assert!(!secret(plain), "an ordinary copy is remembered");
        assert!(secret(&format!("{plain}x-kde-passwordManagerHint\n")), "the hint KeePassXC and Firefox set");
        assert!(secret(&format!("{plain}application/x-kde-passwordmanagerhint\n")), "the same hint, however it is spelled");
        assert!(!secret(""), "nothing offered is nothing to hide");
    }

    #[test]
    fn binary_and_blank_selections_are_skipped_and_long_ones_are_cut() {
        let mut list = Vec::new();
        assert!(!push(&mut list, "\u{0}\u{1}png"));
        assert!(!push(&mut list, "   \n "));
        assert!(!push(&mut list, ""));
        assert!(list.is_empty());
        let long = "\u{e4}".repeat(MAX_BYTES);
        assert!(push(&mut list, &long));
        assert!(list[0].len() <= MAX_BYTES, "{}", list[0].len());
        assert!(list[0].chars().all(|c| c == '\u{e4}'), "a cut never splits a character");
    }

    #[test]
    fn a_copied_picture_is_kept_by_name_and_survives_a_round_trip() {
        let entry = image_entry(b"png bytes");
        assert!(is_image(&entry));
        assert!(!is_image("image:not a marker"));
        let path = image_of(&entry).expect("a picture entry names its file");
        assert_eq!(path.parent(), Some(images().as_path()), "the file lives with the other pictures");
        assert_eq!(image_entry(b"png bytes"), entry, "the same picture copied twice is one entry");
        let mut list = vec!["text".to_string()];
        assert!(push(&mut list, &entry), "a picture is history like text is");
        assert_eq!(list[0], entry);
        assert_eq!(decode(&encode(&list)), list);
    }

    #[test]
    fn a_picture_entry_never_names_a_file_outside_its_folder() {
        assert_eq!(image_of(&format!("{IMAGE}../../config")), None);
        assert_eq!(image_of(&format!("{IMAGE}..")), None);
        assert_eq!(image_of(IMAGE), None);
        assert_eq!(image_of("plain text"), None);
        let mut list = Vec::new();
        assert!(!push(&mut list, &format!("{IMAGE}../x")));
        assert!(list.is_empty());
    }

    #[test]
    fn only_a_copy_with_no_text_is_taken_as_a_picture() {
        assert!(picture("image/png\n"));
        assert!(picture("text/html\nimage/png\nimage/jpeg\n"), "a browser's Copy Image");
        assert!(!picture("text/plain;charset=utf-8\nimage/png\n"), "text that also offers a picture is kept as text");
        assert!(!picture("UTF8_STRING\nimage/png\n"));
        assert!(!picture("image/jpeg\n"), "the history keeps what wl-copy can give back as image/png");
        assert!(!picture(""));
    }

    #[test]
    fn a_picture_file_leaves_when_its_entry_does() {
        let kept = image_entry(b"a");
        let gone = image_of(&image_entry(b"b")).unwrap();
        let writing = crate::store::tmp_of(&gone);
        let files = vec![image_of(&kept).unwrap(), gone.clone(), writing];
        assert_eq!(unkept(&[kept, "text".to_string()], files.into_iter()), vec![gone], "a file being written is not swept");
        assert_eq!(unkept(&[], std::iter::empty()), Vec::<PathBuf>::new());
    }
}
