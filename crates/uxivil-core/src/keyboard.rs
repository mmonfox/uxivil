
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Notify};

use crate::poll::cmd;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keyboard {
    pub active: String,
    pub layouts: Vec<Layout>,
    pub index: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub code: String,
    pub variant: String,
}

impl Layout {
    pub fn badge(&self) -> String {
        self.code.chars().take(2).collect::<String>().to_uppercase()
    }
    pub fn name(&self) -> String {
        let base = match self.code.as_str() {
            "us" => "English (US)", "gb" => "English (UK)", "lt" => "Lithuanian", "lv" => "Latvian", "ee" => "Estonian",
            "ru" => "Russian", "ua" => "Ukrainian", "de" => "German", "fr" => "French", "es" => "Spanish", "it" => "Italian",
            "pl" => "Polish", "pt" => "Portuguese", "se" => "Swedish", "no" => "Norwegian", "fi" => "Finnish", "dk" => "Danish",
            "nl" => "Dutch", "cz" => "Czech", "sk" => "Slovak", "hu" => "Hungarian", "tr" => "Turkish", "jp" => "Japanese",
            "kr" => "Korean", "cn" => "Chinese", "br" => "Portuguese (Brazil)", "ch" => "Swiss", "be" => "Belgian",
            "gr" => "Greek", "il" => "Hebrew", "ara" => "Arabic", "ir" => "Persian",
            other => return other.to_uppercase(),
        };
        if self.variant.is_empty() { base.to_string() } else { format!("{base} ({})", self.variant.to_uppercase()) }
    }
}

pub fn short(active: &str) -> String {
    let name = active.split('(').next().unwrap_or(active).trim();
    match name {
        "English" => "EN", "Lithuanian" => "LT", "Russian" => "RU", "German" => "DE", "French" => "FR",
        "Spanish" => "ES", "Polish" => "PL", "Ukrainian" => "UA", "Latvian" => "LV", "Estonian" => "EE",
        other => return other.chars().take(2).collect::<String>().to_uppercase(),
    }
    .into()
}

static KICK: OnceLock<Arc<Notify>> = OnceLock::new();

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

fn opt(s: Option<String>) -> Vec<String> {
    s.and_then(|s| s.strip_prefix("str: ").map(str::to_string))
        .map(|v| v.split(',').map(|x| x.trim().to_string()).collect())
        .unwrap_or_default()
}

pub fn chosen(layouts: &[Layout], active: &str) -> usize {
    let lang = active.split('(').next().unwrap_or("").trim().to_lowercase();
    if lang.is_empty() {
        return 0;
    }
    let named = |l: &Layout| l.name().to_lowercase().starts_with(&lang);
    let said = active.to_lowercase();
    layouts
        .iter()
        .position(|l| named(l) && !l.variant.is_empty() && said.contains(&l.variant.to_lowercase()))
        .or_else(|| layouts.iter().position(|l| named(l) && l.variant.is_empty()))
        .or_else(|| layouts.iter().position(named))
        .unwrap_or(0)
}

async fn probe() -> Keyboard {
    let codes = opt(cmd("hyprctl", &["getoption", "input:kb_layout"]).await.map(|s| s.lines().next().unwrap_or("").to_string()));
    let variants = opt(cmd("hyprctl", &["getoption", "input:kb_variant"]).await.map(|s| s.lines().next().unwrap_or("").to_string()));
    let layouts: Vec<Layout> = codes
        .iter()
        .filter(|c| !c.is_empty())
        .enumerate()
        .map(|(i, c)| Layout { code: c.clone(), variant: variants.get(i).cloned().unwrap_or_default() })
        .collect();

    let mut active = String::new();
    if let Some(json) = cmd("hyprctl", &["devices", "-j"]).await {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) {
            let kbs = v["keyboards"].as_array().cloned().unwrap_or_default();
            let main = kbs.iter().find(|k| k["main"].as_bool() == Some(true)).or(kbs.last());
            active = main.and_then(|k| k["active_keymap"].as_str()).unwrap_or("").to_string();
        }
    }
    let index = chosen(&layouts, &active);
    Keyboard { active, layouts, index }
}

pub fn spawn() -> watch::Receiver<Keyboard> {
    let (rx, kick) = crate::poll::spawn_kickable(Duration::from_secs(30), probe);
    let _ = KICK.set(kick);
    rx
}

pub async fn switch(index: usize) {
    let _ = cmd("hyprctl", &["switchxkblayout", "all", &index.to_string()]).await;
    kick();
}

pub async fn next() {
    let _ = cmd("hyprctl", &["switchxkblayout", "all", "next"]).await;
    kick();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(code: &str, variant: &str) -> Layout {
        Layout { code: code.into(), variant: variant.into() }
    }

    #[test]
    fn hyprctl_option_lines_become_a_list_of_codes() {
        assert_eq!(opt(Some("str: us,lt".into())), vec!["us", "lt"]);
        assert_eq!(opt(Some("str: us, lt , ru".into())), vec!["us", "lt", "ru"]);
        assert_eq!(opt(Some("str: ".into())), vec![""], "one empty entry is what an unset option looks like, and the caller drops it");
        assert!(opt(Some("int: 0".into())).is_empty(), "an option of another kind is not a layout list");
        assert!(opt(None).is_empty());
    }

    #[test]
    fn the_lit_layout_is_the_one_hyprland_says_is_active() {
        let two = [layout("us", ""), layout("de", "")];
        assert_eq!(chosen(&two, "English (US)"), 0);
        assert_eq!(chosen(&two, "German"), 1);
        assert_eq!(chosen(&two, ""), 0, "with nothing active the first layout is the one shown");
        assert_eq!(chosen(&two, "Klingon"), 0, "and so is a layout that is not in the list");
    }

    #[test]
    fn two_variants_of_one_language_are_told_apart_by_the_variant() {
        let both = [layout("us", "dvorak"), layout("us", "")];
        assert_eq!(chosen(&both, "English (US, Dvorak)"), 0);
        assert_eq!(chosen(&both, "English (US)"), 1, "the plain one is chosen when no variant is named");
        let other_way = [layout("us", ""), layout("us", "colemak")];
        assert_eq!(chosen(&other_way, "English (US, Colemak)"), 1);
    }

    #[test]
    fn a_layout_nobody_named_still_says_something_on_the_island() {
        assert_eq!(layout("us", "").badge(), "US");
        assert_eq!(layout("ara", "").badge(), "AR");
        assert_eq!(layout("us", "").name(), "English (US)");
        assert_eq!(layout("us", "dvorak").name(), "English (US) (DVORAK)");
        assert_eq!(layout("zz", "").name(), "ZZ", "a code nobody has a word for is shown as itself");
        assert_eq!(short("English (US)"), "EN");
        assert_eq!(short("Klingon"), "KL");
        assert_eq!(short(""), "");
    }
}
