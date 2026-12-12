use std::path::PathBuf;
use std::sync::Mutex;

use crate::lock::held;
use crate::poll::{cmd, has_bin};

const RECORDERS: [&str; 2] = ["wf-recorder", "wl-screenrec"];

static RUNNING: Mutex<Option<(u32, PathBuf)>> = Mutex::new(None);

fn recorder(has: impl Fn(&str) -> bool) -> Option<&'static str> {
    has("slurp").then(|| RECORDERS.into_iter().find(|b| has(b))).flatten()
}

pub fn available() -> bool {
    recorder(has_bin).is_some()
}

fn videos() -> PathBuf {
    std::env::var_os("XDG_VIDEOS_DIR").map(PathBuf::from).unwrap_or_else(|| crate::config::home().join("Videos"))
}

fn args(geometry: &str, path: &std::path::Path) -> Vec<String> {
    vec!["-g".into(), geometry.into(), "-f".into(), path.to_string_lossy().into_owned()]
}

pub async fn start() -> Result<PathBuf, String> {
    let bin = recorder(has_bin).ok_or("No screen recorder: install wf-recorder or wl-screenrec, and slurp")?;
    let Some(geometry) = crate::color::drag_region().await else { return Err(String::new()) };
    let dir = videos();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let when = cmd("date", &["+%Y-%m-%d %H.%M.%S"]).await.unwrap_or_else(|| "now".into());
    let path = dir.join(format!("Recording {when}.mp4"));
    let child = tokio::process::Command::new(bin)
        .args(args(&geometry, &path))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("{bin}: {e}"))?;
    let pid = child.id().ok_or_else(|| format!("{bin} ended at once"))?;
    *held(&RUNNING) = Some((pid, path.clone()));
    tokio::spawn(async move {
        let mut child = child;
        let _ = child.wait().await;
        let mut running = held(&RUNNING);
        if running.as_ref().is_some_and(|(p, _)| *p == pid) {
            *running = None;
        }
    });
    Ok(path)
}

pub async fn stop() -> Option<PathBuf> {
    let (pid, path) = held(&RUNNING).clone()?;
    let _ = cmd("kill", &["-INT", &pid.to_string()]).await;
    for _ in 0..50 {
        if held(&RUNNING).is_none() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    path.exists().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorder_needs_a_way_to_choose_the_region_too() {
        let with = |bins: &'static [&'static str]| move |b: &str| bins.contains(&b);
        assert_eq!(recorder(with(&["wf-recorder", "slurp"])), Some("wf-recorder"));
        assert_eq!(recorder(with(&["wl-screenrec", "slurp"])), Some("wl-screenrec"));
        assert_eq!(recorder(with(&["wf-recorder", "wl-screenrec", "slurp"])), Some("wf-recorder"), "one order, so the same machine always picks the same tool");
        assert_eq!(recorder(with(&["wf-recorder"])), None, "without slurp there is no region to record");
        assert_eq!(recorder(with(&["slurp"])), None);
    }

    #[test]
    fn both_recorders_take_the_region_and_the_file_the_same_way() {
        let a = args("10,20 300x200", std::path::Path::new("/v/Recording.mp4"));
        assert_eq!(a, ["-g", "10,20 300x200", "-f", "/v/Recording.mp4"]);
    }
}
