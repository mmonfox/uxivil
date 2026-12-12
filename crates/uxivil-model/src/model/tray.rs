use std::collections::HashMap;
use std::time::Instant;

use uxivil_core::tray::{self, Item, MenuEntry, Status};

use super::{Action, Effect, Model};
use crate::nav::Page;

#[derive(Debug, Clone, Default)]
pub struct TrayState {
    pub feed: tray::Tray,
    pub menu: Option<(String, Vec<MenuEntry>)>,
    pub hover: Option<String>,
    answered: HashMap<String, Vec<MenuEntry>>,
}

impl Model {
    pub(super) fn tray_sample(&mut self, feed: tray::Tray, now: Instant) {
        self.tray.feed = feed;
        let alive: Vec<String> = self.tray.feed.items.iter().map(|i| i.id.clone()).collect();
        self.tray.answered.retain(|id, _| alive.contains(id));
        if let Some((id, _)) = &self.tray.menu {
            if !self.tray.feed.items.iter().any(|i| &i.id == id) {
                self.tray.menu = None;
                if self.nav.showing(Page::Tray) {
                    let n = self.nav.back(now);
                    let mut fx = Vec::new();
                    self.apply(n, now, &mut fx);
                }
            }
        }
        self.sync_switches(now);
    }

    pub(super) fn tray_activate(&mut self, id: String, now: Instant, fx: &mut Vec<Effect>) {
        if !self.tray_items().iter().any(|i| i.id == id) {
            return;
        }
        self.island.touch(now);
        fx.push(Effect::Run(Action::TrayActivate(id)));
    }

    pub(super) fn tray_menu(&mut self, id: String, now: Instant, fx: &mut Vec<Effect>) {
        if !self.tray_items().iter().any(|i| i.id == id && i.menu) {
            return;
        }
        let last = self.tray.answered.get(&id).cloned().unwrap_or_default();
        self.tray.menu = Some((id.clone(), last));
        fx.push(Effect::Run(Action::TrayMenu(id)));
        self.show(Page::Tray, now, fx);
    }

    pub(super) fn tray_menu_loaded(&mut self, id: String, entries: Vec<MenuEntry>) {
        if self.tray.menu.as_ref().is_some_and(|(open, _)| *open == id) {
            self.tray.answered.insert(id.clone(), entries.clone());
            self.tray.menu = Some((id, entries));
        }
    }

    pub(super) fn tray_menu_click(&mut self, id: String, entry: i32, now: Instant, fx: &mut Vec<Effect>) {
        let Some((open, entries)) = &self.tray.menu else { return };
        if *open != id || !entries.iter().any(|e| e.id == entry && e.enabled && !e.separator) {
            return;
        }
        fx.push(Effect::Run(Action::TrayMenuClick(id, entry)));
        self.tray.menu = None;
        let n = self.nav.back(now);
        self.apply(n, now, fx);
    }

    pub(super) fn tray_hover(&mut self, id: String, over: bool) {
        if over {
            self.tray.hover = Some(id);
        } else if self.tray.hover.as_deref() == Some(id.as_str()) {
            self.tray.hover = None;
        }
    }

    pub fn tray_items(&self) -> Vec<&Item> {
        self.tray.feed.items.iter().filter(|i| i.status != Status::Passive).collect()
    }

    pub fn tray_menu_entries(&self) -> &[MenuEntry] {
        self.tray.menu.as_ref().map(|(_, e)| e.as_slice()).unwrap_or(&[])
    }

    pub fn tray_menu_known_empty(&self) -> bool {
        self.tray.menu.as_ref().is_some_and(|(id, entries)| entries.is_empty() && self.tray.answered.contains_key(id))
    }

    pub fn tray_menu_title(&self) -> &str {
        self.tray.menu.as_ref().and_then(|(id, _)| self.tray.feed.items.iter().find(|i| &i.id == id)).map(|i| i.title.as_str()).unwrap_or(Page::Tray.label())
    }
}
