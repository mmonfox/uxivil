
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub time_format: String,
    pub date_format: String,
    pub peek_volume_ms: u64,
    pub peek_layout_ms: u64,
    pub peek_media_ms: u64,
    pub idle_close_s: u64,
    pub lock_after_min: u64,
    pub suspend_after_min: u64,
    pub night_from: u64,
    pub night_until: u64,
    pub quiet_from: u64,
    pub quiet_until: u64,
    pub output: String,
    pub tile_columns: usize,
    pub wallpaper_dir: String,
    pub anim_scale: f32,
    pub calendar_order: String,
    pub hidden_calendars: String,
    pub last_calendar: String,
    pub position: String,
    pub apps_view: String,
    pub files_view: String,
    pub theme: String,
    pub accent: String,
}

impl Config {
    pub fn at_bottom(&self) -> bool {
        self.position == "bottom"
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            time_format: "%H:%M".into(),
            date_format: "%Y-%m-%d".into(),
            peek_volume_ms: 2200,
            peek_layout_ms: 1800,
            peek_media_ms: 3400,
            idle_close_s: 8,
            lock_after_min: 0,
            suspend_after_min: 0,
            night_from: 24,
            night_until: 7,
            quiet_from: 24,
            quiet_until: 7,
            output: String::new(),
            tile_columns: 4,
            wallpaper_dir: String::new(),
            anim_scale: 1.0,
            calendar_order: String::new(),
            hidden_calendars: String::new(),
            last_calendar: String::new(),
            position: "top".into(),
            apps_view: GRID.into(),
            files_view: GRID.into(),
            theme: THEMES[0].into(),
            accent: ACCENTS[0].into(),
        }
    }
}

pub const TIME_FORMATS: [&str; 3] = ["%H:%M", "%H:%M:%S", "%I:%M %p"];
pub const DATE_FORMATS: [&str; 3] = ["%Y-%m-%d", "%d.%m.%Y", "%a %d %b"];
pub const POSITIONS: [&str; 2] = ["top", "bottom"];
pub const GRID: &str = "grid";
pub const LIST: &str = "list";
pub const VIEWS: [&str; 2] = [GRID, LIST];
pub const THEMES: [&str; 2] = ["dark", "light"];
pub const ACCENTS: [&str; 6] = ["violet", "blue", "green", "amber", "pink", "lime"];
pub const ACCENT_WALLPAPER: &str = "wallpaper";

pub const KEYS: [&str; 24] = [
    "time_format",
    "date_format",
    "peek_volume_ms",
    "peek_layout_ms",
    "peek_media_ms",
    "idle_close_s",
    "lock_after_min",
    "suspend_after_min",
    "night_from",
    "night_until",
    "quiet_from",
    "quiet_until",
    "output",
    "tile_columns",
    "wallpaper_dir",
    "anim_scale",
    "calendar_order",
    "hidden_calendars",
    "last_calendar",
    "position",
    "apps_view",
    "files_view",
    "theme",
    "accent",
];

fn one_of(key: &str, value: String, allowed: &[&str], field: &mut String) {
    match allowed.contains(&value.as_str()) {
        true => *field = value,
        false => tracing::warn!(value, allowed = allowed.join(" or "), "{key} is not one of the values it takes"),
    }
}

pub fn names(list: &str) -> Vec<String> {
    list.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()
}

pub fn joined(list: &[String]) -> String {
    list.join(", ")
}

fn process_env(key: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(key)
}

fn home_opt_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    env("HOME").map(PathBuf::from)
}

fn home_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    home_opt_from(env).unwrap_or_else(std::env::temp_dir)
}

fn config_home_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    env("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home_from(env).join(".config"))
}

fn data_home_opt_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    env("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home_opt_from(env).map(|h| h.join(".local/share")))
}

fn data_home_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    data_home_opt_from(env).unwrap_or_else(|| home_from(env).join(".local/share"))
}

fn state_home_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    env("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home_from(env).join(".local/state"))
}

fn cache_home_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    env("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| home_opt_from(env).map(|h| h.join(".cache"))).unwrap_or_else(std::env::temp_dir)
}

fn runtime_dir_from(env: &impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    env("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

pub fn runtime_dir() -> PathBuf {
    runtime_dir_from(&process_env)
}

pub fn home_opt() -> Option<PathBuf> {
    home_opt_from(&process_env)
}

pub fn home() -> PathBuf {
    home_from(&process_env)
}

pub fn config_home() -> PathBuf {
    config_home_from(&process_env)
}

pub fn data_home_opt() -> Option<PathBuf> {
    data_home_opt_from(&process_env)
}

pub fn data_home() -> PathBuf {
    data_home_from(&process_env)
}

pub fn state_home() -> PathBuf {
    state_home_from(&process_env)
}

pub fn cache_slug(text: &str) -> String {
    let mut out: String = text.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    out.truncate(40);
    format!("{out}-{:x}", fingerprint(text))
}

pub fn fingerprint(data: impl AsRef<[u8]>) -> u64 {
    let mut hash: u64 = 1469598103934665603;
    for b in data.as_ref() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

pub fn cache_home() -> PathBuf {
    cache_home_from(&process_env)
}

pub fn data_dirs_raw() -> std::ffi::OsString {
    std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into())
}

pub fn config_path(name: &str) -> PathBuf {
    config_home().join("uxivil").join(name)
}

pub fn state_path(name: &str) -> PathBuf {
    state_home().join("uxivil").join(name)
}

pub fn path() -> PathBuf {
    config_path("config")
}

pub fn load() -> Config {
    parse(&std::fs::read_to_string(path()).unwrap_or_default())
}

fn number(value: &str, slot: &mut u64) {
    match value.parse() {
        Ok(v) => *slot = v,
        Err(_) => tracing::warn!(value, "config value is not a number"),
    }
}

fn parse(text: &str) -> Config {
    let mut cfg = Config::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = unquoted(value.trim());
        if value.is_empty() {
            continue;
        }
        match key.trim() {
            "time_format" => cfg.time_format = value,
            "date_format" => cfg.date_format = value,
            "peek_volume_ms" => number(&value, &mut cfg.peek_volume_ms),
            "peek_layout_ms" => number(&value, &mut cfg.peek_layout_ms),
            "peek_media_ms" => number(&value, &mut cfg.peek_media_ms),
            "idle_close_s" => number(&value, &mut cfg.idle_close_s),
            "lock_after_min" => number(&value, &mut cfg.lock_after_min),
            "suspend_after_min" => number(&value, &mut cfg.suspend_after_min),
            "night_from" => number(&value, &mut cfg.night_from),
            "night_until" => number(&value, &mut cfg.night_until),
            "quiet_from" => number(&value, &mut cfg.quiet_from),
            "quiet_until" => number(&value, &mut cfg.quiet_until),
            "output" => cfg.output = value,
            "wallpaper_dir" => cfg.wallpaper_dir = value,
            "calendar_order" => cfg.calendar_order = value,
            "hidden_calendars" => cfg.hidden_calendars = value,
            "last_calendar" => cfg.last_calendar = value,
            "position" => one_of(key, value, &POSITIONS, &mut cfg.position),
            "apps_view" => one_of(key, value, &VIEWS, &mut cfg.apps_view),
            "files_view" => one_of(key, value, &VIEWS, &mut cfg.files_view),
            "theme" => one_of(key, value, &THEMES, &mut cfg.theme),
            "accent" => {
                let mut allowed = ACCENTS.to_vec();
                allowed.push(ACCENT_WALLPAPER);
                one_of(key, value, &allowed, &mut cfg.accent)
            }
            "anim_scale" => match value.parse::<f32>() {
                Ok(v) if v >= 0.0 => cfg.anim_scale = v.min(20.0),
                _ => tracing::warn!(value, "anim_scale must not be negative"),
            },
            "tile_columns" => {
                let mut n = cfg.tile_columns as u64;
                number(&value, &mut n);
                cfg.tile_columns = n.clamp(3, 6) as usize;
            }
            other => tracing::warn!(key = other, "unknown config key"),
        }
    }
    cfg
}

pub fn layout_state(name: &str) -> Vec<String> {
    std::fs::read_to_string(state_path(name)).map(|s| s.lines().map(str::to_string).collect()).unwrap_or_default()
}

pub fn adopt_state(older: &str, name: &str) {
    let (from, to) = (state_path(older), state_path(name));
    if to.exists() || !from.exists() {
        return;
    }
    if let Err(e) = std::fs::rename(&from, &to) {
        tracing::warn!(error = %e, older, name, "could not carry a layout over to its new name");
    }
}

pub async fn reset_layout(names: Vec<String>) {
    for name in names {
        crate::store::remove(state_path(&name)).await;
    }
}

pub async fn save_state(name: &str, lines: Vec<String>) {
    crate::store::write(state_path(name), lines.join("\n")).await;
}

fn quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn unquoted(value: &str) -> String {
    let Some(body) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else { return value.trim_matches('"').to_string() };
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            _ => out.push(c),
        }
    }
    out
}

pub fn written(cfg: &Config, key: &str) -> String {
    match key {
        "time_format" => quoted(&cfg.time_format),
        "date_format" => quoted(&cfg.date_format),
        "peek_volume_ms" => cfg.peek_volume_ms.to_string(),
        "peek_layout_ms" => cfg.peek_layout_ms.to_string(),
        "peek_media_ms" => cfg.peek_media_ms.to_string(),
        "idle_close_s" => cfg.idle_close_s.to_string(),
        "lock_after_min" => cfg.lock_after_min.to_string(),
        "suspend_after_min" => cfg.suspend_after_min.to_string(),
        "night_from" => cfg.night_from.to_string(),
        "night_until" => cfg.night_until.to_string(),
        "quiet_from" => cfg.quiet_from.to_string(),
        "quiet_until" => cfg.quiet_until.to_string(),
        "output" => quoted(&cfg.output),
        "tile_columns" => cfg.tile_columns.to_string(),
        "wallpaper_dir" => quoted(&cfg.wallpaper_dir),
        "calendar_order" => quoted(&cfg.calendar_order),
        "hidden_calendars" => quoted(&cfg.hidden_calendars),
        "last_calendar" => quoted(&cfg.last_calendar),
        "position" => quoted(&cfg.position),
        "apps_view" => quoted(&cfg.apps_view),
        "files_view" => quoted(&cfg.files_view),
        "theme" => quoted(&cfg.theme),
        "accent" => quoted(&cfg.accent),
        _ => format!("{}", cfg.anim_scale),
    }
}

fn key_of(line: &str) -> Option<&'static str> {
    let name = line.split('#').next()?.split_once('=')?.0.trim().to_string();
    KEYS.into_iter().find(|k| *k == name)
}

pub async fn save(cfg: Config) {
    crate::store::update(path(), move |text| Some(rewrite(&text, &cfg))).await;
}

fn rewrite(text: &str, cfg: &Config) -> String {
    let mut done: Vec<&str> = Vec::new();
    let mut out = String::new();
    for line in text.lines() {
        match key_of(line) {
            Some(k) if done.contains(&k) => {}
            Some(k) => {
                done.push(k);
                out.push_str(&format!("{k} = {}\n", written(cfg, k)));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    let base = Config::default();
    for k in KEYS {
        if !done.contains(&k) && written(cfg, k) != written(&base, k) {
            out.push_str(&format!("{k} = {}\n", written(cfg, k)));
        }
    }
    out
}

pub async fn set(key: &str, value: &str) {
    let (key, value) = (key.to_string(), value.to_string());
    crate::store::update(path(), move |text| Some(replaced(&text, &key, &value))).await;
}

fn replaced(text: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut done = false;
    for line in text.lines() {
        let is_key = line.split('#').next().unwrap_or("").split_once('=').is_some_and(|(k, _)| k.trim() == key);
        if is_key && !done {
            out.push_str(&format!("{key} = {value}\n"));
            done = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !done {
        out.push_str(&format!("{key} = {value}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_order_is_empty_until_one_is_dragged_and_survives_a_rewrite() {
        assert_eq!(Config::default().calendar_order, "");
        assert_eq!(parse("").calendar_order, "", "a config without the key leaves the calendars in their found order");
        let cfg = Config { calendar_order: "Work, Local".into(), hidden_calendars: "Birthdays, Holidays".into(), last_calendar: "Work".into(), ..Default::default() };
        let text = rewrite("# mine\ntile_columns = 5\n", &cfg);
        let back = parse(&text);
        assert_eq!(names(&back.calendar_order), ["Work", "Local"], "{text}");
        assert_eq!(names(&back.hidden_calendars), ["Birthdays", "Holidays"]);
        assert_eq!(back.last_calendar, "Work", "the calendar last written to is a name in the file, not a place in the order");
        assert_eq!(Config::default().last_calendar, "", "nothing written yet means the machine's own calendar");
        assert!(text.contains("# mine"), "an unknown line is kept: {text}");
        assert_eq!(back.tile_columns, cfg.tile_columns, "a key already in the file is rewritten in place from the config");
        assert_eq!(rewrite(&text, &Config::default()).matches("calendar_order").count(), 1, "one line per key");
        assert_eq!(parse(&rewrite(&text, &Config::default())).calendar_order, "", "clearing the order rewrites the line");
        assert_eq!(joined(&names("a ,, b")), "a, b");
    }

    fn fake_env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        move |key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| std::ffi::OsString::from(v))
    }

    #[test]
    fn every_xdg_home_falls_back_under_home_when_unset() {
        let env = fake_env(&[("HOME", "/home/fallback-test")]);
        assert_eq!(home_from(&env), PathBuf::from("/home/fallback-test"));
        assert_eq!(config_home_from(&env), PathBuf::from("/home/fallback-test/.config"));
        assert_eq!(data_home_from(&env), PathBuf::from("/home/fallback-test/.local/share"));
        assert_eq!(state_home_from(&env), PathBuf::from("/home/fallback-test/.local/state"));
        assert_eq!(cache_home_from(&env), PathBuf::from("/home/fallback-test/.cache"));

        let with_data = fake_env(&[("HOME", "/home/fallback-test"), ("XDG_DATA_HOME", "/custom/data")]);
        assert_eq!(data_home_from(&with_data), PathBuf::from("/custom/data"));
        assert_eq!(data_home_opt_from(&with_data), Some(PathBuf::from("/custom/data")));
        assert_eq!(data_home_opt_from(&env), Some(PathBuf::from("/home/fallback-test/.local/share")));
    }

    #[test]
    fn home_opt_is_none_and_home_uses_temp_dir_when_unset() {
        let env = fake_env(&[]);
        assert_eq!(home_opt_from(&env), None);
        assert_eq!(home_from(&env), std::env::temp_dir());
    }

    #[test]
    fn the_runtime_dir_falls_back_to_temp_dir_when_unset() {
        assert_eq!(runtime_dir_from(&fake_env(&[("XDG_RUNTIME_DIR", "/run/user/1000")])), PathBuf::from("/run/user/1000"));
        assert_eq!(runtime_dir_from(&fake_env(&[("HOME", "/home/fallback-test")])), std::env::temp_dir());
    }

    #[tokio::test]
    async fn set_replaces_or_appends_a_key() {
        let dir = std::env::temp_dir().join(format!("uxivil-cfg-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        set("wallpaper_dir", "/a").await;
        assert_eq!(load().wallpaper_dir, "/a");
        set("wallpaper_dir", "/b").await;
        assert_eq!(load().wallpaper_dir, "/b");
        assert_eq!(std::fs::read_to_string(path()).unwrap().matches("wallpaper_dir").count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_dashboard_file_round_trips_one_name_per_line() {
        let dir = std::env::temp_dir().join(format!("uxivil-state-{}", std::process::id()));
        std::env::set_var("XDG_STATE_HOME", &dir);
        let saved = ["tiles", "dashboard", "island"];
        assert!(saved.iter().all(|n| layout_state(n).is_empty()), "a missing file reads as no saved order");
        let names: Vec<String> = ["tiles", "-mic", "volume"].iter().map(|s| s.to_string()).collect();
        for n in saved {
            save_state(n, names.clone()).await;
        }
        assert_eq!(layout_state("dashboard"), names);
        assert_eq!(std::fs::read_to_string(state_path("dashboard")).unwrap(), "tiles\n-mic\nvolume");
        let all: Vec<String> = saved.iter().map(|s| s.to_string()).collect();
        reset_layout(all.clone()).await;
        assert!(saved.iter().all(|n| layout_state(n).is_empty()), "a reset leaves no saved order behind");
        reset_layout(all).await;
        assert!(layout_state("dashboard").is_empty(), "resetting twice is not an error");
        save_state("old", names.clone()).await;
        adopt_state("old", "new");
        assert_eq!(layout_state("new"), names, "a layout saved under its old name loads under its new one");
        assert!(layout_state("old").is_empty(), "and is not left behind to be carried over a second time");
        save_state("old", vec!["clock".to_string()]).await;
        adopt_state("old", "new");
        assert_eq!(layout_state("new"), names, "a layout already under the new name is never overwritten");
        adopt_state("never-was", "elsewhere");
        assert!(layout_state("elsewhere").is_empty(), "nothing to carry over is not an error");
        reset_layout(vec!["old".to_string(), "new".to_string()]).await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_animation_scale_defaults_to_one_and_rejects_junk() {
        assert_eq!(parse("").anim_scale, 1.0);
        assert_eq!(parse("anim_scale = 4\n").anim_scale, 4.0);
        assert_eq!(parse("anim_scale = 0\n").anim_scale, 0.0, "zero is the off switch, not junk");
        assert_eq!(parse("anim_scale = -2\n").anim_scale, 1.0);
        assert_eq!(parse("anim_scale = slow\n").anim_scale, 1.0);
        assert_eq!(parse("anim_scale = 500\n").anim_scale, 20.0);
    }

    #[test]
    fn tile_columns_are_clamped() {
        assert_eq!(parse("tile_columns = 9\n").tile_columns, 6);
        assert_eq!(parse("tile_columns = 1\n").tile_columns, 3);
        assert_eq!(parse("tile_columns = 5\n").tile_columns, 5);
        assert_eq!(parse("tile_columns = x\n").tile_columns, 4);
    }

    #[test]
    fn empty_or_broken_input_keeps_the_defaults() {
        assert_eq!(parse(""), Config::default());
        assert_eq!(parse("nonsense\n= \ntime_format =\n"), Config::default());
        assert_eq!(parse("# date_format = %d/%m\n"), Config::default());
    }

    #[test]
    fn a_rewrite_keeps_comments_and_unknown_keys_and_round_trips() {
        let before = "# my shell\nfavourite_biscuit = hobnob\ntime_format = \"%H:%M\"\n\n# the peek holds\npeek_media_ms = 3400\n";
        let cfg = Config { time_format: "%I:%M %p".into(), peek_media_ms: 5000, tile_columns: 5, anim_scale: 0.0, ..Default::default() };
        let after = rewrite(before, &cfg);
        assert!(after.contains("# my shell"), "{after}");
        assert!(after.contains("favourite_biscuit = hobnob"), "{after}");
        assert!(after.contains("# the peek holds"), "{after}");
        assert!(after.contains("time_format = \"%I:%M %p\""), "{after}");
        assert!(after.contains("peek_media_ms = 5000"), "{after}");
        assert!(after.contains("tile_columns = 5"), "{after}");
        assert!(after.contains("anim_scale = 0"), "{after}");
        assert!(!after.contains("output"), "a key left at its default is not written: {after}");
        assert_eq!(parse(&after), cfg);
        assert_eq!(rewrite(&after, &cfg), after, "rewriting twice changes nothing");
    }

    #[test]
    fn a_quote_or_a_backslash_in_a_path_survives_a_rewrite() {
        let cfg = Config { wallpaper_dir: r#"/home/user/wall "best" \ pics"#.into(), output: "DP-\"1\"".into(), ..Config::default() };
        let after = rewrite("", &cfg);
        assert!(after.contains(r#"wallpaper_dir = "/home/user/wall \"best\" \\ pics""#), "{after}");
        assert_eq!(parse(&after), cfg);
        assert_eq!(rewrite(&after, &cfg), after, "rewriting twice changes nothing");
    }

    #[test]
    fn a_rewrite_replaces_a_key_in_place_and_drops_its_duplicates() {
        let cfg = Config { idle_close_s: 30, ..Config::default() };
        let after = rewrite("idle_close_s = 8\nkeep_me = yes\nidle_close_s = 99\n", &cfg);
        assert_eq!(after, "idle_close_s = 30\nkeep_me = yes\n");
        assert_eq!(parse(&after).idle_close_s, 30);
    }

    #[test]
    fn every_field_survives_a_rewrite_of_an_empty_file() {
        let cfg = Config {
            time_format: "%I:%M %p".into(),
            date_format: "%a %d %b".into(),
            peek_volume_ms: 500,
            peek_layout_ms: 10_000,
            peek_media_ms: 0,
            idle_close_s: 120,
            lock_after_min: 15,
            suspend_after_min: 30,
            night_from: 21,
            night_until: 6,
            quiet_from: 23,
            quiet_until: 8,
            output: "DP-1".into(),
            tile_columns: 6,
            wallpaper_dir: "/home/user/pics/wall".into(),
            anim_scale: 20.0,
            calendar_order: "Work, Local".into(),
            hidden_calendars: "Birthdays".into(),
            last_calendar: "Work".into(),
            position: "bottom".into(),
            apps_view: LIST.into(),
            files_view: LIST.into(),
            theme: "light".into(),
            accent: "blue".into(),
        };
        assert_eq!(parse(&rewrite("", &cfg)), cfg);
    }

    #[test]
    fn a_theme_is_dark_or_light_and_an_accent_is_one_of_a_fixed_set_and_anything_else_is_ignored() {
        let fresh = Config::default();
        assert_eq!((fresh.theme.as_str(), fresh.accent.as_str()), ("dark", "violet"), "the current look is the default, pixel for pixel");
        assert_eq!(parse("theme = light\n").theme, "light");
        assert_eq!(parse("theme = sideways\n").theme, "dark", "a theme the shell cannot draw is refused, not stored");
        assert_eq!(parse("accent = green\n").accent, "green");
        assert_eq!(parse("accent = chartreuse\n").accent, "violet", "an accent outside the fixed set is refused, not stored");
        assert_eq!(parse("accent = wallpaper\n").accent, "wallpaper", "wallpaper is the seventh valid accent, not a theme");
        assert_eq!(THEMES.len(), 2);
        assert_eq!(ACCENTS.len(), 6);
        assert_eq!(crate::color::ACCENT_DARK.len(), ACCENTS.len(), "every tested accent has a hue a wallpaper can be matched against");
    }

    #[test]
    fn a_page_is_shown_as_a_grid_until_it_is_asked_for_a_list_and_nonsense_is_ignored() {
        let fresh = Config::default();
        assert_eq!((fresh.apps_view.as_str(), fresh.files_view.as_str()), (GRID, GRID), "both pages start as grids");
        let asked = parse("apps_view = \"list\"\nfiles_view = \"sideways\"\n");
        assert_eq!(asked.apps_view, LIST, "a value the page takes is kept");
        assert_eq!(asked.files_view, GRID, "one it does not take leaves the page as it was");
    }

    #[test]
    fn the_position_is_one_of_the_two_edges_and_anything_else_is_ignored() {
        assert!(!Config::default().at_bottom(), "the bar starts at the top");
        assert!(parse("position = bottom\n").at_bottom());
        assert!(!parse("position = sideways\n").at_bottom(), "a value the shell cannot dock to is refused, not stored");
        assert_eq!(POSITIONS.len(), 2);
    }

    #[test]
    fn reads_formats() {
        let c = parse("date_format = %d/%m/%Y\ntime_format=\"%I:%M %p\"  # 12 hour\n");
        assert_eq!(c.date_format, "%d/%m/%Y");
        assert_eq!(c.time_format, "%I:%M %p");
    }
}

