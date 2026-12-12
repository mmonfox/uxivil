use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{watch, Notify};

use crate::poll::{cmd, has_bin};

pub const BIN: &str = "powerprofilesctl";
pub const EVERY: Duration = Duration::from_secs(5);
pub const ORDER: [&str; 3] = ["power-saver", "balanced", "performance"];
pub const FAST: &str = "performance";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Profiles {
    pub available: bool,
    pub list: Vec<String>,
    pub active: String,
}

pub fn label(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for (i, word) in name.split(['-', '_']).filter(|w| !w.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut chars = word.chars();
        match chars.next() {
            Some(c) if i == 0 => out.extend(c.to_uppercase().chain(chars)),
            Some(c) => {
                out.push(c);
                out.extend(chars);
            }
            None => {}
        }
    }
    out
}

pub fn parse(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        let line = line.strip_prefix('*').map(str::trim).unwrap_or(line);
        let Some(name) = line.strip_suffix(':') else { continue };
        let name = name.trim();
        if !name.is_empty() && !name.contains(char::is_whitespace) && !out.iter().any(|x| x == name) {
            out.push(name.to_string());
        }
    }
    out.sort_by_key(|n| ORDER.iter().position(|o| o == n).unwrap_or(ORDER.len()));
    out
}

pub fn next(list: &[String], active: &str) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let at = list.iter().position(|n| n == active);
    let pick = match at {
        Some(i) => list[(i + 1) % list.len()].clone(),
        None => list[0].clone(),
    };
    (pick != active).then_some(pick)
}

pub async fn sample() -> Profiles {
    if !has_bin(BIN) {
        return Profiles::default();
    }
    let Some(listing) = cmd(BIN, &["list"]).await else { return Profiles::default() };
    let list = parse(&listing);
    if list.is_empty() {
        return Profiles::default();
    }
    let active = cmd(BIN, &["get"]).await.unwrap_or_default();
    Profiles { available: true, list, active }
}

pub fn spawn(want: watch::Receiver<bool>) -> (watch::Receiver<Profiles>, Arc<Notify>) {
    crate::poll::spawn_gated(EVERY, want, |watching| async move {
        let v = sample().await;
        let timed = watching && v.available;
        (v, timed)
    })
}

pub async fn set(name: String) {
    let _ = cmd(BIN, &["set", &name]).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_listing_keeps_only_the_profiles_it_names_in_a_fixed_order() {
        let text = "  balanced:\n    PlatformDriver:\tplaceholder\n\n* power-saver:\n    PlatformDriver:\tplaceholder\n";
        assert_eq!(parse(text), names(&["power-saver", "balanced"]));
        assert_eq!(parse("* performance:\n  balanced:\n  power-saver:\n"), names(&["power-saver", "balanced", "performance"]));
        assert!(parse("").is_empty());
        assert!(parse("nothing here").is_empty());
    }

    #[test]
    fn a_press_cycles_only_through_the_profiles_this_machine_lists() {
        let two = names(&["power-saver", "balanced"]);
        assert_eq!(next(&two, "power-saver"), Some("balanced".into()));
        assert_eq!(next(&two, "balanced"), Some("power-saver".into()), "with no performance the cycle wraps early");
        let three = names(&["power-saver", "balanced", "performance"]);
        assert_eq!(next(&three, "power-saver"), Some("balanced".into()));
        assert_eq!(next(&three, "balanced"), Some("performance".into()));
        assert_eq!(next(&three, "performance"), Some("power-saver".into()));
        assert_eq!(next(&three, "unknown"), Some("power-saver".into()), "an unknown reading starts the cycle over");
        assert_eq!(next(&[], "balanced"), None);
        assert_eq!(next(&names(&["balanced"]), "balanced"), None, "one profile is no cycle at all");
    }

    #[test]
    fn a_profile_name_reads_as_a_sentence() {
        assert_eq!(label("power-saver"), "Power saver");
        assert_eq!(label("balanced"), "Balanced");
        assert_eq!(label("performance"), "Performance");
        assert_eq!(label(""), "");
    }
}
