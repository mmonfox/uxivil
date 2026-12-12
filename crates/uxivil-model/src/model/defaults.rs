use std::collections::HashMap;

use super::*;

pub use uxivil_core::mimeapps::Role;

#[derive(Debug, Clone, Default)]
pub struct Defaults {
    pub set: HashMap<String, String>,
    pub role: Option<Role>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultRow {
    pub role: Role,
    pub app: Option<String>,
    pub choices: usize,
}

impl Model {
    pub(super) fn defaults_entered(&mut self, fx: &mut Vec<Effect>) {
        self.defaults.role = None;
        self.paging.list.reset();
        fx.push(Effect::Run(Action::LoadDefaults));
    }

    pub(super) fn defaults_loaded(&mut self, set: HashMap<String, String>) {
        self.defaults.set = set;
    }

    pub(super) fn defaults_open(&mut self, role: Role, now: Instant) {
        self.island.touch(now);
        self.defaults.role = (self.defaults.role != Some(role)).then_some(role);
        self.paging.list.reset();
    }

    pub(super) fn defaults_pick(&mut self, role: Role, id: String, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        for mime in role.mimes() {
            self.defaults.set.insert(mime.to_string(), id.clone());
        }
        self.defaults.role = None;
        fx.push(Effect::Run(Action::SaveDefault(role, id)));
    }

    pub(super) fn defaults_back(&mut self) -> bool {
        if !self.nav.showing(Page::Defaults) || self.defaults.role.is_none() {
            return false;
        }
        self.defaults.role = None;
        self.paging.list.reset();
        true
    }

    pub fn default_rows(&self) -> Vec<DefaultRow> {
        Role::ALL
            .into_iter()
            .map(|role| DefaultRow {
                role,
                app: uxivil_core::mimeapps::current(&self.defaults.set, role).and_then(|id| self.app_named(&id)),
                choices: uxivil_core::mimeapps::candidates(&self.launcher.apps, role).len(),
            })
            .collect()
    }

    pub fn default_choices(&self, role: Role) -> Vec<&uxivil_core::apps::App> {
        uxivil_core::mimeapps::candidates(&self.launcher.apps, role)
    }

    pub fn default_chosen(&self, role: Role) -> Option<String> {
        uxivil_core::mimeapps::current(&self.defaults.set, role)
    }

    pub(super) fn app_named(&self, id: &str) -> Option<String> {
        self.launcher.apps.iter().find(|a| a.id == id).map(|a| a.name.clone()).or_else(|| Some(id.trim_end_matches(".desktop").to_string()))
    }
}
