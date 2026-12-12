mod mono;

mod desktop;
mod icon;
mod search;

pub use desktop::{clean_exec, parse_desktop};
pub use icon::icon_for;
pub use search::{score, search};
pub use mono::mask;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub terminal: bool,
    pub icon: String,
    pub wm_class: String,
    pub icon_path: Option<PathBuf>,
    pub icon_rgba: Option<Icon>,
    pub mimes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub fn rasterize(path: &Path, size: u32) -> Option<Icon> {
    if path.extension().is_some_and(|e| e == "svg") {
        let data = std::fs::read(path).ok()?;
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
        let mut pix = resvg::tiny_skia::Pixmap::new(size, size)?;
        let s = tree.size();
        let k = (size as f32 / s.width()).min(size as f32 / s.height());
        let dx = (size as f32 - s.width() * k) / 2.0;
        let dy = (size as f32 - s.height() * k) / 2.0;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k).post_translate(dx, dy), &mut pix.as_mut());
        return Some(Icon { w: size, h: size, rgba: pix.take() });
    }
    let img = image::open(path).ok()?;
    let img = if img.width() != size || img.height() != size { img.resize_exact(size, size, image::imageops::FilterType::Lanczos3) } else { img };
    let img = img.into_rgba8();
    Some(Icon { w: size, h: size, rgba: img.into_raw() })
}

pub(super) const RECENT_MAX: usize = 30;
pub const ICON_PX: u32 = 32;

fn app_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = crate::config::data_home_opt() {
        dirs.push(d.join("applications"));
    }
    for d in std::env::split_paths(&crate::config::data_dirs_raw()) {
        dirs.push(d.join("applications"));
    }
    dirs
}

fn read_dir_entries(dir: &Path, prefix: &str, out: &mut HashMap<String, App>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            read_dir_entries(&path, &format!("{prefix}{name}-"), out);
            continue;
        }
        let Some(stem) = name.strip_suffix(".desktop") else { continue };
        let id = format!("{prefix}{stem}");
        if out.contains_key(&id) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if let Some(app) = parse_desktop(&id, &text) {
            out.insert(id, app);
        }
    }
}

pub fn scan() -> Vec<App> {
    let mut map = HashMap::new();
    for d in app_dirs() {
        read_dir_entries(&d, "", &mut map);
    }
    let mut apps: Vec<App> = map.into_values().collect();
    for a in &mut apps {
        if !a.icon.is_empty() {
            a.icon_path = if a.icon.starts_with('/') { Some(PathBuf::from(&a.icon)) } else { crate::icon_theme::find(&a.icon, ICON_PX) };
            a.icon_rgba = icon_for(std::slice::from_ref(&a.icon), ICON_PX);
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

const RECENT: &str = "apps";

pub fn recent() -> Vec<String> {
    crate::mru::load(RECENT, RECENT_MAX)
}

pub fn remember(id: &str) {
    crate::mru::remember_soon(RECENT, id, RECENT_MAX, |l| Some(l.to_string()));
}

pub fn launch_command(app: &App, terminal: Option<&str>) -> String {
    match (app.terminal, terminal) {
        (true, Some(term)) => format!("{term} -e {}", app.exec),
        _ => app.exec.clone(),
    }
}

fn terminal() -> Option<String> {
    if let Some(chosen) = chosen_terminal() {
        return Some(chosen);
    }
    if let Some(t) = std::env::var_os("TERMINAL") {
        let t = t.to_string_lossy().to_string();
        if !t.is_empty() {
            return Some(t);
        }
    }
    ["tilix", "foot", "kitty", "alacritty", "wezterm", "ghostty", "xterm"].iter().find(|b| crate::poll::has_bin(b)).map(|s| s.to_string())
}

pub fn terminal_command(command: &str, terminal: Option<&str>) -> String {
    format!("{} -e {command}", terminal.unwrap_or(FALLBACK_TERMINAL))
}

pub const FALLBACK_TERMINAL: &str = "tilix";

pub fn run_terminal(command: &str) {
    spawn(&terminal_command(command, terminal().as_deref()));
}

pub fn launch(app: &App) {
    remember(&app.id);
    spawn(&launch_command(app, terminal().as_deref()));
}

fn spawn(cmd: &str) {
    let via_compositor = crate::hyprland::socket_dir().is_some() && crate::poll::has_bin("hyprctl");
    if via_compositor && crate::hyprland::exec(cmd) {
        return;
    }
    let _ = std::process::Command::new("setsid").args(["-f", "sh", "-c", cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

pub fn class_icon_names(class: &str, apps: &[App]) -> Vec<String> {
    let class = class.trim();
    if class.is_empty() {
        return Vec::new();
    }
    let mut names = vec![class.to_string(), class.to_lowercase()];
    let entry = apps
        .iter()
        .find(|a| !a.wm_class.is_empty() && a.wm_class.eq_ignore_ascii_case(class))
        .or_else(|| apps.iter().find(|a| a.name.eq_ignore_ascii_case(class)));
    if let Some(icon) = entry.map(|a| a.icon.clone()).filter(|i| !i.is_empty()) {
        names.push(icon);
    }
    let mut seen = Vec::new();
    names.retain(|n| !n.is_empty() && !seen.contains(n) && { seen.push(n.clone()); true });
    names
}

fn chosen_terminal() -> Option<String> {
    let id = crate::mimeapps::current(&crate::mimeapps::defaults(), crate::mimeapps::Role::Terminal)?;
    let app = scan().into_iter().find(|a| a.id == id)?;
    app.exec.split_whitespace().next().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, comment: &str) -> App {
        App { id: name.to_lowercase(), name: name.into(), comment: comment.into(), exec: name.to_lowercase(), terminal: false, icon: String::new(), wm_class: String::new(), icon_path: None, icon_rgba: None, mimes: Vec::new() }
    }

    fn classed(name: &str, wm_class: &str, icon: &str) -> App {
        App { wm_class: wm_class.into(), icon: icon.into(), ..app(name, "") }
    }

    #[test]
    fn a_window_class_is_tried_as_itself_then_lowercased_then_through_its_desktop_entry() {
        let apps = vec![classed("Claude", "com.anthropic.Claude", "claude-desktop"), classed("Firefox", "", "firefox")];
        assert_eq!(class_icon_names("com.anthropic.Claude", &apps), vec!["com.anthropic.Claude", "com.anthropic.claude", "claude-desktop"]);
        assert_eq!(class_icon_names("FIREFOX", &apps), vec!["FIREFOX", "firefox"], "the name match adds nothing the lowercased class did not already offer");
        assert_eq!(class_icon_names("firefox", &apps), vec!["firefox"], "a class that is already its own icon name is offered once");
        assert_eq!(class_icon_names("nothing-here", &apps), vec!["nothing-here"], "an unknown class falls through to the glyph");
        assert!(class_icon_names("  ", &apps).is_empty());
    }

    #[test]
    fn a_startup_wm_class_outranks_a_name_that_happens_to_match() {
        let apps = vec![classed("Term", "", "wrong-icon"), classed("Other", "Term", "right-icon")];
        assert_eq!(class_icon_names("term", &apps).last().map(String::as_str), Some("right-icon"));
    }

    #[test]
    fn terminal_apps_wrap_in_the_terminal() {
        let mut a = app("Htop", "");
        a.terminal = true;
        assert_eq!(launch_command(&a, Some("foot")), "foot -e htop");
        assert_eq!(launch_command(&a, None), "htop");
    }

    #[test]
    fn a_run_line_takes_the_users_terminal_or_falls_back() {
        assert_eq!(terminal_command("htop -d 5", Some("foot")), "foot -e htop -d 5");
        assert_eq!(terminal_command("htop", None), "tilix -e htop");
        assert_eq!(terminal_command("htop", None), format!("{FALLBACK_TERMINAL} -e htop"));
    }
}
