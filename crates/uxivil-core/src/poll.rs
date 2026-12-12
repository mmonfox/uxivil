use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, Notify};

pub fn publish<T: PartialEq>(tx: &watch::Sender<T>, v: T) -> bool {
    tx.send_if_modified(|cur| {
        let news = *cur != v;
        if news {
            *cur = v;
        }
        news
    })
}

pub fn spawn<T, F, Fut>(every: Duration, probe: F) -> watch::Receiver<T>
where
    T: Clone + PartialEq + Default + Send + Sync + 'static,
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send,
{
    spawn_kickable(every, probe).0
}

pub fn spawn_kickable<T, F, Fut>(every: Duration, probe: F) -> (watch::Receiver<T>, Arc<Notify>)
where
    T: Clone + PartialEq + Default + Send + Sync + 'static,
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send,
{
    spawn_paced(move |_| every, probe)
}

pub fn spawn_paced<T, P, F, Fut>(pace: P, probe: F) -> (watch::Receiver<T>, Arc<Notify>)
where
    T: Clone + PartialEq + Default + Send + Sync + 'static,
    P: Fn(&T) -> Duration + Send + 'static,
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send,
{
    let (tx, rx) = watch::channel(T::default());
    let kick = Arc::new(Notify::new());
    let k = kick.clone();
    tokio::spawn(async move {
        loop {
            let v = probe().await;
            let soon = pace(&v);
            publish(&tx, v);
            if tx.is_closed() {
                break;
            }
            tokio::select! {
                _ = tokio::time::sleep(soon) => {}
                _ = k.notified() => {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
            }
        }
    });
    (rx, kick)
}

pub fn spawn_gated<T, F, Fut>(every: Duration, mut want: watch::Receiver<bool>, probe: F) -> (watch::Receiver<T>, Arc<Notify>)
where
    T: Clone + PartialEq + Default + Send + Sync + 'static,
    F: Fn(bool) -> Fut + Send + 'static,
    Fut: Future<Output = (T, bool)> + Send,
{
    let (tx, rx) = watch::channel(T::default());
    let kick = Arc::new(Notify::new());
    let k = kick.clone();
    tokio::spawn(async move {
        loop {
            let watching = *want.borrow_and_update();
            let (v, timed) = probe(watching).await;
            publish(&tx, v);
            if tx.is_closed() {
                break;
            }
            if timed {
                tokio::select! {
                    _ = tokio::time::sleep(every) => {}
                    _ = k.notified() => {}
                    _ = want.changed() => {}
                }
            } else {
                tokio::select! {
                    _ = k.notified() => {}
                    r = want.changed() => {
                        if r.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    });
    (rx, kick)
}

pub async fn cmd(bin: &str, args: &[&str]) -> Option<String> {
    cmd_res(bin, args).await.ok()
}

pub const PATIENCE: Duration = Duration::from_secs(30);

pub async fn cmd_res(bin: &str, args: &[&str]) -> Result<String, String> {
    cmd_within(PATIENCE, bin, args).await
}

pub fn bin_path(name: &str) -> Option<std::path::PathBuf> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static FOUND: OnceLock<Mutex<HashMap<String, std::path::PathBuf>>> = OnceLock::new();
    if name.contains('/') {
        return Some(name.into());
    }
    let found = FOUND.get_or_init(|| Mutex::new(HashMap::new()));
    let mut found = crate::lock::held(found);
    if let Some(path) = found.get(name) {
        return Some(path.clone());
    }
    let path = std::env::var_os("PATH")?;
    let full = std::env::split_paths(&path).map(|dir| dir.join(name)).find(|candidate| candidate.is_file())?;
    found.insert(name.to_string(), full.clone());
    Some(full)
}

pub async fn cmd_within(patience: Duration, bin: &str, args: &[&str]) -> Result<String, String> {
    answered_within(patience, bin, args).await.unwrap_or_else(|| Err(format!("{bin} took too long to answer")))
}

pub async fn answered(bin: &str, args: &[&str]) -> Option<Result<String, String>> {
    answered_within(PATIENCE, bin, args).await
}

async fn answered_within(patience: Duration, bin: &str, args: &[&str]) -> Option<Result<String, String>> {
    let program = bin_path(bin).unwrap_or_else(|| bin.into());
    let running = tokio::process::Command::new(program).args(args).kill_on_drop(true).output();
    let out = match tokio::time::timeout(patience, running).await.ok()? {
        Ok(out) => out,
        Err(e) => return Some(Err(format!("{bin}: {e}"))),
    };
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        Some(Ok(stdout))
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Some(Err(if err.is_empty() { stdout } else { err }))
    }
}

pub fn read_sys(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

pub fn has_bin(name: &str) -> bool {
    bin_path(name).is_some()
}

pub fn multiline(text: &str, first_key: &str) -> Vec<Vec<(String, String)>> {
    let mut out: Vec<Vec<(String, String)>> = Vec::new();
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim().to_string(), v.trim().to_string());
        if k == first_key || out.is_empty() {
            out.push(Vec::new());
        }
        if let Some(group) = out.last_mut() {
            group.push((k, v));
        }
    }
    out
}

pub fn field<'a>(rec: &'a [(String, String)], key: &str) -> &'a str {
    rec.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_tool_that_says_no_is_told_apart_from_one_that_is_slow_to_answer() {
        assert_eq!(answered_within(Duration::from_secs(5), "echo", &["hi"]).await, Some(Ok("hi".to_string())));
        assert!(matches!(answered_within(Duration::from_secs(5), "false", &[]).await, Some(Err(_))), "a refusal is an answer");
        assert!(matches!(answered_within(Duration::from_secs(5), "uxivil-no-such-tool", &[]).await, Some(Err(_))), "a missing tool is an answer");
        assert_eq!(answered_within(Duration::from_millis(20), "sleep", &["2"]).await, None, "silence is not an answer");
        assert_eq!(cmd_within(Duration::from_millis(20), "sleep", &["2"]).await, Err("sleep took too long to answer".to_string()));
    }

    #[test]
    fn multiline_keeps_colons_in_values() {
        let text = "IN-USE:                                 *\nSSID:                                   a:b:c\nSIGNAL:                                 59\nIN-USE:                                  \nSSID:                                   x\nSIGNAL:                                 10\n";
        let recs = multiline(text, "IN-USE");
        assert_eq!(recs.len(), 2);
        assert_eq!(field(&recs[0], "SSID"), "a:b:c");
        assert_eq!(field(&recs[0], "IN-USE"), "*");
        assert_eq!(field(&recs[1], "IN-USE"), "");
        assert_eq!(field(&recs[1], "SIGNAL"), "10");
        assert_eq!(field(&recs[1], "NOPE"), "");
    }

    #[tokio::test]
    async fn a_gated_poll_runs_its_timer_only_while_it_is_wanted() {
        let runs = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counted = runs.clone();
        let (set_want, want) = watch::channel(false);
        let count = || runs.load(std::sync::atomic::Ordering::SeqCst);
        let (rx, _kick) = spawn_gated(Duration::from_millis(10), want, move |watching| {
            let counted = counted.clone();
            async move { (counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1, watching) }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(count(), 1, "an unwanted poll probes once and then waits");
        set_want.send(true).expect("the gate opens");
        tokio::time::sleep(Duration::from_millis(45)).await;
        assert!(count() >= 4, "a wanted poll keeps its timer, ran {} times", count());
        set_want.send(false).expect("the gate closes");
        tokio::time::sleep(Duration::from_millis(20)).await;
        let settled = count();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(count(), settled, "closing the gate stops the timer");
        assert!(*rx.borrow() > 0);
    }

    #[tokio::test]
    async fn a_tool_that_will_not_come_back_is_given_up_on_and_says_which_one_it_was() {
        let started = std::time::Instant::now();
        let err = cmd_within(Duration::from_millis(100), "sleep", &["120"]).await.expect_err("it is given up on");
        assert!(err.contains("sleep") && err.contains("too long"), "{err}");
        assert!(started.elapsed() < Duration::from_secs(5), "the wait is the deadline, not the tool's own running time: {:?}", started.elapsed());
        assert_eq!(cmd_within(Duration::from_secs(5), "echo", &["hello"]).await, Ok("hello".to_string()), "one that answers in time is heard");
    }

    #[tokio::test]
    async fn a_value_that_has_not_moved_is_never_announced() {
        let (tx, mut rx) = watch::channel(0u32);
        assert!(!publish(&tx, 0), "the value it already holds is not news");
        assert!(!rx.has_changed().expect("the channel is open"));
        assert!(publish(&tx, 7), "a different value is");
        assert!(rx.has_changed().expect("the channel is open"));
        assert_eq!(*rx.borrow_and_update(), 7);
        assert!(!publish(&tx, 7), "and saying it twice wakes nobody a second time");
        assert!(!rx.has_changed().expect("the channel is open"));
    }

    #[test]
    fn a_command_is_handed_to_exec_by_its_full_path_so_nothing_walks_the_path_again() {
        let found = bin_path("sh").expect("sh is on PATH wherever these tests run");
        assert!(found.is_absolute(), "exec is given {found:?}, which would send it back down PATH");
        assert!(found.is_file());
        assert_eq!(bin_path("sh"), Some(found), "the second answer comes from the first lookup");
        assert_eq!(bin_path("./sh"), Some(std::path::PathBuf::from("./sh")), "a name with a slash in it is already a path");
        assert_eq!(bin_path("a-program-nobody-here-has"), None, "and what is not there is not there, so has_bin still answers");
    }

    #[tokio::test]
    async fn a_gated_poll_wakes_on_a_kick_even_while_it_is_not_wanted() {
        let (_set_want, want) = watch::channel(false);
        let (mut rx, kick) = spawn_gated(Duration::from_secs(3600), want, |watching| async move { (u32::from(!watching) + 7, false) });
        rx.changed().await.expect("a first sample");
        assert_eq!(*rx.borrow(), 8);
        kick.notify_one();
        let _ = tokio::time::timeout(Duration::from_millis(500), rx.changed()).await;
        assert_eq!(*rx.borrow(), 8, "a kick re-probes without the timer ever running");
    }
}
