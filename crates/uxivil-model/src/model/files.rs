use std::path::PathBuf;

use uxivil_core::files as fs;

use super::*;

#[derive(Debug, Clone)]
pub struct Files {
    pub fs: fs::Files,
    pub stack: Vec<PathBuf>,
    pub query: String,
    pub view: Switch<u64>,
    pub prev: Vec<(&'static str, Vec<fs::Entry>)>,
    pub hover: Option<usize>,
    pub selected: Option<PathBuf>,
    pub(super) gen: u64,
    pub(super) dir: f32,
}

impl Files {
    pub(super) fn new(a: f32) -> Self {
        Self {
            fs: fs::Files::default(),
            stack: Vec::new(),
            query: String::new(),
            view: Switch::new(0, dur(a, VIEW_MS)),
            prev: Vec::new(),
            hover: None,
            selected: None,
            gen: 0,
            dir: 1.0,
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.view.rescale(dur(a, VIEW_MS));
    }

    pub fn at_root(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn here(&self) -> Option<&PathBuf> {
        self.stack.last()
    }

    pub fn direction(&self) -> f32 {
        self.dir
    }
}

pub fn crumb_label(path: &std::path::Path, home: &std::path::Path) -> String {
    if path == home {
        return "~".to_string();
    }
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned())
}

impl Model {
    pub(super) fn files_entered(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.files.stack.clear();
        self.files.query.clear();
        self.files.hover = None;
        self.files.selected = None;
        self.files.prev.clear();
        self.paging.list.reset();
        self.files_reload(1.0, now, fx);
        self.files.view.snap(self.files.gen);
        fx.push(Effect::Focus(Field::Files));
    }

    fn files_remember(&mut self) {
        self.files.prev = self.files_sections().into_iter().map(|(label, hits)| (label, hits.into_iter().cloned().collect())).collect();
    }

    fn files_reload(&mut self, dir: f32, now: Instant, fx: &mut Vec<Effect>) {
        self.files.gen = self.files.gen.wrapping_add(1);
        self.files.dir = dir;
        self.files.query.clear();
        self.files.hover = None;
        self.files.selected = None;
        self.paging.list.reset();
        self.files.view.go(self.files.gen, now);
        fx.push(Effect::Run(Action::FilesCd(self.files.gen, self.files.here().cloned())));
    }

    pub(super) fn files_want_root(&mut self, fx: &mut Vec<Effect>) {
        if !self.files.at_root() || !self.files.fs.recent.is_empty() || !self.files.fs.downloads.is_empty() {
            return;
        }
        self.files.gen = self.files.gen.wrapping_add(1);
        fx.push(Effect::Run(Action::FilesCd(self.files.gen, None)));
    }

    pub(super) fn files_sample(&mut self, sample: fs::Files) {
        if sample.gen == self.files.gen {
            self.files.fs = sample;
        }
    }

    pub(super) fn files_enter(&mut self, path: PathBuf, now: Instant, fx: &mut Vec<Effect>) {
        self.files_remember();
        self.files.stack.push(path);
        self.files_reload(1.0, now, fx);
    }

    pub(super) fn files_crumb(&mut self, keep: usize, now: Instant, fx: &mut Vec<Effect>) {
        if keep >= self.files.stack.len() {
            return;
        }
        self.files_remember();
        self.files.stack.truncate(keep);
        self.files_reload(-1.0, now, fx);
    }

    pub(super) fn files_back(&mut self, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if !self.nav.showing(Page::Files) || self.files.at_root() {
            return false;
        }
        self.files_remember();
        self.files.stack.pop();
        self.files_reload(-1.0, now, fx);
        true
    }

    pub(super) fn files_open(&mut self, path: PathBuf, now: Instant, fx: &mut Vec<Effect>) {
        self.files.selected = None;
        fx.push(Effect::Run(Action::Open(path)));
        self.dismiss(now, fx);
    }

    pub(super) fn files_reveal(&mut self, path: PathBuf, now: Instant, fx: &mut Vec<Effect>) {
        let Some(parent) = path.parent().map(|p| p.to_path_buf()) else {
            self.files.selected = None;
            return;
        };
        self.files_open(parent, now, fx);
    }

    pub(super) fn files_copy(&mut self, path: PathBuf, now: Instant, fx: &mut Vec<Effect>) {
        self.files.selected = None;
        fx.push(Effect::Run(Action::Copy(path.to_string_lossy().into_owned())));
        self.toast("Path copied", now, fx);
    }

    pub(super) fn files_query(&mut self, q: String, now: Instant) {
        self.island.touch(now);
        self.files.query = q;
        self.files.hover = None;
        self.paging.list.reset();
    }

    pub(super) fn files_typed(&mut self, t: String, now: Instant, fx: &mut Vec<Effect>) {
        if self.nav.showing(Page::Files) && self.files.query.is_empty() && !t.chars().any(char::is_control) {
            self.handle(Msg::FilesQuery(t), now, fx);
            self.run.focus_want = Some(Field::Files);
        }
    }

    pub(super) fn files_hover(&mut self, row: usize, over: bool) {
        self.files.hover = hover(self.files.hover, row, over);
    }

    pub(super) fn files_select(&mut self, path: PathBuf, now: Instant) {
        self.island.touch(now);
        self.files.selected = if self.files.selected.as_deref() == Some(path.as_path()) { None } else { Some(path) };
    }

    pub fn files_is_dir(&self, path: &std::path::Path) -> bool {
        let f = &self.files.fs;
        [&f.entries, &f.recent, &f.downloads, &f.places].into_iter().flatten().any(|e| e.dir && e.path == path)
    }

    pub(super) fn files_press(&mut self, path: PathBuf, now: Instant, fx: &mut Vec<Effect>) {
        match self.files_is_dir(&path) {
            true => self.files_enter(path, now, fx),
            false => self.files_select(path, now),
        }
    }

    pub(super) fn files_move(&mut self, d: i32, now: Instant) {
        if !self.nav.showing(Page::Files) {
            return;
        }
        self.island.touch(now);
        let n = self.files_rows().len();
        if n == 0 {
            return;
        }
        let at = match self.files.hover {
            Some(row) => row as i32 + d,
            None if d < 0 => -1,
            None => 0,
        };
        let row = at.rem_euclid(n as i32) as usize;
        self.files.hover = Some(row);
        let cols = self.cols(Page::Files);
        self.paging.list.show(row / cols, n.div_ceil(cols));
    }

    pub(super) fn files_press_hovered(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(path) = self.files.hover.and_then(|row| self.files_rows().get(row).map(|e| e.path.clone())) else { return };
        self.files_press(path, now, fx);
    }
}

impl Model {
    pub fn files_open_label(&self, kind: fs::Kind) -> String {
        let role = match kind {
            fs::Kind::Image => Some(Role::Image),
            fs::Kind::Video => Some(Role::Video),
            fs::Kind::Audio => Some(Role::Audio),
            fs::Kind::Text => Some(Role::Text),
            fs::Kind::Pdf => Some(Role::Pdf),
            _ => None,
        };
        match role.and_then(|r| self.default_chosen(r)).and_then(|id| self.app_named(&id)) {
            Some(name) => format!("Open with {name}"),
            None => "Open".to_string(),
        }
    }

    pub fn files_crumbs(&self) -> Vec<(String, usize)> {
        let home = fs::home();
        let mut out = vec![("Files".to_string(), 0)];
        for (i, p) in self.files.stack.iter().enumerate() {
            out.push((crumb_label(p, &home), i + 1));
        }
        out
    }

    pub fn files_filter<'a>(&self, list: &'a [fs::Entry]) -> Vec<&'a fs::Entry> {
        let q = self.files.query.trim();
        let dots = q.starts_with('.');
        let mut hits: Vec<(u32, &'a fs::Entry)> =
            list.iter().filter(|e| dots || !e.hidden).filter_map(|e| uxivil_core::fuzzy::score(&e.name, "", q, true).map(|s| (s, e))).collect();
        if !q.is_empty() {
            hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        }
        hits.into_iter().map(|(_, e)| e).collect()
    }

    pub fn files_sections(&self) -> Vec<(&'static str, Vec<&fs::Entry>)> {
        if !self.files.at_root() {
            return vec![("", self.files_filter(&self.files.fs.entries))];
        }
        let f = &self.files.fs;
        [("Recent", &f.recent), ("Downloads", &f.downloads), ("Places", &f.places)]
            .into_iter()
            .map(|(label, list)| (label, self.files_filter(list)))
            .filter(|(_, hits)| !hits.is_empty())
            .collect()
    }

    pub fn files_rows(&self) -> Vec<&fs::Entry> {
        self.files_sections().into_iter().flat_map(|(_, hits)| hits).collect()
    }

    pub fn files_empty(&self) -> bool {
        self.files_rows().is_empty()
    }
}
