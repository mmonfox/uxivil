use std::collections::HashMap;
use std::path::PathBuf;

use uxivil_core::calc;
use uxivil_core::files as fs;

use super::*;

pub const FILE_HITS: usize = 3;
pub const FILE_QUERY_MIN: usize = 3;
pub const WINDOW_HITS: usize = 3;
pub const WINDOW_QUERY_MIN: usize = 2;
pub const RUN_PREFIX: char = '>';
pub const DIR_PREFIX: char = '/';
pub const PAGE_PREFIX: char = ':';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quick {
    Run(String),
    Dir(PathBuf),
    Open(Page),
}

impl Quick {
    pub fn label(&self) -> String {
        match self {
            Quick::Run(line) => format!("Run in terminal: {line}"),
            Quick::Dir(path) => format!("Open {}", path.display()),
            Quick::Open(page) => format!("Open {}", page.label()),
        }
    }
}

pub fn quick_of(query: &str, exists: impl Fn(&std::path::Path) -> bool) -> Option<Quick> {
    let mut chars = query.chars();
    let lead = chars.next()?;
    let rest = chars.as_str().trim();
    if rest.is_empty() {
        return None;
    }
    match lead {
        RUN_PREFIX => Some(Quick::Run(rest.to_string())),
        DIR_PREFIX => {
            let path = PathBuf::from(query.trim());
            exists(&path).then_some(Quick::Dir(path))
        }
        PAGE_PREFIX => Page::parse(&rest.to_lowercase()).map(Quick::Open),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct Launcher {
    pub search: Anim,
    pub page: Switch<usize>,
    pub dot: Chase,
    pub apps: Vec<apps::App>,
    pub recent: Vec<String>,
    pub query: String,
    pub sel: usize,
    pub focus: bool,
    pub answer: Option<String>,
    pub quick: Option<Quick>,
    pub files: Vec<fs::Entry>,
    pub windows: Vec<hyprland::Window>,
    pub windows_seen: Vec<hyprland::Window>,
    pub expr_seen: String,
    pub answer_seen: String,
    pub quick_seen: String,
    pub files_seen: Vec<fs::Entry>,
    pub cells: Cells,
    pub(super) hits: Vec<usize>,
    pub(super) hits_seen: Vec<usize>,
}

pub const CELL_TAU: f32 = 0.05;

#[derive(Debug, Clone)]
struct Slot {
    app: usize,
    x: Chase,
    y: Chase,
    to: (f32, f32),
}

#[derive(Debug, Clone)]
pub struct Cells {
    seen: HashMap<String, Slot>,
    page: usize,
    tau: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppCell<'a> {
    pub app: &'a apps::App,
    pub slot: Option<usize>,
    pub x: f32,
    pub y: f32,
    pub k: f32,
    pub selected: bool,
}

impl Cells {
    fn new(a: f32) -> Self {
        Self { seen: HashMap::new(), page: 0, tau: tau(a, CELL_TAU) }
    }

    fn rescale(&mut self, a: f32) {
        self.tau = tau(a, CELL_TAU);
        for s in self.seen.values_mut() {
            s.x.set_tau(self.tau);
            s.y.set_tau(self.tau);
        }
    }

    pub(super) fn step(&mut self, dt: f32) {
        for s in self.seen.values_mut() {
            s.x.step(s.to.0, dt);
            s.y.step(s.to.1, dt);
        }
    }

    pub fn moving(&self) -> bool {
        self.seen.values().any(|s| s.x.moving(s.to.0) || s.y.moving(s.to.1))
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    pub fn at(&self, id: &str) -> Option<(f32, f32)> {
        self.seen.get(id).map(|s| (s.x.get(), s.y.get()))
    }
}

pub fn cell_key(id: &str) -> Key {
    Key::AppCell(id_hash(id))
}

pub fn window_key(address: &str) -> Key {
    Key::AppsWindow(id_hash(address))
}

pub fn file_key(path: &std::path::Path) -> Key {
    Key::AppsFile(id_hash(&path.to_string_lossy()))
}

fn sync_rows<T: Clone>(presences: &mut Presences, seen: &mut Vec<T>, current: &[T], same: impl Fn(&T, &T) -> bool, key: impl Fn(&T) -> Key, arriving: bool, now: Instant) {
    for item in current {
        match seen.iter_mut().find(|x| same(x, item)) {
            Some(slot) => *slot = item.clone(),
            None => seen.push(item.clone()),
        }
        if arriving {
            presences.arrive(key(item));
        } else {
            presences.set(key(item), true, now);
        }
    }
    seen.retain(|x| {
        if current.iter().any(|c| same(c, x)) {
            return true;
        }
        let k = key(x);
        if arriving {
            presences.forget(k);
            false
        } else {
            presences.set(k, false, now);
            presences.shown(k)
        }
    });
}

impl Launcher {
    pub(super) fn new(a: f32, recent: Vec<String>) -> Self {
        Self {
            search: Anim::new(dur(a, 180), dur(a, 160)),
            page: Switch::new(0, dur(a, VIEW_MS)),
            dot: Chase::new(0.0, tau(a, 0.06)),
            apps: Vec::new(),
            recent,
            query: String::new(),
            sel: 0,
            focus: false,
            answer: None,
            quick: None,
            files: Vec::new(),
            windows: Vec::new(),
            windows_seen: Vec::new(),
            expr_seen: String::new(),
            answer_seen: String::new(),
            quick_seen: String::new(),
            files_seen: Vec::new(),
            cells: Cells::new(a),
            hits: Vec::new(),
            hits_seen: Vec::new(),
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.search.rescale(dur(a, 180), dur(a, 160));
        self.page.rescale(dur(a, VIEW_MS));
        self.dot.set_tau(tau(a, 0.06));
        self.cells.rescale(a);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    App(String),
    Window(String),
    File(std::path::PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Windows,
    Apps,
    Files,
}

impl Model {
    pub(super) fn apps_loaded(&mut self, list: Vec<apps::App>) {
        self.launcher.apps = list;
        self.refresh_hits();
    }

    pub(super) fn apps_query(&mut self, q: String, now: Instant) {
        self.launcher.focus = !q.is_empty();
        self.island.touch(now);
        self.launcher.search.set(!q.is_empty(), now);
        self.launcher.query = q;
        self.refresh_hits();
        self.launcher.sel = 0;
        self.launcher.page.go(0, now);
    }

    pub(super) fn apps_typed(&mut self, t: String, now: Instant, fx: &mut Vec<Effect>) {
        if self.nav.showing(Page::Apps) && self.launcher.query.is_empty() && !t.chars().any(char::is_control) {
            self.handle(Msg::AppsQuery(t), now, fx);
            self.run.focus_want = Some(Field::Search);
        }
    }

    pub(super) fn apps_move(&mut self, step: Step, now: Instant) {
        if !self.nav.showing(Page::Apps) {
            return;
        }
        self.launcher.focus = true;
        self.island.touch(now);
        let n = self.launcher_rows() as i32;
        if n == 0 {
            return;
        }
        let part = self.part_of(self.launcher.sel);
        let d = step.by(self.part_cols(part));
        let next = self.launcher.sel as i32 + d;
        let (start, len) = self.launcher_part(part);
        let (start, end) = (start as i32, (start + len) as i32);
        self.launcher.sel = match (start..end).contains(&next) {
            false if d > 0 && end < n => end as usize,
            false if d < 0 && start > 0 => (start - 1) as usize,
            _ => next.rem_euclid(n) as usize,
        };
        if let Some(a) = self.launcher_app_sel() {
            self.launcher.page.go(a / APPS_PER_PAGE, now);
        }
    }

    pub(super) fn apps_page_by(&mut self, d: i32, now: Instant) {
        if !self.nav.showing(Page::Apps) {
            return;
        }
        let last = self.app_pages() as i32 - 1;
        self.launcher.page.nudge(|p| (p as i32 + d).clamp(0, last) as usize, now);
    }

    pub(super) fn apps_page_to(&mut self, i: usize, now: Instant) {
        if !self.nav.showing(Page::Apps) {
            return;
        }
        let last = self.app_pages().saturating_sub(1);
        self.launcher.page.nudge(|_| i.min(last), now);
    }

    pub(super) fn apps_launch_selected(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if let Some(quick) = self.launcher.quick.clone() {
            self.apps_quick(quick, now, fx);
            return;
        }
        if let Some(answer) = self.launcher.answer.clone() {
            fx.push(Effect::Run(Action::Copy(answer)));
            self.dismiss(now, fx);
            return;
        }
        match self.launcher_row() {
            Some(Row::Window(address)) => self.window_focus(address, now, fx),
            Some(Row::File(path)) => self.files_open(path, now, fx),
            Some(Row::App(id)) => self.handle(Msg::AppsLaunch(id), now, fx),
            None => {}
        }
    }

    fn apps_quick(&mut self, quick: Quick, now: Instant, fx: &mut Vec<Effect>) {
        match quick {
            Quick::Run(line) => {
                fx.push(Effect::Run(Action::RunTerminal(line)));
                self.dismiss(now, fx);
            }
            Quick::Dir(path) => {
                self.show(Page::Files, now, fx);
                self.files_enter(path, now, fx);
            }
            Quick::Open(page) => self.show(page, now, fx),
        }
    }

    pub(super) fn apps_extras(&mut self) {
        self.launcher.quick = quick_of(&self.launcher.query, |p| p.exists());
        self.launcher.answer = if self.launcher.quick.is_some() { None } else { calc::answer(&self.launcher.query) };
        let quiet = self.launcher.quick.is_some() || self.launcher.answer.is_some();
        self.launcher.files = if quiet { Vec::new() } else { self.launcher_files() };
        self.launcher.windows = if quiet { Vec::new() } else { self.launcher_windows() };
        if let Some(value) = &self.launcher.answer {
            self.launcher.expr_seen = self.launcher.query.trim().to_string();
            self.launcher.answer_seen = value.clone();
        }
        if let Some(quick) = &self.launcher.quick {
            self.launcher.quick_seen = quick.label();
        }
    }

    fn launcher_windows(&self) -> Vec<hyprland::Window> {
        let query = self.launcher.query.trim();
        if query.chars().count() < WINDOW_QUERY_MIN {
            return Vec::new();
        }
        let here = self.ws.active;
        let mut scored: Vec<(u32, bool, &hyprland::Window)> = Vec::new();
        for w in &self.ws.windows {
            if let Some(s) = uxivil_core::fuzzy::score(&w.title, &w.class, query, false) {
                scored.push((s, w.workspace_id != here, w));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then_with(|| a.2.title.to_lowercase().cmp(&b.2.title.to_lowercase())));
        scored.into_iter().take(WINDOW_HITS).map(|(_, _, w)| w.clone()).collect()
    }

    pub(super) fn window_focus(&mut self, address: String, now: Instant, fx: &mut Vec<Effect>) {
        fx.push(Effect::Run(Action::FocusWindow(address)));
        self.dismiss(now, fx);
    }

    fn launcher_files(&self) -> Vec<fs::Entry> {
        let query = self.launcher.query.trim();
        if query.chars().count() < FILE_QUERY_MIN {
            return Vec::new();
        }
        let mut scored: Vec<(u32, &fs::Entry)> = Vec::new();
        for e in self.files.fs.recent.iter().chain(&self.files.fs.downloads) {
            if scored.iter().any(|(_, kept)| kept.path == e.path) {
                continue;
            }
            if let Some(s) = uxivil_core::fuzzy::score(&e.name, "", query, false) {
                scored.push((s, e));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
        scored.into_iter().take(FILE_HITS).map(|(_, e)| e.clone()).collect()
    }

    pub(super) fn apps_launch(&mut self, id: String, now: Instant, fx: &mut Vec<Effect>) {
        let Some(app) = self.launcher.apps.iter().find(|a| a.id == id).cloned() else { return };
        fx.push(Effect::Run(Action::Launch(app)));
        self.refresh_hits();
        self.dismiss(now, fx);
    }

    pub(super) fn hover_app(&mut self, slot: usize, over: bool) {
        self.hover.pointer_cell = hover(self.hover.pointer_cell, (self.launcher.page.get(), slot), over);
        if !self.launcher.page.active() || self.paging.drag.is_some() {
            self.light_pointed();
        }
    }

    fn light_pointed(&mut self) {
        self.hover.slot = self.pointed_slot();
        self.hover.slot_page = self.launcher.page.get();
    }

    fn pointed_slot(&self) -> Option<usize> {
        self.hover.pointer_cell.filter(|(page, _)| *page == self.launcher.page.get()).map(|(_, slot)| slot)
    }

    pub(super) fn apps_page_step(&mut self, now: Instant) {
        let flipping = self.launcher.page.active();
        self.launcher.page.step(now);
        if flipping && !self.launcher.page.active() {
            self.light_pointed();
        }
    }
}

impl Model {
    pub fn dragging_pages(&self) -> bool {
        self.paging.drag.is_some()
    }

    pub fn apps_shown(&self) -> usize {
        match self.launcher.page.prev() {
            Some(prev) if self.launcher.page.progress() < 0.5 => prev,
            _ => self.launcher.page.get(),
        }
    }

    pub fn app_hits(&self) -> Vec<&apps::App> {
        self.launcher.hits.iter().filter_map(|i| self.launcher.apps.get(*i)).collect()
    }

    pub fn app_cells(&self) -> Vec<&apps::App> {
        self.launcher.hits_seen.iter().filter_map(|i| self.launcher.apps.get(*i)).collect()
    }

    fn page_slots(&self) -> Vec<usize> {
        let first = self.launcher.page.get() * APPS_PER_PAGE;
        self.launcher.hits_seen.iter().skip(first).take(APPS_PER_PAGE).copied().collect()
    }

    pub(super) fn sync_grid(&mut self, arriving: bool, now: Instant) {
        if !self.presences.shown(Key::AppsGrid) {
            for id in self.launcher.cells.seen.keys() {
                self.presences.forget(cell_key(id));
            }
            self.launcher.cells.seen.clear();
            for r in 0..APPS_ROWS {
                self.presences.forget(Key::AppsRow(r));
            }
            return;
        }
        let page = self.launcher.page.get();
        let snap = arriving || self.launcher.cells.page != page;
        self.launcher.cells.page = page;
        let rows = self.app_grid_rows();
        for r in 0..APPS_ROWS {
            match (snap, r < rows) {
                (true, true) => self.presences.arrive(Key::AppsRow(r)),
                (true, false) => self.presences.forget(Key::AppsRow(r)),
                (false, present) => self.presences.set(Key::AppsRow(r), present, now),
            }
        }
        let here: Vec<(String, usize)> = self.page_slots().iter().filter_map(|i| self.launcher.apps.get(*i).map(|a| (a.id.clone(), *i))).collect();
        let tau = self.launcher.cells.tau;
        for (slot, (id, app)) in here.iter().enumerate() {
            let to = ((slot % APPS_COLS) as f32, (slot / APPS_COLS) as f32);
            match self.launcher.cells.seen.get_mut(id) {
                Some(s) => {
                    s.app = *app;
                    s.to = to;
                    if snap {
                        s.x.snap(to.0);
                        s.y.snap(to.1);
                    }
                }
                None => {
                    self.launcher.cells.seen.insert(id.clone(), Slot { app: *app, x: Chase::new(to.0, tau), y: Chase::new(to.1, tau), to });
                }
            }
            if snap {
                self.presences.arrive(cell_key(id));
            } else {
                self.presences.set(cell_key(id), true, now);
            }
        }
        let known: Vec<String> = self.launcher.cells.seen.keys().cloned().collect();
        for id in known {
            if here.iter().any(|(kept, _)| *kept == id) {
                continue;
            }
            let key = cell_key(&id);
            if snap {
                self.presences.forget(key);
                self.launcher.cells.seen.remove(&id);
                continue;
            }
            self.presences.set(key, false, now);
            if !self.presences.shown(key) {
                self.launcher.cells.seen.remove(&id);
            }
        }
    }

    pub(super) fn sync_windows(&mut self, arriving: bool, now: Instant) {
        if !self.presences.shown(Key::AppsWindows) {
            for w in self.launcher.windows_seen.drain(..) {
                self.presences.forget(window_key(&w.address));
            }
            return;
        }
        sync_rows(&mut self.presences, &mut self.launcher.windows_seen, &self.launcher.windows, |a, b| a.address == b.address, |w| window_key(&w.address), arriving, now);
    }

    pub(super) fn sync_files(&mut self, arriving: bool, now: Instant) {
        if !self.presences.shown(Key::AppsFiles) {
            for e in self.launcher.files_seen.drain(..) {
                self.presences.forget(file_key(&e.path));
            }
            return;
        }
        sync_rows(&mut self.presences, &mut self.launcher.files_seen, &self.launcher.files, |a, b| a.path == b.path, |e| file_key(&e.path), arriving, now);
    }

    pub fn window_row_sel(&self, address: &str) -> bool {
        self.launcher.focus && self.launcher_window_sel().is_some_and(|i| self.launcher.windows.get(i).is_some_and(|w| w.address == address))
    }

    pub fn file_row_sel(&self, path: &std::path::Path) -> bool {
        self.launcher.focus && self.launcher_file_sel().is_some_and(|i| self.launcher.files.get(i).is_some_and(|e| e.path == path))
    }

    pub fn animated_cells(&self) -> Vec<AppCell<'_>> {
        let first = self.launcher.page.get() * APPS_PER_PAGE;
        let here = self.page_slots();
        let mut staying: Vec<(&str, AppCell<'_>)> = Vec::new();
        for (slot, i) in here.iter().enumerate() {
            let Some(app) = self.launcher.apps.get(*i) else { continue };
            let Some((x, y)) = self.launcher.cells.at(&app.id) else { continue };
            let selected = self.launcher.focus && self.launcher_app_sel() == Some(first + slot);
            staying.push((&app.id, AppCell { app, slot: Some(slot), x, y, k: self.presences.k(cell_key(&app.id)), selected }));
        }
        let mut leaving: Vec<&String> = self.launcher.cells.seen.keys().filter(|id| !staying.iter().any(|(kept, _)| *kept == id.as_str())).collect();
        leaving.sort();
        let mut out: Vec<AppCell<'_>> = Vec::new();
        for id in leaving {
            let Some((x, y)) = self.launcher.cells.at(id) else { continue };
            let Some(app) = self.launcher.cells.seen.get(id).and_then(|s| self.launcher.apps.get(s.app)) else { continue };
            out.push(AppCell { app, slot: None, x, y, k: self.presences.k(cell_key(id)), selected: false });
        }
        out.extend(staying.into_iter().map(|(_, c)| c));
        out
    }

    pub fn cell_count(&self) -> usize {
        self.launcher.hits_seen.len()
    }

    pub fn hit_count(&self) -> usize {
        self.launcher.hits.len()
    }

    pub fn page_rows(&self, page: usize) -> usize {
        self.launcher.hits_seen.len().saturating_sub(page * APPS_PER_PAGE).min(APPS_PER_PAGE).div_ceil(APPS_COLS)
    }

    pub fn lit_slot(&self) -> Option<usize> {
        self.hover.slot.filter(|_| !self.dragging_pages())
    }

    pub fn lit_slot_on(&self, page: usize) -> Option<usize> {
        let slot = self.lit_slot()?;
        if !self.settings.cfg.at_bottom() {
            return Some(slot);
        }
        let row = (slot / APPS_COLS + self.page_rows(page)).checked_sub(self.page_rows(self.hover.slot_page))?;
        Some(row * APPS_COLS + slot % APPS_COLS)
    }

    pub fn lit_rows(&self) -> usize {
        self.page_rows(self.hover.slot_page)
    }

    pub fn app_pages(&self) -> usize {
        self.launcher.hits.len().div_ceil(APPS_PER_PAGE).max(1)
    }

    pub(super) fn app_grid_rows(&self) -> usize {
        self.page_slots().len().div_ceil(APPS_COLS)
    }

    pub fn app_grid_h(&self) -> f32 {
        (0..APPS_ROWS).map(|r| self.presences.k(Key::AppsRow(r))).sum()
    }

    pub fn launcher_row(&self) -> Option<Row> {
        if let Some(w) = self.launcher_window_sel().and_then(|w| self.launcher.windows.get(w)) {
            return Some(Row::Window(w.address.clone()));
        }
        if let Some(e) = self.launcher_file_sel().and_then(|f| self.launcher.files.get(f)) {
            return Some(Row::File(e.path.clone()));
        }
        self.launcher_app_sel().and_then(|i| self.app_hits().get(i).map(|a| Row::App(a.id.clone())))
    }

    pub(super) fn launcher_keep(&mut self, held: Option<Row>) {
        let rows = self.launcher_rows();
        let found = held.and_then(|r| self.launcher_index_of(&r));
        self.launcher.sel = found.unwrap_or(self.launcher.sel).min(rows.saturating_sub(1));
    }

    fn launcher_index_of(&self, row: &Row) -> Option<usize> {
        let (part, at) = match row {
            Row::App(id) => (Part::Apps, self.app_hits().iter().position(|a| a.id == *id)),
            Row::Window(address) => (Part::Windows, self.launcher.windows.iter().position(|w| w.address == *address)),
            Row::File(path) => (Part::Files, self.launcher.files.iter().position(|e| e.path == *path)),
        };
        at.map(|i| self.launcher_part(part).0 + i)
    }

    fn launcher_parts(&self) -> [(Part, usize); 3] {
        [(Part::Windows, self.launcher.windows.len()), (Part::Apps, self.launcher.hits.len()), (Part::Files, self.launcher.files.len())]
    }

    fn launcher_part(&self, p: Part) -> (usize, usize) {
        let mut start = 0;
        for (q, n) in self.launcher_parts() {
            if q == p {
                return (start, n);
            }
            start += n;
        }
        (start, 0)
    }

    fn part_cols(&self, p: Part) -> usize {
        match p {
            Part::Apps => self.cols(Page::Apps),
            Part::Windows | Part::Files => 1,
        }
    }

    fn part_of(&self, i: usize) -> Part {
        self.launcher_parts().into_iter().map(|(p, _)| p).find(|p| self.sel_at(*p, i).is_some()).unwrap_or(Part::Apps)
    }

    fn sel_at(&self, p: Part, i: usize) -> Option<usize> {
        let (start, n) = self.launcher_part(p);
        i.checked_sub(start).filter(|k| *k < n)
    }

    pub fn launcher_app_sel(&self) -> Option<usize> {
        self.sel_at(Part::Apps, self.launcher.sel)
    }

    pub fn launcher_rows(&self) -> usize {
        self.launcher.hits.len() + self.launcher.windows.len() + self.launcher.files.len()
    }

    pub fn launcher_window_sel(&self) -> Option<usize> {
        self.sel_at(Part::Windows, self.launcher.sel)
    }

    pub fn launcher_file_sel(&self) -> Option<usize> {
        self.sel_at(Part::Files, self.launcher.sel)
    }

    pub fn launcher_quiet(&self) -> bool {
        self.launcher.quick.is_some() || self.launcher.answer.is_some()
    }
}
