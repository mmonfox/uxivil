use std::collections::HashMap;
use std::path::PathBuf;

use crate::apps::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Terminal,
    Browser,
    Mail,
    Files,
    Image,
    Vector,
    Video,
    Audio,
    Text,
    Pdf,
}

impl Role {
    pub const ALL: [Role; 10] = [Role::Terminal, Role::Browser, Role::Mail, Role::Files, Role::Image, Role::Vector, Role::Video, Role::Audio, Role::Text, Role::Pdf];

    pub fn label(self) -> &'static str {
        match self {
            Role::Terminal => "Terminal",
            Role::Browser => "Web pages",
            Role::Mail => "Mail links",
            Role::Files => "Folders",
            Role::Image => "Images",
            Role::Vector => "Vector images",
            Role::Video => "Video",
            Role::Audio => "Audio",
            Role::Text => "Text files",
            Role::Pdf => "PDFs",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Role::Terminal => "terminal",
            Role::Browser => "browser",
            Role::Mail => "mail",
            Role::Files => "files",
            Role::Image => "image",
            Role::Vector => "vector",
            Role::Video => "video",
            Role::Audio => "audio",
            Role::Text => "text",
            Role::Pdf => "pdf",
        }
    }

    pub fn mimes(self) -> &'static [&'static str] {
        match self {
            Role::Terminal => &["x-scheme-handler/terminal"],
            Role::Browser => &["x-scheme-handler/http", "x-scheme-handler/https", "text/html"],
            Role::Mail => &["x-scheme-handler/mailto"],
            Role::Files => &["inode/directory"],
            Role::Image => &["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp"],
            Role::Vector => &["image/svg+xml"],
            Role::Video => &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime"],
            Role::Audio => &["audio/mpeg", "audio/flac", "audio/ogg", "audio/x-wav"],
            Role::Text => &["text/plain", "text/markdown"],
            Role::Pdf => &["application/pdf"],
        }
    }
}

pub fn path() -> PathBuf {
    crate::config::config_home().join("mimeapps.list")
}

const SECTION: &str = "[Default Applications]";

pub fn parse(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut here = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            here = line == SECTION;
            continue;
        }
        if !here || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((mime, apps)) = line.split_once('=') {
            if let Some(first) = apps.split(';').map(str::trim).find(|a| !a.is_empty()) {
                out.insert(mime.trim().to_string(), first.to_string());
            }
        }
    }
    out
}

pub fn rewrite(text: &str, role: Role, app_id: &str) -> String {
    let wanted: Vec<String> = role.mimes().iter().map(|m| format!("{m}={app_id};")).collect();
    let mut out: Vec<String> = Vec::new();
    let mut here = false;
    let mut seen = false;
    let mut written = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if here && !written {
                out.extend(wanted.iter().cloned());
                written = true;
            }
            here = trimmed == SECTION;
            seen |= here;
            out.push(line.to_string());
            continue;
        }
        let owned = here && trimmed.split_once('=').is_some_and(|(m, _)| role.mimes().contains(&m.trim()));
        if owned {
            if !written {
                out.extend(wanted.iter().cloned());
                written = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if !seen {
        if !out.is_empty() && !out.last().is_some_and(|l| l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(SECTION.to_string());
    }
    if !written {
        out.extend(wanted);
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

pub fn defaults() -> HashMap<String, String> {
    parse(&std::fs::read_to_string(path()).unwrap_or_default())
}

pub fn current(defaults: &HashMap<String, String>, role: Role) -> Option<String> {
    role.mimes().iter().find_map(|m| defaults.get(*m).cloned())
}

pub fn candidates(apps: &[App], role: Role) -> Vec<&App> {
    let handles = |a: &App| role.mimes().iter().any(|m| a.mimes.iter().any(|x| x == m));
    let mut out: Vec<&App> = match role {
        Role::Terminal => apps.iter().filter(|a| is_terminal(a)).collect(),
        _ => apps.iter().filter(|a| handles(a)).collect(),
    };
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn is_terminal(app: &App) -> bool {
    const KNOWN: [&str; 9] = ["tilix", "foot", "kitty", "alacritty", "wezterm", "ghostty", "xterm", "konsole", "gnome-terminal"];
    let id = app.id.to_lowercase();
    app.mimes.iter().any(|m| m == "x-scheme-handler/terminal") || KNOWN.iter().any(|k| id.contains(k))
}

pub fn save(role: Role, app_id: String) {
    crate::store::update_soon(path(), move |text| Some(rewrite(&text, role, &app_id)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, mimes: &[&str]) -> App {
        App {
            id: id.into(),
            name: name.into(),
            comment: String::new(),
            exec: "/bin/true".into(),
            terminal: false,
            icon: String::new(),
            wm_class: String::new(),
            icon_path: None,
            icon_rgba: None,
            mimes: mimes.iter().map(|m| m.to_string()).collect(),
        }
    }

    #[test]
    fn a_choice_replaces_every_mime_of_its_role_and_leaves_the_rest_of_the_file_alone() {
        let text = "[Added Associations]\ntext/html=firefox.desktop;\n\n[Default Applications]\ntext/html=firefox.desktop;\ninode/directory=kitty-open.desktop;\napplication/pdf=okular.desktop;\n";
        let out = rewrite(text, Role::Files, "org.kde.dolphin.desktop");
        let back = parse(&out);
        assert_eq!(back.get("inode/directory").map(String::as_str), Some("org.kde.dolphin.desktop"), "{out}");
        assert_eq!(back.get("application/pdf").map(String::as_str), Some("okular.desktop"), "another role is untouched");
        assert!(out.contains("[Added Associations]"), "a section this shell does not own is kept: {out}");
        assert_eq!(out.matches("inode/directory").count(), 1, "one line per mime: {out}");
    }

    #[test]
    fn a_file_without_the_section_grows_one_and_a_role_writes_all_its_mimes() {
        let out = rewrite("", Role::Browser, "firefox.desktop");
        let back = parse(&out);
        for m in Role::Browser.mimes() {
            assert_eq!(back.get(*m).map(String::as_str), Some("firefox.desktop"), "{m} is missing from {out}");
        }
        assert!(out.starts_with(SECTION), "{out}");
        let kept = rewrite("# mine\n", Role::Pdf, "okular.desktop");
        assert!(kept.contains("# mine"), "{kept}");
        assert_eq!(parse(&kept).get("application/pdf").map(String::as_str), Some("okular.desktop"));
    }

    #[test]
    fn a_role_offers_the_apps_that_claim_it_and_terminals_are_known_by_name() {
        let list = vec![
            app("firefox.desktop", "Firefox", &["x-scheme-handler/http", "text/html"]),
            app("org.kde.dolphin.desktop", "Dolphin", &["inode/directory"]),
            app("com.gexperts.Tilix.desktop", "Tilix", &[]),
            app("gimp.desktop", "GIMP", &["image/png"]),
        ];
        assert_eq!(candidates(&list, Role::Browser).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Firefox"]);
        assert_eq!(candidates(&list, Role::Files).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Dolphin"]);
        assert_eq!(candidates(&list, Role::Terminal).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Tilix"], "a terminal rarely declares a mime type");
        assert!(candidates(&list, Role::Video).is_empty(), "a role with nothing installed offers nothing");
    }

    #[test]
    fn the_handler_file_is_the_one_every_other_program_reads_not_one_of_this_shells_own() {
        let p = path();
        assert_eq!(p.file_name().and_then(|n| n.to_str()), Some("mimeapps.list"));
        assert_eq!(p.parent(), Some(crate::config::config_home().as_path()), "a file another program owns sits where that program looks, never in this shell's config directory");
    }

    #[test]
    fn the_default_of_a_role_is_the_first_of_its_mimes_that_is_set() {
        let text = "[Default Applications]\nimage/jpeg=gwenview.desktop;\n";
        let d = parse(text);
        assert_eq!(current(&d, Role::Image).as_deref(), Some("gwenview.desktop"), "the role reads as set even when only one of its mimes is");
        assert_eq!(current(&d, Role::Video), None);
        assert!(Role::ALL.iter().all(|r| !r.mimes().is_empty()), "every role owns at least one mime");
        assert_eq!(Role::ALL.iter().filter(|r| r.name() == "files").count(), 1, "every role has its own name");
    }
}
