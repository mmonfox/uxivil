use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::{watch, Notify};

pub const EVERY: Duration = Duration::from_secs(5);
pub const PATIENCE: Duration = Duration::from_secs(5);
pub const RUN_PATIENCE: Duration = Duration::from_secs(300);
pub const MAX_ID: usize = 48;
pub const MIN_EVERY: u64 = 2;
pub const DEFAULT_EVERY: u64 = 60;
pub const MAX_DAYS: usize = 7 * 53;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Action,
    Widget,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s.trim() {
            "action" | "quick action" | "tile" => Some(Kind::Action),
            "widget" | "block" => Some(Kind::Widget),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Script {
    pub id: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub label: String,
    pub group: String,
    pub icon: String,
    pub every: u64,
    pub text: String,
    pub detail: String,
    pub state: bool,
    pub days: Vec<u32>,
    pub day: Option<crate::calendar::Ymd>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scripts {
    pub available: bool,
    pub items: Vec<Script>,
}

pub fn dir() -> PathBuf {
    crate::config::config_path("scripts")
}

pub fn fields(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_string());
        if !k.is_empty() {
            out.push((k, v));
        }
    }
    out
}

fn value<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

pub fn declared(id: &str, path: &Path, text: &str) -> Option<Script> {
    let f = fields(text);
    let kind = Kind::parse(value(&f, "kind")?)?;
    let label = value(&f, "label").filter(|s| !s.is_empty()).unwrap_or(id).to_string();
    let every = value(&f, "every").and_then(|s| s.parse::<u64>().ok()).unwrap_or(DEFAULT_EVERY).max(MIN_EVERY);
    Some(Script {
        id: id.to_string(),
        path: path.to_path_buf(),
        kind,
        label,
        group: value(&f, "group").unwrap_or_default().trim().to_string(),
        icon: value(&f, "icon").unwrap_or_default().to_string(),
        every,
        ..Script::default()
    })
}

pub fn sampled(mut script: Script, text: &str) -> Script {
    let f = fields(text);
    script.text = value(&f, "text").unwrap_or_default().to_string();
    script.detail = value(&f, "detail").unwrap_or_default().to_string();
    script.state = matches!(value(&f, "state").map(str::trim), Some("on" | "yes" | "true" | "1"));
    script.days = value(&f, "days").map(days).unwrap_or_default();
    if let Some(label) = value(&f, "label").filter(|s| !s.is_empty()) {
        script.label = label.to_string();
    }
    script
}

fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn listed(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !runnable(&path) {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        if id.is_empty() || id.len() > MAX_ID || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            tracing::warn!(id, "a script name must be at most {MAX_ID} letters, digits, - or _");
            continue;
        }
        out.push((id.to_string(), path));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

enum Fate {
    Late,
    Broken(std::io::Error),
}

async fn within(path: &Path, arg: &str, patience: Duration, heard: bool) -> Result<std::process::Output, Fate> {
    let mut command = tokio::process::Command::new(path);
    command.arg(arg).process_group(0).kill_on_drop(true);
    if heard {
        command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    }
    let child = command.spawn().map_err(Fate::Broken)?;
    let group = child.id();
    match tokio::time::timeout(patience, child.wait_with_output()).await {
        Ok(done) => done.map_err(Fate::Broken),
        Err(_) => {
            if let Some(group) = group.and_then(|g| libc::pid_t::try_from(g).ok()) {
                unsafe { libc::killpg(group, libc::SIGKILL) };
            }
            Err(Fate::Late)
        }
    }
}

async fn ask(path: &Path, arg: &str) -> Option<String> {
    match within(path, arg, PATIENCE, true).await {
        Ok(out) if out.status.success() => Some(String::from_utf8_lossy(&out.stdout).to_string()),
        Ok(out) => {
            tracing::warn!(script = %path.display(), arg, status = ?out.status.code(), "a script answered with an error");
            None
        }
        Err(Fate::Late) => {
            tracing::warn!(script = %path.display(), arg, "a script took too long to answer and was stopped with everything it started");
            None
        }
        Err(Fate::Broken(e)) => {
            tracing::warn!(script = %path.display(), arg, error = %e, "a script could not be run");
            None
        }
    }
}

fn days(s: &str) -> Vec<u32> {
    let all: Vec<u32> = s.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).map(|t| t.parse().unwrap_or(0)).collect();
    all[all.len().saturating_sub(MAX_DAYS)..].to_vec()
}

fn dated(mut script: Script) -> Script {
    script.day = (!script.days.is_empty()).then(|| crate::clock::local_day(crate::clock::now_unix(), &crate::clock::east()));
    script
}

#[derive(Default)]
pub struct Book {
    held: HashMap<PathBuf, Held>,
}

struct Held {
    stamp: Option<SystemTime>,
    declared: Script,
    said: Script,
    next: Instant,
    rush: bool,
}

impl Book {
    fn ran(&mut self, path: &Path) {
        if let Some(held) = self.held.get_mut(path) {
            held.rush = true;
        }
    }
}

fn open(book: &Mutex<Book>) -> MutexGuard<'_, Book> {
    book.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

enum Turn {
    Declare,
    Poll(Script),
    Keep(Script),
}

pub async fn sample_due(dir: &Path, book: &Mutex<Book>) -> Scripts {
    let found = listed(dir);
    let now = Instant::now();
    let turns: Vec<(String, PathBuf, Option<SystemTime>, Turn)> = {
        let mut book = open(book);
        book.held.retain(|path, _| found.iter().any(|(_, p)| p == path));
        found
            .into_iter()
            .map(|(id, path)| {
                let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                let turn = match book.held.get_mut(&path) {
                    Some(held) if held.stamp == stamp && (held.rush || now >= held.next) => {
                        held.rush = false;
                        Turn::Poll(held.declared.clone())
                    }
                    Some(held) if held.stamp == stamp => Turn::Keep(held.said.clone()),
                    _ => Turn::Declare,
                };
                (id, path, stamp, turn)
            })
            .collect()
    };
    let mut items = Vec::new();
    for (id, path, stamp, turn) in turns {
        let declared = match turn {
            Turn::Keep(said) => {
                items.push(said);
                continue;
            }
            Turn::Poll(declared) => declared,
            Turn::Declare => {
                let Some(text) = ask(&path, "declare").await else { continue };
                let Some(script) = declared(&id, &path, &text) else {
                    tracing::warn!(id, "a script must declare a kind of action or widget");
                    continue;
                };
                script
            }
        };
        let said = match ask(&path, "poll").await {
            Some(out) => dated(sampled(declared.clone(), &out)),
            None => declared.clone(),
        };
        let next = Instant::now() + Duration::from_secs(declared.every);
        let mut held = open(book);
        let rush = held.held.get(&path).is_some_and(|h| h.rush);
        held.held.insert(path, Held { stamp, declared, said: said.clone(), next, rush });
        items.push(said);
    }
    Scripts { available: dir.is_dir(), items }
}

pub struct Feed {
    pub scripts: watch::Receiver<Scripts>,
    kick: Arc<Notify>,
    book: Arc<Mutex<Book>>,
}

impl Feed {
    pub async fn run(&self, path: PathBuf) {
        run(path.clone()).await;
        open(&self.book).ran(&path);
        self.kick.notify_one();
    }
}

pub fn spawn() -> Feed {
    let book = Arc::new(Mutex::new(Book::default()));
    let sampling = book.clone();
    let (scripts, kick) = crate::poll::spawn_kickable(EVERY, move || {
        let book = sampling.clone();
        async move { sample_due(&dir(), &book).await }
    });
    Feed { scripts, kick, book }
}

pub async fn run(path: PathBuf) {
    match within(&path, "run", RUN_PATIENCE, false).await {
        Ok(out) if out.status.success() => {}
        Ok(out) => tracing::warn!(script = %path.display(), status = ?out.status.code(), "a script run failed"),
        Err(Fate::Broken(e)) => tracing::warn!(script = %path.display(), error = %e, "a script could not be run"),
        Err(Fate::Late) => tracing::warn!(script = %path.display(), "a script run took too long and was stopped with everything it started"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn sample_in(dir: &Path) -> Scripts {
        sample_due(dir, &Mutex::new(Book::default())).await
    }

    fn documented() -> Vec<(String, String)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/SCRIPTS.md");
        let text = std::fs::read_to_string(path).expect("the scripts guide");
        let mut out = Vec::new();
        let mut body: Option<String> = None;
        for line in text.lines() {
            match (&mut body, line.trim_start().starts_with("```")) {
                (None, true) => body = Some(String::new()),
                (Some(held), true) => {
                    let held = std::mem::take(held);
                    body = None;
                    let name = held.lines().find_map(|l| l.strip_prefix("# ~/.config/uxivil/scripts/")).map(str::to_string);
                    if let Some(name) = name {
                        out.push((name, held));
                    }
                }
                (Some(held), false) => {
                    held.push_str(line);
                    held.push('\n');
                }
                (None, false) => {}
            }
        }
        out
    }

    const PROVEN: [(&str, &str, &str); 10] = [
        ("declare", "kind", "a_script_joins_its_kind_switched_off_and_waits_in_the_palette"),
        ("declare", "label", "the_layout_page_names_a_script_by_its_label_and_says_which_group_it_belongs_to"),
        ("declare", "group", "a_named_group_is_a_palette_section_of_its_own_under_the_native_ones"),
        ("declare", "icon", "a_script_widget_draws_the_icon_and_text_it_said_and_a_widget_with_days_is_its_grid_alone"),
        ("declare", "every", "a_script_is_asked_at_the_pace_it_declared_and_again_at_once_after_it_ran_or_changed"),
        ("poll", "text", "a_script_widget_draws_the_icon_and_text_it_said_and_a_widget_with_days_is_its_grid_alone"),
        ("poll", "detail", "a_script_widget_draws_what_it_said_and_takes_a_row_of_its_own"),
        ("poll", "state", "a_script_quick_action_lights_from_its_own_state_and_runs_its_own_file"),
        ("poll", "label", "a_script_is_named_and_lit_by_what_it_last_said"),
        ("poll", "days", "a_script_widget_draws_the_icon_and_text_it_said_and_a_widget_with_days_is_its_grid_alone"),
    ];

    fn sources(dir: &Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).expect("a source directory").flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }

    #[test]
    fn every_key_the_guide_promises_has_a_test_that_watches_it_change_what_happens() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let guide = std::fs::read_to_string(root.join("docs/SCRIPTS.md")).expect("the scripts guide");
        let mut section = String::new();
        let mut documented: Vec<(String, String)> = Vec::new();
        for line in guide.lines() {
            if let Some(word) = line.strip_prefix("### `") {
                section = word.trim_end_matches('`').to_string();
            } else if line.starts_with("## ") {
                section.clear();
            } else if let Some(key) = line.strip_prefix("| `").and_then(|rest| rest.split('`').next()).filter(|_| !section.is_empty()) {
                documented.push((section.clone(), key.to_string()));
            }
        }
        let mut proven: Vec<(String, String)> = PROVEN.iter().map(|(s, k, _)| (s.to_string(), k.to_string())).collect();
        documented.sort();
        proven.sort();
        assert_eq!(documented, proven, "a key the guide promises is proven by a test that sees it do what the guide says, not by one that sees it stored (BUGS 225)");
        let mut code = String::new();
        sources(&root.join("crates"), &mut code);
        for (word, key, test) in PROVEN {
            assert!(code.contains(&format!("fn {test}()")), "{word} {key}: no test named {test}");
        }
    }

    #[tokio::test]
    async fn the_examples_in_the_guide_declare_themselves_the_way_the_guide_says_they_do() {
        let dir = scratch("guide");
        let examples = documented();
        assert_eq!(examples.len(), 3, "the guide still shows three worked examples");
        for (name, body) in &examples {
            placed(&dir, name, body).await;
        }
        let found = sample_in(&dir).await;
        let ids: Vec<&str> = found.items.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["commits", "disk-free", "stay-awake"], "every example in the guide is a script the shell can read");
        let commits = &found.items[0];
        assert_eq!(commits.kind, Kind::Widget);
        assert_eq!(commits.days.len(), 91, "the grid example says ninety-one days, today last, even where it finds no history");
        assert!(commits.day.is_some(), "and is dated the day it said them");
        let disk = &found.items[1];
        assert_eq!(disk.kind, Kind::Widget);
        assert_eq!(disk.label, "Disk");
        assert_eq!(disk.every, 300);
        assert!(!disk.icon.is_empty(), "the widget example shows an icon");
        let awake = &found.items[2];
        assert_eq!(awake.kind, Kind::Action);
        assert_eq!(awake.label, "Stay awake");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uxivil-scripts-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, body).expect("the script is written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("the script is runnable");
        path
    }

    async fn placed(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = write_script(dir, name, body);
        for _ in 0..200 {
            match tokio::process::Command::new(&path).arg("declare").output().await {
                Ok(out) if out.status.success() => return path,
                _ => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
        panic!("{} never became runnable", path.display());
    }

    const SLOW: &str = r#"#!/bin/sh
sleep 30
echo "kind = widget"
"#;

    #[tokio::test]
    async fn a_script_that_never_answers_is_stopped_rather_than_holding_the_others_up() {
        let dir = scratch("slow");
        write_script(&dir, "molasses", SLOW);
        let started = std::time::Instant::now();
        let got = tokio::time::timeout(PATIENCE * 3, sample_in(&dir)).await.expect("sampling comes back at all");
        assert!(got.items.is_empty(), "a script that would not answer declares nothing");
        assert!(started.elapsed() < PATIENCE * 2, "and it is given up on rather than waited out: {:?}", started.elapsed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    const LEAVES_A_CHILD: &str = r#"#!/bin/sh
case "$1" in
  declare)
    echo "kind = widget"
    ;;
  poll)
    sleep 60 &
    echo $! > "$0.child"
    sleep 60
    ;;
esac
"#;

    fn alive(pid: &str) -> bool {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| stat.rsplit(')').next().is_some_and(|rest| !rest.trim_start().starts_with('Z')))
    }

    #[tokio::test]
    async fn a_script_stopped_for_taking_too_long_takes_everything_it_started_with_it() {
        let dir = scratch("child");
        let path = placed(&dir, "spawner", LEAVES_A_CHILD).await;
        let found = sample_in(&dir).await;
        assert_eq!(found.items.len(), 1, "the script that hung is still listed, saying nothing");
        let child = std::fs::read_to_string(path.with_extension("child")).expect("the script started a child");
        let child = child.trim();
        for _ in 0..100 {
            if !alive(child) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(!alive(child), "what the script started is stopped with it, so the next run never overlaps the last");
        let _ = std::fs::remove_dir_all(&dir);
    }

    const WIDGET: &str = r#"#!/bin/sh
case "$1" in
  declare)
    echo "kind = widget"
    echo "label = Disk"
    echo "group = System"
    echo "every = 300"
    ;;
  poll)
    echo "text = 42G free"
    echo "detail = /"
    ;;
esac
"#;

    const ACTION: &str = r#"#!/bin/sh
case "$1" in
  declare)
    echo "kind = action"
    echo "label = Stay awake"
    ;;
  poll)
    test -f "$0.on" && echo "state = on"
    ;;
  run)
    if [ -f "$0.on" ]; then rm -f "$0.on"; else : > "$0.on"; fi
    ;;
esac
"#;

    #[tokio::test]
    async fn a_real_script_is_read_the_way_the_documented_example_writes_it() {
        let dir = scratch("read");
        placed(&dir, "disk-free", WIDGET).await;
        let action = placed(&dir, "stay-awake", ACTION).await;
        std::fs::write(dir.join("notes.txt"), "not a script\n").expect("a plain file");
        write_script(&dir, "no kind", "#!/bin/sh\necho 'label = Nope'\n");

        let found = sample_in(&dir).await;
        assert!(found.available);
        let ids: Vec<&str> = found.items.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["disk-free", "stay-awake"], "a file nobody can run, and a name with a space, are not scripts");

        let disk = &found.items[0];
        assert_eq!(disk.kind, Kind::Widget);
        assert_eq!(disk.label, "Disk");
        assert_eq!(disk.group, "System");
        assert_eq!(disk.every, 300);
        assert_eq!(disk.text, "42G free");
        assert_eq!(disk.detail, "/");

        let awake = &found.items[1];
        assert_eq!(awake.kind, Kind::Action);
        assert!(!awake.state, "nothing has been pressed yet");

        run(action.clone()).await;
        let after = sample_in(&dir).await;
        assert!(after.items[1].state, "a script that says it is on after being run reads as lit");
        run(action).await;
        assert!(!sample_in(&dir).await.items[1].state, "and off again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_script_that_fails_is_left_out_rather_than_shown_half_read() {
        let dir = scratch("fails");
        write_script(&dir, "broken", "#!/bin/sh\nexit 3\n");
        placed(&dir, "half", "#!/bin/sh\ncase \"$1\" in declare) echo 'kind = widget'; echo 'label = Half';; poll) exit 1;; esac\n").await;
        let found = sample_in(&dir).await;
        let ids: Vec<&str> = found.items.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["half"], "a script that cannot declare itself is not shown");
        assert_eq!(found.items[0].label, "Half");
        assert!(found.items[0].text.is_empty(), "a poll that fails leaves the widget with nothing to say, not with stale words");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_manifest_reads_as_key_and_value_and_ignores_what_it_cannot_read() {
        let text = "# a comment\nkind = widget\nlabel = Battery\ngroup = Power\nevery = 120\n\nnonsense\n";
        let s = declared("battery", Path::new("/tmp/battery"), text).expect("a declaration");
        assert_eq!(s.kind, Kind::Widget);
        assert_eq!(s.label, "Battery");
        assert_eq!(s.group, "Power");
        assert_eq!(s.every, 120);
        assert_eq!(s.id, "battery");
    }

    #[test]
    fn a_script_that_names_no_kind_is_not_a_script() {
        assert!(declared("x", Path::new("/tmp/x"), "label = No kind\n").is_none());
        assert!(declared("x", Path::new("/tmp/x"), "kind = sideways\n").is_none());
        assert!(declared("x", Path::new("/tmp/x"), "").is_none());
    }

    #[test]
    fn what_a_script_leaves_out_falls_back_to_something_it_can_be_drawn_with() {
        let s = declared("my-thing", Path::new("/tmp/my-thing"), "kind = action\n").expect("a declaration");
        assert_eq!(s.label, "my-thing", "a script with no label is named after its file");
        assert_eq!(s.group, "", "and with no group it joins the native ones");
        assert_eq!(s.every, DEFAULT_EVERY);
        assert!(s.icon.is_empty());
    }

    #[test]
    fn a_poll_beat_is_never_faster_than_the_floor() {
        let quick = declared("x", Path::new("/tmp/x"), "kind = widget\nevery = 0\n").expect("a declaration");
        assert_eq!(quick.every, MIN_EVERY, "a script cannot ask to be run as fast as the machine can");
        let junk = declared("x", Path::new("/tmp/x"), "kind = widget\nevery = soon\n").expect("a declaration");
        assert_eq!(junk.every, DEFAULT_EVERY);
    }

    #[test]
    fn a_sample_fills_only_what_it_says_and_an_on_state_is_spelled_out() {
        let base = declared("x", Path::new("/tmp/x"), "kind = widget\nlabel = Was\n").expect("a declaration");
        let s = sampled(base.clone(), "text = 5 h left\ndetail = weekly 18%\nstate = on\nlabel = Now\n");
        assert_eq!((s.text.as_str(), s.detail.as_str(), s.state), ("5 h left", "weekly 18%", true));
        assert_eq!(s.label, "Now", "a poll may rename what it draws");
        let quiet = sampled(base, "");
        assert_eq!((quiet.text.as_str(), quiet.detail.as_str(), quiet.state), ("", "", false));
        assert_eq!(quiet.label, "Was", "and a poll that says nothing changes nothing");
    }

    #[test]
    fn a_day_series_reads_oldest_first_keeps_the_newest_year_and_is_dated_the_day_it_was_said() {
        let base = declared("x", Path::new("/tmp/x"), "kind = widget\n").expect("a declaration");
        let s = sampled(base.clone(), "days = 0 3, 12 x 5\n");
        assert_eq!(s.days, vec![0, 3, 12, 0, 5], "what is not a count counts as nothing rather than shifting the days after it");
        let long: Vec<String> = (0..MAX_DAYS + 30).map(|i| i.to_string()).collect();
        let s = sampled(base.clone(), &format!("days = {}\n", long.join(" ")));
        assert_eq!(s.days.len(), MAX_DAYS);
        assert_eq!(s.days.last().copied(), Some((MAX_DAYS + 29) as u32), "the newest days are the ones kept");
        let today = crate::clock::local_day(crate::clock::now_unix(), &crate::clock::east());
        assert_eq!(dated(s).day, Some(today), "the last day is the day the script said it");
        let none = dated(sampled(base, "text = 3\n"));
        assert!(none.days.is_empty());
        assert_eq!(none.day, None, "a script that says no days has no day to be dated by");
    }

    const COUNTED: &str = r#"#!/bin/sh
echo "$1" >> "$0.asked"
case "$1" in
  declare)
    echo "kind = action"
    echo "every = 60"
    ;;
  poll)
    test -f "$0.on" && echo "state = on"
    ;;
  run)
    : > "$0.on"
    ;;
esac
"#;

    fn asked(path: &Path) -> Vec<String> {
        let log = std::fs::read_to_string(path.with_extension("asked")).unwrap_or_default();
        log.lines().map(str::to_string).collect()
    }

    #[tokio::test]
    async fn a_script_is_asked_at_the_pace_it_declared_and_again_at_once_after_it_ran_or_changed() {
        let dir = scratch("pace");
        let path = placed(&dir, "counted", COUNTED).await;
        let _ = std::fs::remove_file(path.with_extension("asked"));
        let book = Mutex::new(Book::default());
        for _ in 0..3 {
            sample_due(&dir, &book).await;
        }
        assert_eq!(asked(&path), ["declare", "poll"], "three beats inside its minute ask it once");

        open(&book).held.get_mut(&path).expect("held").next = Instant::now();
        sample_due(&dir, &book).await;
        assert_eq!(asked(&path), ["declare", "poll", "poll"], "once its minute is up it is polled, not declared again");

        run(path.clone()).await;
        open(&book).ran(&path);
        let after = sample_due(&dir, &book).await;
        assert!(after.items[0].state, "a script that was just run is asked again at once, so its tile lights");
        assert_eq!(asked(&path)[3..], ["run", "poll"]);
        sample_due(&dir, &book).await;
        assert_eq!(asked(&path).len(), 5, "and then it is back on its own pace");

        placed(&dir, "counted", &format!("{COUNTED}# edited\n")).await;
        let _ = std::fs::remove_file(path.with_extension("asked"));
        sample_due(&dir, &book).await;
        assert_eq!(asked(&path), ["declare", "poll"], "a script whose file changed declares itself again");

        std::fs::remove_file(&path).expect("the script is removed");
        assert!(sample_due(&dir, &book).await.items.is_empty(), "and one that is gone is forgotten");
        assert!(open(&book).held.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_a_runnable_file_with_a_plain_name_is_a_script() {
        let dir = std::env::temp_dir().join(format!("uxivil-scripts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        assert!(listed(&dir).is_empty(), "an empty directory holds no scripts");
        let write = |name: &str, mode: u32| {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join(name);
            std::fs::write(&p, "#!/bin/sh\n").expect("write");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).expect("chmod");
        };
        write("beta", 0o755);
        write("alpha", 0o755);
        write("not-executable", 0o644);
        write("bad name", 0o755);
        write(&"x".repeat(MAX_ID + 1), 0o755);
        let ids: Vec<String> = listed(&dir).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec!["alpha".to_string(), "beta".to_string()], "sorted, and nothing that cannot be named or run");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
