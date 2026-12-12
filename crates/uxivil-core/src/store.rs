use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::Mutex as Gate;

fn gate(path: &Path) -> Arc<Gate<()>> {
    static GATES: OnceLock<Mutex<HashMap<PathBuf, Arc<Gate<()>>>>> = OnceLock::new();
    let gates = GATES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = crate::lock::held(gates);
    map.entry(path.to_path_buf()).or_default().clone()
}

pub fn tmp_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

pub async fn write(path: PathBuf, text: String) {
    write_bytes(path, text.into_bytes()).await;
}

pub async fn write_bytes(path: PathBuf, bytes: Vec<u8>) {
    let gate = gate(&path);
    let _held = gate.lock().await;
    let _ = tokio::task::spawn_blocking(move || put(&path, &bytes)).await;
}

pub fn write_soon(path: PathBuf, text: String) {
    tokio::spawn(write(path, text));
}

pub fn update_soon<F>(path: PathBuf, edit: F)
where
    F: FnOnce(String) -> Option<String> + Send + 'static,
{
    tokio::spawn(update(path, edit));
}

pub async fn update<F>(path: PathBuf, edit: F)
where
    F: FnOnce(String) -> Option<String> + Send + 'static,
{
    let gate = gate(&path);
    let _held = gate.lock().await;
    let _ = tokio::task::spawn_blocking(move || {
        let Some(text) = current(&path) else { return };
        if let Some(out) = edit(text) {
            put(&path, out.as_bytes());
        }
    })
    .await;
}

pub async fn remove(path: PathBuf) {
    let gate = gate(&path);
    let _held = gate.lock().await;
    let _ = tokio::task::spawn_blocking(move || {
        let _ = std::fs::remove_file(&path);
    })
    .await;
}

fn current(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(e) => {
            tracing::warn!(%e, path = %path.display(), "file cannot be read, leaving it as it is");
            None
        }
    }
}

fn settled(tmp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(tmp)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn put(path: &Path, bytes: &[u8]) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = tmp_of(path);
    if settled(&tmp, bytes).is_err() || std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uxivil-store-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("file")
    }

    #[tokio::test]
    async fn what_the_shell_keeps_is_readable_by_nobody_else() {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch("private");
        write(path.clone(), "what was copied".into()).await;
        let mode = std::fs::metadata(&path).expect("the file exists").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the clipboard, the notifications and the calendar are the user's own");
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn two_overlapping_writes_to_one_path_end_with_the_last_content() {
        let path = scratch("overlap");
        let (a, b) = (path.clone(), path.clone());
        tokio::join!(write(a, "first".into()), write(b, "second".into()));
        assert_eq!(std::fs::read_to_string(&path).expect("the file exists"), "second");
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn a_read_modify_write_sees_the_write_that_came_before_it() {
        let path = scratch("serial");
        let one = path.clone();
        let two = path.clone();
        tokio::join!(write(one, "a".into()), update(two, |text| Some(text + "b")));
        assert_eq!(std::fs::read_to_string(&path).expect("the file exists"), "ab");
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn a_write_lands_whole_and_leaves_no_scratch_file_behind() {
        let path = scratch("atomic");
        write(path.clone(), "one".into()).await;
        write(path.clone(), "a much longer body than the first one".into()).await;
        assert_eq!(std::fs::read_to_string(&path).expect("the file exists"), "a much longer body than the first one");
        assert!(!tmp_of(&path).exists(), "the scratch file is renamed away, never left half written");
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_read_is_never_rewritten_from_empty() {
        let path = scratch("unreadable");
        std::fs::create_dir_all(&path).expect("a directory where the file should be");
        update(path.clone(), |text| Some(text + "written")).await;
        assert!(path.is_dir(), "a path that will not read stops the write");
        assert!(!tmp_of(&path).exists());
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }

    #[tokio::test]
    async fn an_edit_that_declines_leaves_the_file_untouched_and_a_removal_is_not_an_error() {
        let path = scratch("decline");
        write(path.clone(), "kept".into()).await;
        update(path.clone(), |_| None).await;
        assert_eq!(std::fs::read_to_string(&path).expect("the file exists"), "kept");
        remove(path.clone()).await;
        remove(path.clone()).await;
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }
}
