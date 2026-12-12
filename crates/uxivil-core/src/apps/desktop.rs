use std::collections::HashMap;
use super::App;

pub fn here() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .collect()
}

fn runnable(exec: &str) -> bool {
    let exec = exec.trim();
    exec.is_empty() || crate::poll::bin_path(exec).is_some_and(|p| p.is_file())
}

pub fn parse_desktop(id: &str, text: &str) -> Option<App> {
    parse_desktop_in(id, text, &here())
}

pub fn parse_desktop_in(id: &str, text: &str, here: &[String]) -> Option<App> {
    let mut in_entry = false;
    let mut fields: HashMap<&str, &str> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            fields.entry(k.trim()).or_insert(v.trim());
        }
    }
    let get = |k: &str| fields.get(k).copied().unwrap_or("");
    let yes = |k: &str| get(k).eq_ignore_ascii_case("true");
    if !fields.contains_key("Name") || (fields.contains_key("Type") && get("Type") != "Application") {
        return None;
    }
    if yes("NoDisplay") || yes("Hidden") || get("Exec").is_empty() {
        return None;
    }
    let names = |k: &str| get(k).split(';').map(str::trim).filter(|d| !d.is_empty()).any(|d| here.iter().any(|mine| mine.eq_ignore_ascii_case(d)));
    if (!get("OnlyShowIn").trim().is_empty() && !names("OnlyShowIn")) || names("NotShowIn") || !runnable(get("TryExec")) {
        return None;
    }
    let comment = if get("Comment").is_empty() { get("GenericName") } else { get("Comment") };
    Some(App {
        id: id.to_string(),
        name: get("Name").to_string(),
        comment: comment.to_string(),
        exec: clean_exec(get("Exec")),
        terminal: yes("Terminal"),
        icon: get("Icon").to_string(),
        wm_class: get("StartupWMClass").to_string(),
        icon_path: None,
        icon_rgba: None,
        mimes: get("MimeType").split(';').map(str::trim).filter(|m| !m.is_empty()).map(str::to_string).collect(),
    })
}

pub fn clean_exec(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some('%') = chars.next() { out.push('%') }
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mine() -> Vec<String> {
        vec!["Hyprland".to_string(), "wlroots".to_string()]
    }

    #[test]
    fn an_entry_meant_for_another_desktop_is_not_ours_to_show() {
        let entry = |extra: &str| format!("[Desktop Entry]\nType=Application\nName=Tool\nExec=tool\n{extra}\n");
        let here = mine();
        assert!(parse_desktop_in("a", &entry(""), &here).is_some(), "an entry that says nothing about desktops is everyone's");
        assert!(parse_desktop_in("a", &entry("OnlyShowIn=KDE;"), &here).is_none(), "the KDE tools that came with plasma are not for this one");
        assert!(parse_desktop_in("a", &entry("OnlyShowIn=GNOME;Hyprland;"), &here).is_some());
        assert!(parse_desktop_in("a", &entry("OnlyShowIn=hyprland"), &here).is_some(), "the name is matched however it is capitalised");
        assert!(parse_desktop_in("a", &entry("OnlyShowIn=WLROOTS;"), &here).is_some(), "and any of the names this session goes by will do");
        assert!(parse_desktop_in("a", &entry("NotShowIn=Hyprland;"), &here).is_none());
        assert!(parse_desktop_in("a", &entry("NotShowIn=KDE;GNOME;"), &here).is_some());
        assert!(parse_desktop_in("a", &entry("OnlyShowIn="), &here).is_some(), "an empty list is not a list of one nobody");
    }

    #[test]
    fn an_entry_whose_program_is_not_installed_is_not_offered() {
        let entry = |try_exec: &str| format!("[Desktop Entry]\nType=Application\nName=Tool\nExec=tool\nTryExec={try_exec}\n");
        let here = mine();
        assert!(parse_desktop_in("a", &entry("a-program-nobody-here-has"), &here).is_none());
        assert!(parse_desktop_in("a", &entry("sh"), &here).is_some(), "one that is on PATH is offered");
        assert!(parse_desktop_in("a", &entry("/bin/sh"), &here).is_some(), "so is one named by its full path");
        assert!(parse_desktop_in("a", &entry("/nowhere/at/all"), &here).is_none());
        assert!(parse_desktop_in("a", &entry(""), &here).is_some(), "and an entry that does not name one is left alone");
    }

    #[test]
    fn parses_an_entry_and_cleans_exec() {
        let text = "[Desktop Entry]\nType=Application\nName=Firefox\nComment=Browse the web\nExec=firefox %u --new-window\nIcon=firefox\n[Desktop Action new]\nName=New window\nExec=firefox --new\n";
        let a = parse_desktop("firefox", text).unwrap();
        assert_eq!(a.name, "Firefox");
        assert_eq!(a.comment, "Browse the web");
        assert_eq!(a.exec, "firefox --new-window");
        assert_eq!(a.icon, "firefox");
        assert!(!a.terminal);
    }

    #[test]
    fn hidden_and_non_apps_are_skipped() {
        assert!(parse_desktop("x", "[Desktop Entry]\nName=X\nExec=x\nNoDisplay=true\n").is_none());
        assert!(parse_desktop("x", "[Desktop Entry]\nName=X\nExec=x\nHidden=true\n").is_none());
        assert!(parse_desktop("x", "[Desktop Entry]\nType=Link\nName=X\nExec=x\n").is_none());
        assert!(parse_desktop("x", "[Desktop Entry]\nType=Application\nName=X\n").is_none());
    }

    #[test]
    fn generic_name_fills_a_missing_comment() {
        let a = parse_desktop("x", "[Desktop Entry]\nName=X\nGenericName=Editor\nExec=x %F\nTerminal=true\n").unwrap();
        assert_eq!(a.comment, "Editor");
        assert!(a.terminal);
        assert_eq!(a.exec, "x");
    }

    #[test]
    fn a_startup_wm_class_is_kept_so_a_window_can_find_its_entry() {
        let a = parse_desktop("claude", "[Desktop Entry]\nName=Claude\nExec=claude\nIcon=claude-desktop\nStartupWMClass=com.anthropic.Claude\n").unwrap();
        assert_eq!(a.wm_class, "com.anthropic.Claude");
        assert_eq!(parse_desktop("x", "[Desktop Entry]\nName=X\nExec=x\n").unwrap().wm_class, "");
    }

    #[test]
    fn clean_exec_keeps_literal_percent() {
        assert_eq!(clean_exec("prog %% %f  arg"), "prog % arg");
    }

}
