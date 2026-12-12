mod index;

pub use index::{DirSpec, DirType};
use index::{parse_index, read_ini_value, strip_quotes};

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn home_dir() -> Option<PathBuf> {
    crate::config::home_opt()
}

pub fn current_theme() -> String {
    if let Some(home) = home_dir() {
        let kdeglobals = home.join(".config/kdeglobals");
        if let Some(theme) = read_ini_value(&kdeglobals, "Icons", "Theme") {
            if !theme.is_empty() {
                return theme;
            }
        }
        for gtk in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
            let p = home.join(".config").join(gtk);
            if let Some(theme) = read_ini_value(&p, "Settings", "gtk-icon-theme-name") {
                if !theme.is_empty() {
                    return theme;
                }
            }
        }
    }

    if let Ok(output) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
    {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout);
            let theme = strip_quotes(s.trim());
            if !theme.is_empty() {
                return theme;
            }
        }
    }

    "hicolor".to_string()
}

fn xdg_data_home() -> PathBuf {
    crate::config::data_home_opt().unwrap_or_else(|| home_dir().unwrap_or_default().join(".local/share"))
}

fn xdg_data_dirs() -> Vec<PathBuf> {
    let v = crate::config::data_dirs_raw();
    let dirs: Vec<PathBuf> = std::env::split_paths(&v).collect();
    if dirs.is_empty() {
        vec![PathBuf::from("/usr/local/share"), PathBuf::from("/usr/share")]
    } else {
        dirs
    }
}

fn icon_base_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    dirs.push(xdg_data_home().join("icons"));
    if let Some(home) = home_dir() {
        dirs.push(home.join(".icons"));
    }
    for d in xdg_data_dirs() {
        dirs.push(d.join("icons"));
    }
    dirs
}

fn pixmaps_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = xdg_data_dirs().into_iter().map(|d| d.join("pixmaps")).collect();
    dirs.push(PathBuf::from("/usr/share/pixmaps"));
    dirs
}

struct Theme {
    roots: Vec<PathBuf>,
    dirs: Vec<DirSpec>,
}

fn load_theme(bases: &[PathBuf], name: &str) -> Option<(Theme, Vec<String>)> {
    let roots: Vec<PathBuf> = bases.iter().map(|b| b.join(name)).filter(|d| d.is_dir()).collect();
    let text = roots.iter().find_map(|r| fs::read_to_string(r.join("index.theme")).ok())?;
    let (dirs, inherits) = parse_index(&text);
    Some((Theme { roots, dirs }, inherits))
}

fn theme_chain(bases: &[PathBuf], start: &str) -> Vec<Theme> {
    let mut chain = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut queue = vec![start.to_string()];
    while let Some(name) = queue.pop() {
        if !visited.insert(name.clone()) {
            continue;
        }
        if let Some((theme, inherits)) = load_theme(bases, &name) {
            chain.push(theme);
            queue.extend(inherits.into_iter().rev());
        }
    }
    if !visited.contains("hicolor") {
        chain.extend(load_theme(bases, "hicolor").map(|(theme, _)| theme));
    }
    chain
}

fn get_theme_chain() -> &'static [Theme] {
    static CACHE: OnceLock<Vec<Theme>> = OnceLock::new();
    CACHE.get_or_init(|| theme_chain(&icon_base_dirs(), &current_theme()))
}

fn dir_size_distance(spec: &DirSpec, target: u32) -> i64 {
    match spec.kind {
        DirType::Fixed => (spec.size as i64 - target as i64).abs(),
        DirType::Scalable => {
            if target < spec.min_size {
                (spec.min_size as i64 - target as i64).abs()
            } else if target > spec.max_size {
                (target as i64 - spec.max_size as i64).abs()
            } else {
                0
            }
        }
        DirType::Threshold => {
            let t = spec.threshold as i64;
            if (target as i64) < (spec.size as i64 - t) {
                (spec.size as i64 - t) - target as i64
            } else if (target as i64) > (spec.size as i64 + t) {
                target as i64 - (spec.size as i64 + t)
            } else {
                0
            }
        }
    }
}

fn strip_icon_extension(name: &str) -> &str {
    for ext in [".png", ".svg", ".xpm"] {
        if let Some(stripped) = name.strip_suffix(ext) {
            return stripped;
        }
    }
    name
}

fn ext_priority(ext: &str) -> u8 {
    match ext {
        "svg" => 0,
        "png" => 1,
        "xpm" => 2,
        _ => 3,
    }
}

fn try_extensions(theme_dir: &Path, dir_path: &str, icon_name: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for ext in ["svg", "png", "xpm"] {
        let p = theme_dir.join(dir_path).join(format!("{icon_name}.{ext}"));
        if p.is_file() {
            candidates.push(p);
        }
    }
    candidates.sort_by_key(|p| ext_priority(p.extension().and_then(|e| e.to_str()).unwrap_or("")));
    candidates.into_iter().next()
}

fn select_best_dir(dirs: &[DirSpec], size: u32, apps_only: bool) -> Vec<&DirSpec> {
    let mut filtered: Vec<&DirSpec> = dirs
        .iter()
        .filter(|d| {
            if apps_only {
                d.path.contains("apps") || d.context.eq_ignore_ascii_case("Applications")
            } else {
                true
            }
        })
        .collect();
    filtered.sort_by_key(|d| dir_size_distance(d, size));
    filtered
}

fn lookup(chain: &[Theme], pixmaps: &[PathBuf], name: &str, size: u32) -> Option<PathBuf> {
    let icon_name = strip_icon_extension(name);
    for apps_only in [true, false] {
        for theme in chain {
            for spec in select_best_dir(&theme.dirs, size, apps_only) {
                if let Some(p) = theme.roots.iter().find_map(|root| try_extensions(root, &spec.path, icon_name)) {
                    return Some(p);
                }
            }
        }
    }
    pixmaps.iter().find_map(|dir| try_extensions(dir, "", icon_name))
}

pub fn find(name: &str, size: u32) -> Option<PathBuf> {
    let direct = Path::new(name);
    if direct.is_absolute() && direct.is_file() {
        return Some(direct.to_path_buf());
    }
    lookup(get_theme_chain(), &pixmaps_dirs(), name, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strip_extension_handles_known_exts() {
        assert_eq!(strip_icon_extension("firefox.png"), "firefox");
        assert_eq!(strip_icon_extension("firefox.svg"), "firefox");
        assert_eq!(strip_icon_extension("firefox.xpm"), "firefox");
        assert_eq!(strip_icon_extension("firefox"), "firefox");
        assert_eq!(strip_icon_extension("org.kde.dolphin"), "org.kde.dolphin");
    }

    #[test]
    fn fixed_distance_matches_exactly() {
        let spec = DirSpec {
            path: "48x48/apps".into(),
            size: 48,
            min_size: 48,
            max_size: 48,
            threshold: 2,
            kind: DirType::Fixed,
            context: "Applications".into(),
        };
        assert_eq!(dir_size_distance(&spec, 48), 0);
        assert_eq!(dir_size_distance(&spec, 32), 16);
    }

    #[test]
    fn scalable_distance_zero_within_range() {
        let spec = DirSpec {
            path: "scalable/apps".into(),
            size: 48,
            min_size: 16,
            max_size: 256,
            threshold: 2,
            kind: DirType::Scalable,
            context: "Applications".into(),
        };
        assert_eq!(dir_size_distance(&spec, 32), 0);
        assert_eq!(dir_size_distance(&spec, 8), 8);
        assert_eq!(dir_size_distance(&spec, 512), 256);
    }

    #[test]
    fn threshold_distance_zero_within_band() {
        let spec = DirSpec {
            path: "16x16/status".into(),
            size: 16,
            min_size: 16,
            max_size: 16,
            threshold: 2,
            kind: DirType::Threshold,
            context: "Status".into(),
        };
        assert_eq!(dir_size_distance(&spec, 16), 0);
        assert_eq!(dir_size_distance(&spec, 15), 0);
        assert_eq!(dir_size_distance(&spec, 10), 4);
    }

    #[test]
    fn select_best_dir_prefers_closest_size() {
        let (dirs, _) = parse_index(super::index::tests::SAMPLE_INDEX);
        let ordered = select_best_dir(&dirs, 32, true);
        assert_eq!(ordered[0].path, "scalable/apps");
    }

    #[test]
    fn ext_priority_orders_svg_png_xpm() {
        assert!(ext_priority("svg") < ext_priority("png"));
        assert!(ext_priority("png") < ext_priority("xpm"));
    }

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "uxivil-icon-theme-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        dir
    }

    #[test]
    fn try_extensions_prefers_svg_over_png() {
        let root = unique_temp_dir("ext");
        let dir_path = "48x48/apps";
        let full = root.join(dir_path);
        fs::create_dir_all(&full).unwrap();
        fs::write(full.join("firefox.png"), b"png").unwrap();
        fs::write(full.join("firefox.svg"), b"svg").unwrap();

        let found = try_extensions(&root, dir_path, "firefox");
        assert!(found.is_some());
        assert_eq!(found.unwrap().extension().unwrap(), "svg");

        fs::remove_dir_all(&root).unwrap();
    }

    fn theme(root: &Path, name: &str, index: Option<&str>, icons: &[(&str, &str)]) {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        if let Some(text) = index {
            fs::write(dir.join("index.theme"), text).unwrap();
        }
        for (sub, file) in icons {
            fs::create_dir_all(dir.join(sub)).unwrap();
            fs::write(dir.join(sub).join(file), b"x").unwrap();
        }
    }

    const HICOLOR: &str = "[Icon Theme]\nName=Hicolor\nDirectories=48x48/apps\n\n[48x48/apps]\nSize=48\nContext=Applications\nType=Fixed\n";
    const CHILD: &str = "[Icon Theme]\nName=Child\nInherits=hicolor\nDirectories=48x48/apps\n\n[48x48/apps]\nSize=48\nContext=Applications\nType=Fixed\n";

    #[test]
    fn a_theme_is_searched_in_every_base_dir_not_only_the_one_holding_its_index() {
        let root = unique_temp_dir("split");
        let (system, profile) = (root.join("system"), root.join("profile"));
        theme(&system, "hicolor", Some(HICOLOR), &[]);
        theme(&profile, "hicolor", None, &[("48x48/apps", "thunderbird.png")]);
        theme(&system, "child", Some(CHILD), &[]);
        theme(&profile, "child", None, &[("48x48/apps", "dolphin.svg")]);
        let bases = vec![system.clone(), profile.clone()];
        for (start, icon, wanted) in [
            ("hicolor", "thunderbird", profile.join("hicolor/48x48/apps/thunderbird.png")),
            ("child", "dolphin", profile.join("child/48x48/apps/dolphin.svg")),
            ("child", "thunderbird", profile.join("hicolor/48x48/apps/thunderbird.png")),
        ] {
            assert_eq!(lookup(&theme_chain(&bases, start), &[], icon, 48), Some(wanted), "{icon} in theme {start}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn of_two_base_dirs_with_the_same_icon_the_earlier_wins() {
        let root = unique_temp_dir("order");
        let (home, system) = (root.join("home"), root.join("system"));
        theme(&home, "hicolor", None, &[("48x48/apps", "app.png")]);
        theme(&system, "hicolor", Some(HICOLOR), &[("48x48/apps", "app.png")]);
        let found = lookup(&theme_chain(&[home.clone(), system], "hicolor"), &[], "app", 48);
        assert_eq!(found, Some(home.join("hicolor/48x48/apps/app.png")));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn pixmaps_are_searched_in_every_data_dir() {
        let root = unique_temp_dir("pixmaps");
        let (first, second) = (root.join("a/pixmaps"), root.join("b/pixmaps"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(second.join("legacy.xpm"), b"x").unwrap();
        assert_eq!(lookup(&[], &[first, second.clone()], "legacy", 48), Some(second.join("legacy.xpm")));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    #[ignore]
    fn ignore_real_lookup_smoke() {
        println!("current_theme = {}", current_theme());
        println!("find firefox 32 = {:?}", find("firefox", 32));
        println!("find org.kde.dolphin 32 = {:?}", find("org.kde.dolphin", 32));
    }
}
