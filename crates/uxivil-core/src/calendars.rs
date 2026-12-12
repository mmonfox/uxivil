use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub app: String,
    pub path: PathBuf,
    pub kind: Kind,
}

impl Source {
    pub fn new(app: impl Into<String>, path: PathBuf, kind: Kind) -> Self {
        Self { app: app.into(), path, kind }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ics,
    Vdir,
    Sqlite,
}

use crate::config::{config_home, data_home, home};

fn ini_value(text: &str, key: &str) -> Option<String> {
    text.lines().map(str::trim).find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()))
}

fn akonadi(out: &mut Vec<Source>) {
    let Ok(entries) = std::fs::read_dir(config_home()) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("akonadi_ical_resource_") || !name.ends_with("rc") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
        if let Some(p) = ini_value(&text, "Path").map(PathBuf::from).filter(|p| p.is_file()) {
            out.push(Source::new("KOrganizer", p, Kind::Ics));
        }
    }
    for legacy in [data_home().join("korganizer/std.ics"), home().join(".kde/share/apps/korganizer/std.ics")] {
        if legacy.is_file() && !out.iter().any(|s| s.path == legacy) {
            out.push(Source::new("KOrganizer", legacy, Kind::Ics));
        }
    }
}

fn evolution(out: &mut Vec<Source>) {
    let Ok(entries) = std::fs::read_dir(data_home().join("evolution/calendar")) else { return };
    for e in entries.flatten() {
        let ics = e.path().join("calendar.ics");
        if ics.is_file() {
            out.push(Source::new("Evolution", ics, Kind::Ics));
        }
    }
}

fn khal(out: &mut Vec<Source>) {
    let Ok(text) = std::fs::read_to_string(config_home().join("khal/config")) else { return };
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("path") {
            if let Some((_, v)) = rest.split_once('=') {
                let raw = v.trim().trim_matches('"');
                let p = match raw.strip_prefix("~/") {
                    Some(r) => home().join(r),
                    None => PathBuf::from(raw),
                };
                let base = p.to_string_lossy().split('*').next().unwrap_or("").to_string();
                let base = PathBuf::from(base.trim_end_matches('/'));
                if base.is_dir() {
                    out.push(Source::new("khal", base, Kind::Vdir));
                }
            }
        }
    }
}

fn thunderbird(out: &mut Vec<Source>) {
    for root in [home().join(".thunderbird"), home().join(".mozilla/thunderbird")] {
        let Ok(entries) = std::fs::read_dir(&root) else { continue };
        for e in entries.flatten() {
            let db = e.path().join("calendar-data/local.sqlite");
            if db.is_file() {
                out.push(Source::new("Thunderbird", db, Kind::Sqlite));
            }
        }
    }
}

pub fn expand_home(raw: &str) -> PathBuf {
    let text = raw.trim();
    match text.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if text == "~" => home(),
        None => PathBuf::from(text),
    }
}

pub fn ics_cache(account: &str) -> PathBuf {
    crate::config::state_path("ics").join(format!("{}.ics", crate::caldav::cache_slug(account)))
}

fn subscribed(out: &mut Vec<Source>) {
    for account in crate::caldav::load() {
        match account.kind() {
            crate::caldav::Kind::File => out.push(Source::new(account.name, expand_home(&account.file), Kind::Ics)),
            crate::caldav::Kind::Ics => out.push(Source::new(&account.name, ics_cache(&account.name), Kind::Ics)),
            crate::caldav::Kind::CalDav => {}
        }
    }
}

pub fn detect() -> Vec<Source> {
    let mut out = Vec::new();
    out.extend(crate::local::source());
    khal(&mut out);
    akonadi(&mut out);
    evolution(&mut out);
    thunderbird(&mut out);
    subscribed(&mut out);
    out
}

pub fn short_path(p: &Path) -> String {
    let h = home();
    match p.strip_prefix(&h) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilde_path_lands_in_the_home_directory() {
        let h = home();
        assert_eq!(expand_home("~/calendars/home.ics"), h.join("calendars/home.ics"));
        assert_eq!(expand_home("~"), h);
        assert_eq!(expand_home(" /etc/x.ics "), PathBuf::from("/etc/x.ics"));
    }

    #[test]
    fn a_subscription_caches_under_a_name_of_its_own() {
        let a = ics_cache("Holidays");
        assert_ne!(a, ics_cache("Birthdays"));
        assert_eq!(a, ics_cache("Holidays"), "the name is stable");
        assert!(a.to_string_lossy().ends_with(".ics"));
    }

    #[test]
    fn ini_values_are_trimmed() {
        assert_eq!(ini_value("[General]\nPath = /a/b.ics \n", "Path").as_deref(), Some("/a/b.ics"));
        assert_eq!(ini_value("Other=1", "Path"), None);
    }
}
