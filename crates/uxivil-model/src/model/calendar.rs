use super::*;
use uxivil_core::events::Repeat;

pub use caldav::{Field as AccountField, Provider};

#[derive(Debug, Clone)]
pub struct Calendar {
    pub sources: Vec<calendars::Source>,
    pub remote: caldav::Remote,
    pub events: Vec<events::Event>,
    pub sel: Option<Ymd>,
    pub page: Switch<i32>,
    pub add: Option<String>,
    pub editing: Option<events::Event>,
    pub hover: Option<usize>,
    pub account: Option<AccountForm>,
    pub target: Option<String>,
    pub rows: Reorder<String>,
    pub(super) month: Option<(i32, u32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountForm {
    pub provider: Option<Provider>,
    pub url: String,
    pub user: String,
    pub secret: String,
    pub path: String,
    pub probe: Probe,
    pub gen: u32,
    pub editing: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Probe {
    #[default]
    Idle,
    Running,
    Found(String),
    Failed(String),
}

impl Probe {
    pub fn said(&self) -> Option<&str> {
        match self {
            Probe::Idle => None,
            Probe::Running => Some("Checking…"),
            Probe::Found(s) | Probe::Failed(s) => Some(s),
        }
    }

    pub fn bad(&self) -> bool {
        matches!(self, Probe::Failed(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalRow {
    pub name: String,
    pub sub: String,
    pub account: Option<String>,
    pub shown: bool,
    pub writable: bool,
}

impl AccountForm {
    pub fn value(&self, f: AccountField) -> &str {
        match f {
            AccountField::Url => &self.url,
            AccountField::User => &self.user,
            AccountField::Secret => &self.secret,
            AccountField::Path => &self.path,
        }
    }

    pub fn set(&mut self, f: AccountField, v: String) {
        match f {
            AccountField::Url => self.url = v,
            AccountField::User => self.user = v,
            AccountField::Secret => self.secret = v,
            AccountField::Path => self.path = v,
        }
    }

    pub fn fields(&self) -> &'static [AccountField] {
        self.provider.map(Provider::fields).unwrap_or(&[])
    }

    pub fn ready(&self) -> bool {
        self.provider.is_some_and(Provider::addable) && self.fields().iter().all(|f| self.filled_or_kept(*f))
    }

    fn filled_or_kept(&self, f: AccountField) -> bool {
        (self.editing.is_some() && f == AccountField::Secret) || !self.value(f).trim().is_empty()
    }

    pub fn checkable(&self) -> bool {
        self.ready() && self.provider.is_some_and(Provider::probes) && self.probe != Probe::Running
    }

    pub fn addable(&self) -> bool {
        self.ready() && !self.probe.bad() && (!self.provider.is_some_and(Provider::probes) || matches!(self.probe, Probe::Found(_)))
    }

    pub fn entry(&self) -> caldav::New {
        caldav::New { url: self.url.trim().to_string(), user: self.user.trim().to_string(), secret: self.secret.trim().to_string(), file: self.path.trim().to_string() }
    }
}

impl Calendar {
    pub(super) fn new(a: f32) -> Self {
        Self {
            sources: Vec::new(),
            remote: caldav::Remote::default(),
            events: Vec::new(),
            sel: None,
            page: Switch::new(0, dur(a, VIEW_MS)),
            add: None,
            editing: None,
            hover: None,
            account: None,
            target: None,
            rows: Reorder::new(a),
            month: None,
        }
    }

    pub(super) fn rescale(&mut self, a: f32) {
        self.page.rescale(dur(a, VIEW_MS));
        self.rows.rescale(a);
    }
}

impl Model {
    pub(super) fn events_loaded(&mut self, y: i32, mo: u32, list: Vec<events::Event>) {
        if self.cal.month == Some((y, mo)) {
            self.cal.events = list;
        }
    }

    pub(super) fn cal_day(&mut self, d: Ymd, now: Instant) {
        self.island.touch(now);
        self.cal.sel = (self.cal.sel != Some(d)).then_some(d);
    }

    pub(super) fn cal_add_open(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        if self.cal.add.is_some() {
            self.cal_add_close();
            return;
        }
        self.cal.add = Some(String::new());
        self.run.focus_want = Some(Field::CalAdd);
        let _ = fx;
    }

    pub(super) fn cal_edit_open(&mut self, uid: String, now: Instant) {
        self.island.touch(now);
        let Some(event) = self.cal.events.iter().find(|e| e.uid == uid && e.removable()).cloned() else { return };
        self.cal.sel = Some(event.day);
        self.cal.add = Some(quickadd::said(&quickadd::of(&event)));
        if self.writable_calendars().contains(&event.calendar) {
            self.cal.target = Some(event.calendar.clone());
        }
        self.cal.editing = Some(event);
        self.run.focus_want = Some(Field::CalAdd);
    }

    pub(super) fn cal_add_input(&mut self, text: String, now: Instant) {
        self.island.touch(now);
        if self.cal.add.is_some() {
            self.cal.add = Some(text);
        }
    }

    pub(super) fn cal_add_close(&mut self) {
        self.cal.add = None;
        self.cal.editing = None;
    }

    pub(super) fn cal_add_submit(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(text) = self.cal.add.clone() else { return };
        self.cal_add_text(&text, now, fx);
    }

    pub(super) fn cal_add_text(&mut self, text: &str, now: Instant, fx: &mut Vec<Effect>) {
        let base = self.cal.sel.or(self.clock.today).unwrap_or_default();
        match quickadd::parse(text, base) {
            Some(mut draft) => {
                let editing = self.cal.editing.take();
                draft.calendar = match &editing {
                    Some(e) if draft.calendar.trim().is_empty() || draft.calendar.eq_ignore_ascii_case(&e.calendar) => e.calendar.clone(),
                    _ => self.routed(&draft.calendar),
                };
                if let Some(e) = &editing {
                    if draft.repeat == Repeat::Never && e.repeat == Repeat::Other {
                        draft.repeat = Repeat::Other;
                    }
                }
                self.cal.add = None;
                self.cal.target = None;
                self.cal.sel = Some(draft.day);
                if editing.is_none() && self.settings.cfg.last_calendar != draft.calendar {
                    self.settings.cfg.last_calendar = draft.calendar.clone();
                    fx.push(Effect::Run(Action::SaveConfig(self.settings.cfg.clone())));
                }
                fx.push(Effect::Run(match editing {
                    Some(event) => Action::CalEdit(event, draft),
                    None => Action::CalAdd(draft),
                }));
            }
            None => self.toast("Nothing to add", now, fx),
        }
    }

    pub fn routed(&self, typed: &str) -> String {
        let names = self.writable_calendars();
        quickadd::matching(typed, &names).unwrap_or_else(|| self.target_calendar())
    }

    fn cal_removing(&self, uid: String) -> uxivil_core::events::Event {
        self.cal.events.iter().find(|e| e.uid == uid).cloned().unwrap_or(uxivil_core::events::Event { uid, local: true, ..Default::default() })
    }

    pub(super) fn cal_delete(&mut self, uid: String, fx: &mut Vec<Effect>) {
        fx.push(Effect::Run(Action::CalDelete(self.cal_removing(uid))));
    }

    pub(super) fn cal_delete_series(&mut self, uid: String, fx: &mut Vec<Effect>) {
        let event = self.cal_removing(uid);
        fx.push(Effect::Run(match event.repeats() {
            true => Action::CalDeleteSeries(event),
            false => Action::CalDelete(event),
        }));
    }

    pub(super) fn cal_changed(&mut self, err: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        if let Some(e) = err {
            self.toast(&e, now, fx);
            return;
        }
        fx.push(Effect::Run(Action::LoadCalSources));
        if let Some((y, m)) = self.cal.month {
            fx.push(Effect::Run(Action::LoadEvents(y, m)));
            if !self.cal.remote.accounts.is_empty() {
                fx.push(Effect::Run(Action::CaldavRefresh(y, m)));
            }
        }
    }

    pub(super) fn cal_kept(&mut self, why: String, now: Instant, fx: &mut Vec<Effect>) {
        self.toast(&why, now, fx);
        self.cal_changed(None, now, fx);
    }

    pub(super) fn cal_hover(&mut self, row: usize, over: bool) {
        self.cal.hover = hover(self.cal.hover, row, over);
    }

    pub(super) fn cal_account_open(&mut self, now: Instant) {
        self.island.touch(now);
        self.cal.account = match self.cal.account {
            Some(_) => None,
            None => Some(AccountForm::default()),
        };
    }

    pub(super) fn cal_pick(&mut self, provider: Provider, now: Instant) {
        self.island.touch(now);
        let Some(form) = &mut self.cal.account else { return };
        if form.provider == Some(provider) {
            return;
        }
        *form = AccountForm { provider: Some(provider), url: provider.preset_url().to_string(), gen: form.gen, editing: form.editing.clone(), ..AccountForm::default() };
        if !provider.fields().is_empty() {
            self.run.focus_want = Some(Field::CalAccount);
        }
    }

    pub(super) fn cal_account_edit(&mut self, name: String, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        fx.push(Effect::Run(Action::CalAccountFind(name)));
    }

    pub(super) fn cal_account_found(&mut self, name: String, found: Result<(Provider, caldav::New), String>, now: Instant, fx: &mut Vec<Effect>) {
        match found {
            Ok((provider, entry)) => {
                self.cal.account = Some(AccountForm { provider: Some(provider), url: entry.url, user: entry.user, path: entry.file, editing: Some(name), ..AccountForm::default() });
                if !provider.fields().is_empty() {
                    self.run.focus_want = Some(Field::CalAccount);
                }
            }
            Err(e) => self.toast(&e, now, fx),
        }
    }

    pub(super) fn cal_account_input(&mut self, f: AccountField, text: String, now: Instant) {
        self.island.touch(now);
        if let Some(form) = &mut self.cal.account {
            form.set(f, text);
            form.probe = Probe::Idle;
        }
    }

    pub(super) fn cal_probe(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        let Some(form) = &mut self.cal.account else { return };
        if !form.checkable() {
            return;
        }
        form.gen = form.gen.wrapping_add(1);
        form.probe = Probe::Running;
        let (provider, gen) = (form.provider.unwrap_or(Provider::CalDav), form.gen);
        fx.push(Effect::Run(Action::CalProbe(form.editing.clone(), provider, form.entry(), gen)));
    }

    pub(super) fn cal_probed(&mut self, gen: u32, found: Result<String, String>) {
        let Some(form) = &mut self.cal.account else { return };
        if form.gen != gen {
            return;
        }
        form.probe = match found {
            Ok(said) => Probe::Found(said),
            Err(e) => Probe::Failed(e),
        };
    }

    pub(super) fn cal_account_save(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        let Some(form) = self.cal.account.clone().filter(AccountForm::addable) else { return };
        self.cal.account = None;
        fx.push(Effect::Run(Action::CalAccountAdd(form.editing.clone(), form.provider.unwrap_or(Provider::CalDav), form.entry())));
    }

    pub(super) fn cal_account_remove(&mut self, name: String, fx: &mut Vec<Effect>) {
        let lost: Vec<String> = self.calendar_rows().into_iter().filter(|r| r.account.as_deref() == Some(name.as_str())).map(|r| r.name).collect();
        if self.cal.target.as_ref().is_some_and(|t| *t == name || lost.contains(t)) {
            self.cal.target = None;
        }
        fx.push(Effect::Run(Action::SaveConfig(self.settings.cfg.clone())));
        fx.push(Effect::Run(Action::CalAccountRemove(name)));
    }

    pub(super) fn cal_grab(&mut self, y: f32, now: Instant) {
        self.island.touch(now);
        let names = self.calendar_names();
        self.cal.rows.grab(&names, y, now, |_| true);
    }

    pub(super) fn cal_cursor(&mut self, y: f32) {
        let names = self.calendar_names();
        let Some((name, to)) = self.cal.rows.moved(&names, y) else { return };
        let mut order = names;
        let Some(from) = order.iter().position(|n| *n == name) else { return };
        let name = order.remove(from);
        order.insert(to.min(order.len()), name);
        self.settings.cfg.calendar_order = uxivil_core::config::joined(&order);
    }

    pub(super) fn cal_drop(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.cal.rows.drop(now).is_none() {
            return;
        }
        fx.push(Effect::Run(Action::SaveConfig(self.settings.cfg.clone())));
    }

    pub(super) fn cal_shown(&mut self, name: String, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        let mut hidden = self.hidden_calendars();
        match hidden.iter().position(|h| *h == name) {
            Some(i) => {
                hidden.remove(i);
            }
            None => hidden.push(name),
        }
        self.settings.cfg.hidden_calendars = uxivil_core::config::joined(&hidden);
        fx.push(Effect::Run(Action::SaveConfig(self.settings.cfg.clone())));
    }

    pub(super) fn cal_aim(&mut self, name: String, now: Instant) {
        self.island.touch(now);
        if self.writable_calendars().contains(&name) {
            self.cal.target = Some(name);
        }
    }

    pub(super) fn cal_target(&mut self, now: Instant) {
        self.island.touch(now);
        let names = self.writable_calendars();
        let current = self.target_calendar();
        let next = names.iter().position(|n| *n == current).map(|i| (i + 1) % names.len()).unwrap_or(0);
        self.cal.target = names.get(next).cloned();
    }
}

impl Model {
    pub fn cal_offset(&self) -> i32 {
        self.cal.page.get()
    }

    pub fn cal_month(&self) -> Option<(i32, u32)> {
        let today = self.clock.today?;
        self.nav.showing(Page::Cal).then(|| shift_month(today.year, today.month, self.cal.page.target()))
    }

    pub fn hidden_calendars(&self) -> Vec<String> {
        uxivil_core::config::names(&self.settings.cfg.hidden_calendars)
    }

    pub fn shown_calendar(&self, name: &str) -> bool {
        !self.hidden_calendars().iter().any(|h| h == name)
    }

    pub fn calendar_order(&self) -> Vec<String> {
        uxivil_core::config::names(&self.settings.cfg.calendar_order)
    }

    pub fn calendar_names(&self) -> Vec<String> {
        self.cal_rows_ordered().into_iter().map(|r| r.name).collect()
    }

    pub fn last_calendar(&self) -> String {
        let chosen = &self.settings.cfg.last_calendar;
        if self.writable_calendars().iter().any(|n| n == chosen) {
            chosen.clone()
        } else {
            uxivil_core::local::NAME.to_string()
        }
    }

    pub fn target_calendar(&self) -> String {
        self.cal.target.clone().filter(|t| self.writable_calendars().contains(t)).unwrap_or_else(|| self.last_calendar())
    }

    pub fn writable_calendars(&self) -> Vec<String> {
        let mut out = vec![uxivil_core::local::NAME.to_string()];
        out.extend(self.cal.remote.writable().into_iter().map(|c| c.name));
        out.dedup();
        out
    }

    pub fn calendar_rows(&self) -> Vec<CalRow> {
        self.cal_rows_ordered()
    }

    fn cal_rows_ordered(&self) -> Vec<CalRow> {
        let mut out = vec![CalRow {
            name: uxivil_core::local::NAME.to_string(),
            sub: "On this machine".to_string(),
            account: None,
            shown: self.shown_calendar(uxivil_core::local::NAME),
            writable: true,
        }];
        for status in self.caldav_accounts() {
            if status.list.is_empty() {
                out.push(CalRow {
                    name: status.account.clone(),
                    sub: status.error.clone().unwrap_or_else(|| "No calendars".to_string()),
                    account: Some(status.account.clone()),
                    shown: self.shown_calendar(&status.account),
                    writable: false,
                });
                continue;
            }
            for cal in &status.list {
                let sub = match &status.error {
                    Some(e) => e.clone(),
                    None if cal.name == status.account => status.account.clone(),
                    None => format!("{} · {}", status.account, events_said(cal.events)),
                };
                out.push(CalRow {
                    name: cal.name.clone(),
                    sub,
                    account: Some(status.account.clone()),
                    shown: self.shown_calendar(&cal.name),
                    writable: status.writable,
                });
            }
        }
        for s in &self.cal.sources {
            if s.app != uxivil_core::local::NAME && !out.iter().any(|r| r.name == s.app) {
                out.push(CalRow {
                    name: s.app.clone(),
                    sub: format!("On this machine · {}", calendars::short_path(&s.path)),
                    account: None,
                    shown: self.shown_calendar(&s.app),
                    writable: false,
                });
            }
        }
        let order = self.calendar_order();
        out.sort_by_key(|r| order.iter().position(|n| *n == r.name).unwrap_or(usize::MAX));
        out
    }

    pub fn day_events(&self, d: Ymd) -> Vec<&events::Event> {
        let hidden = self.hidden_calendars();
        let mut out: Vec<&events::Event> = self.cal.events.iter().filter(|e| e.day == d && !hidden.contains(&e.calendar)).collect();
        out.sort_by_key(|e| (e.minute.is_some(), e.minute.unwrap_or(0)));
        out
    }

    pub fn agenda_day(&self) -> Option<Ymd> {
        self.cal.sel.or(self.clock.today)
    }

    pub fn agenda(&self) -> Vec<&events::Event> {
        self.agenda_day().map(|d| self.day_events(d)).unwrap_or_default()
    }

    pub fn has_events(&self, d: Ymd) -> bool {
        !self.day_events(d).is_empty()
    }
}

impl Model {
    pub(super) fn caldav_sample(&mut self, remote: caldav::Remote, fx: &mut Vec<Effect>) {
        if self.cal.remote == remote {
            return;
        }
        self.cal.remote = remote;
        if let Some((y, m)) = self.cal.month {
            fx.push(Effect::Run(Action::LoadEvents(y, m)));
        }
    }

    pub(super) fn caldav_refresh(&mut self, fx: &mut Vec<Effect>) {
        let (y, m) = self.cal.month.or_else(|| self.clock.today.map(|d| (d.year, d.month))).unwrap_or((2026, 1));
        fx.push(Effect::Run(Action::CaldavRefresh(y, m)));
    }

    pub fn caldav_accounts(&self) -> &[caldav::Status] {
        &self.cal.remote.accounts
    }
}

pub fn events_said(n: usize) -> String {
    if n == 0 { "no events".to_string() } else { uxivil_core::calendar::counted(n, "event", "events") }
}

impl Model {
    pub(super) fn cal_rows_step(&mut self, now: Instant, dt: f32) {
        let names = self.calendar_names();
        self.cal.rows.step(&names, now, dt);
    }

    pub(super) fn cal_rows_moving(&self) -> bool {
        self.cal.rows.moving(&self.calendar_names())
    }

    pub(super) fn cal_rows_snap(&mut self) {
        let names = self.calendar_names();
        self.cal.rows.snap(&names);
    }
}
