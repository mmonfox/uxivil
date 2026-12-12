
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Notify};
use zbus::zvariant::OwnedObjectPath;
use zbus::Proxy;

use crate::bus::ManagedObjects;
use crate::poll::{cmd, has_bin, read_sys};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockBackend {
    Hyprlock,
    Swaylock,
    Gtklock,
    Waylock,
}

fn lock_backend(hyprlock: bool, swaylock: bool, gtklock: bool, waylock: bool) -> Option<LockBackend> {
    if hyprlock {
        Some(LockBackend::Hyprlock)
    } else if swaylock {
        Some(LockBackend::Swaylock)
    } else if gtklock {
        Some(LockBackend::Gtklock)
    } else if waylock {
        Some(LockBackend::Waylock)
    } else {
        None
    }
}

fn chosen_lock_backend() -> Option<LockBackend> {
    lock_backend(has_bin("hyprlock"), has_bin("swaylock"), has_bin("gtklock"), has_bin("waylock"))
}

pub fn lock_available() -> bool {
    chosen_lock_backend().is_some()
}

pub async fn lock() {
    match chosen_lock_backend() {
        Some(LockBackend::Hyprlock) => {
            let _ = tokio::process::Command::new("hyprlock").spawn();
        }
        Some(LockBackend::Swaylock) => {
            let _ = tokio::process::Command::new("swaylock").arg("-f").spawn();
        }
        Some(LockBackend::Gtklock) => {
            let _ = tokio::process::Command::new("gtklock").arg("-d").spawn();
        }
        Some(LockBackend::Waylock) => {
            let _ = tokio::process::Command::new("waylock").spawn();
        }
        None => {}
    }
}
pub async fn suspend() { let _ = cmd("systemctl", &["suspend"]).await; }
pub async fn reboot() { let _ = cmd("systemctl", &["reboot"]).await; }
pub async fn poweroff() { let _ = cmd("systemctl", &["poweroff"]).await; }

pub fn uptime() -> String {
    let secs = read_sys("/proc/uptime").and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    crate::clock::uptime_text(secs)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Airplane {
    pub available: bool,
    pub on: bool,
}

static AIR_KICK: OnceLock<Arc<Notify>> = OnceLock::new();
static WAS_ON: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn radios() -> Vec<(String, bool)> {
    let Ok(dir) = std::fs::read_dir("/sys/class/rfkill") else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let p = e.path().to_string_lossy().to_string();
            let ty = read_sys(&format!("{p}/type"))?;
            let blocked = read_sys(&format!("{p}/soft")).as_deref() == Some("1");
            Some((ty, blocked))
        })
        .collect()
}

pub fn airplane(radios: &[(String, bool)]) -> Airplane {
    Airplane { available: !radios.is_empty(), on: !radios.is_empty() && radios.iter().all(|(_, blocked)| *blocked) }
}

pub fn spawn_airplane() -> watch::Receiver<Airplane> {
    let (rx, kick) = crate::poll::spawn_kickable(Duration::from_secs(3), || async { airplane(&radios()) });
    let _ = AIR_KICK.set(kick);
    rx
}

pub async fn set_airplane(on: bool) {
    if on {
        let mut on_types: Vec<String> = radios().into_iter().filter(|(_, b)| !b).map(|(t, _)| t).collect();
        on_types.sort();
        on_types.dedup();
        *crate::lock::held(&WAS_ON) = on_types;
        let _ = cmd("rfkill", &["block", "all"]).await;
    } else {
        let restore = std::mem::take(&mut *crate::lock::held(&WAS_ON));
        if restore.is_empty() {
            let _ = cmd("rfkill", &["unblock", "wlan"]).await;
        } else {
            for t in restore {
                let _ = cmd("rfkill", &["unblock", &t]).await;
            }
        }
    }
    if let Some(k) = AIR_KICK.get() { k.notify_one(); }
    crate::network::kick();
    crate::bluetooth::kick();
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NightLight {
    pub available: bool,
    pub on: bool,
}

static NIGHT: Mutex<bool> = Mutex::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NightBackend {
    Hyprsunset,
    Gammastep,
}

fn night_backend(hyprsunset: bool, gammastep: bool) -> Option<NightBackend> {
    if hyprsunset {
        Some(NightBackend::Hyprsunset)
    } else if gammastep {
        Some(NightBackend::Gammastep)
    } else {
        None
    }
}

fn chosen_night_backend() -> Option<NightBackend> {
    night_backend(has_bin("hyprsunset"), has_bin("gammastep"))
}

pub fn night_light() -> NightLight {
    NightLight { available: chosen_night_backend().is_some(), on: *crate::lock::held(&NIGHT) }
}

pub async fn set_night_light(on: bool) {
    *crate::lock::held(&NIGHT) = on;
    match chosen_night_backend() {
        Some(NightBackend::Hyprsunset) => {
            let _ = cmd("hyprctl", &["hyprsunset", "temperature", if on { "4200" } else { "6500" }]).await;
        }
        Some(NightBackend::Gammastep) => {
            let _ = if on { cmd("gammastep", &["-O", "4200"]).await } else { cmd("gammastep", &["-x"]).await };
        }
        None => {}
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Backlight {
    pub available: bool,
    pub percent: u8,
}

fn backlight_dir() -> Option<String> {
    std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next().map(|e| e.path().to_string_lossy().to_string())
}

pub fn percent(cur: f32, max: f32) -> u8 {
    match max > 0.0 {
        true => (cur / max * 100.0).round().clamp(0.0, 100.0) as u8,
        false => 0,
    }
}

const LUMEN: &str = "dev.lumen.Displays";
const LUMEN_ROOT: &str = "/dev/lumen/Displays";
const LUMEN_DISPLAY: &str = "dev.lumen.Display1";

enum Panel {
    Own(String),
    Lumen(OwnedObjectPath, u8),
}

async fn panel() -> Option<Panel> {
    if let Some(dir) = backlight_dir() {
        return Some(Panel::Own(dir));
    }
    let conn = crate::bus::session().await?;
    let displays = Proxy::new(&conn, LUMEN, LUMEN_ROOT, "org.freedesktop.DBus.ObjectManager").await.ok()?;
    match displays.call("GetManagedObjects", &()).await {
        Ok(objects) => lumen_display(&objects).map(|(path, level)| Panel::Lumen(path, level)),
        Err(e) => {
            crate::bus::forget_broken_session(&e).await;
            None
        }
    }
}

pub fn lumen_display(objects: &ManagedObjects) -> Option<(OwnedObjectPath, u8)> {
    objects
        .iter()
        .filter_map(|(path, interfaces)| {
            let level = crate::bus::property::<i32>(interfaces.get(LUMEN_DISPLAY)?, "Brightness")?;
            u8::try_from(level).ok().filter(|l| *l <= 100).map(|l| (path.clone(), l))
        })
        .min_by(|a, b| a.0.as_str().cmp(b.0.as_str()))
}

pub fn spawn_backlight() -> watch::Receiver<Backlight> {
    crate::poll::spawn(Duration::from_secs(3), || async {
        match panel().await {
            Some(Panel::Own(d)) => {
                let read = |name: &str| read_sys(&format!("{d}/{name}")).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                Backlight { available: true, percent: percent(read("brightness"), read("max_brightness")) }
            }
            Some(Panel::Lumen(_, level)) => Backlight { available: true, percent: level },
            None => Backlight::default(),
        }
    })
}

pub async fn set_backlight(percent: u8) {
    let percent = percent.min(100);
    match panel().await {
        Some(Panel::Own(_)) if has_bin("brightnessctl") => {
            let _ = cmd("brightnessctl", &["-q", "set", &format!("{percent}%")]).await;
        }
        Some(Panel::Lumen(path, _)) => {
            let Some(conn) = crate::bus::session().await else { return };
            if let Ok(display) = Proxy::new(&conn, LUMEN, path, LUMEN_DISPLAY).await {
                let _ = display.set_property("Brightness", i32::from(percent)).await;
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotBackend {
    Hyprshot,
    GrimSlurp,
}

fn shot_backend(hyprshot: bool, grim: bool, slurp: bool) -> Option<ShotBackend> {
    if hyprshot {
        Some(ShotBackend::Hyprshot)
    } else if grim && slurp {
        Some(ShotBackend::GrimSlurp)
    } else {
        None
    }
}

fn chosen_shot_backend() -> Option<ShotBackend> {
    shot_backend(has_bin("hyprshot"), has_bin("grim"), has_bin("slurp"))
}

pub fn screenshot_available() -> bool {
    chosen_shot_backend().is_some()
}

pub const SCREENSHOT_REGION: [&str; 4] = ["-m", "region", "--freeze", "--clipboard-only"];

pub async fn screenshot_region() {
    tokio::time::sleep(Duration::from_millis(320)).await;
    match chosen_shot_backend() {
        Some(ShotBackend::Hyprshot) => {
            let _ = tokio::process::Command::new("hyprshot").args(SCREENSHOT_REGION).spawn();
        }
        Some(ShotBackend::GrimSlurp) => grim_slurp_region().await,
        None => {}
    }
}

async fn grim_slurp_region() {
    let Some(geom) = crate::color::drag_region().await else { return };
    let Some(png) = crate::color::grab_region(&geom, "png").await else { return };
    crate::clipboard::copy_png(png).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_screenshot_is_chosen_on_a_frozen_frame_of_the_screen() {
        assert!(SCREENSHOT_REGION.contains(&"--freeze"), "the region is picked on the screen as it was when asked, not on a live one that keeps moving underneath (user, 2026-10-03: \"screenshot must freeze screen, not live screenshot, not live screen, but frozen\")");
        assert!(SCREENSHOT_REGION.contains(&"region"));
    }

    #[test]
    fn the_screenshot_tool_prefers_hyprshot_and_falls_back_to_grim_and_slurp_together() {
        assert_eq!(shot_backend(true, false, false), Some(ShotBackend::Hyprshot));
        assert_eq!(shot_backend(true, true, true), Some(ShotBackend::Hyprshot), "hyprshot still leads when every tool is on the machine");
        assert_eq!(shot_backend(false, true, true), Some(ShotBackend::GrimSlurp));
        assert_eq!(shot_backend(false, true, false), None, "grim alone cannot ask the user for a region");
        assert_eq!(shot_backend(false, false, true), None, "slurp alone cannot capture pixels");
        assert_eq!(shot_backend(false, false, false), None);
    }

    #[test]
    fn night_light_prefers_hyprsunset_and_falls_back_to_gammastep() {
        assert_eq!(night_backend(true, true), Some(NightBackend::Hyprsunset));
        assert_eq!(night_backend(true, false), Some(NightBackend::Hyprsunset));
        assert_eq!(night_backend(false, true), Some(NightBackend::Gammastep));
        assert_eq!(night_backend(false, false), None, "no night-light tool on this machine");
    }

    #[test]
    fn the_lock_tool_is_chosen_hyprlock_first_then_swaylock_then_gtklock_then_waylock() {
        assert_eq!(lock_backend(true, true, true, true), Some(LockBackend::Hyprlock));
        assert_eq!(lock_backend(false, true, true, true), Some(LockBackend::Swaylock));
        assert_eq!(lock_backend(false, false, true, true), Some(LockBackend::Gtklock));
        assert_eq!(lock_backend(false, false, false, true), Some(LockBackend::Waylock));
        assert_eq!(lock_backend(false, false, false, false), None, "no locker on this machine, so the lock control has nothing to run");
    }

    fn radio(kind: &str, blocked: bool) -> (String, bool) {
        (kind.to_string(), blocked)
    }

    #[test]
    fn aeroplane_mode_is_on_only_when_every_radio_is_blocked() {
        assert_eq!(airplane(&[]), Airplane { available: false, on: false }, "a machine with no radios has nothing to switch");
        assert_eq!(airplane(&[radio("wlan", true), radio("bluetooth", true)]), Airplane { available: true, on: true });
        assert_eq!(airplane(&[radio("wlan", true), radio("bluetooth", false)]), Airplane { available: true, on: false }, "one radio still on means the switch is off");
        assert_eq!(airplane(&[radio("wlan", false)]), Airplane { available: true, on: false });
    }

    fn display(level: i32) -> std::collections::HashMap<String, std::collections::HashMap<String, zbus::zvariant::OwnedValue>> {
        let props = [("Name".to_string(), zbus::zvariant::Value::from("TV").try_to_owned().unwrap()), ("Brightness".to_string(), zbus::zvariant::Value::from(level).try_to_owned().unwrap())];
        [(LUMEN_DISPLAY.to_string(), props.into_iter().collect())].into_iter().collect()
    }

    fn at(id: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(format!("{LUMEN_ROOT}/{id}")).unwrap()
    }

    #[test]
    fn a_display_lumen_drives_lends_its_brightness_to_a_machine_with_no_panel_of_its_own() {
        assert_eq!(lumen_display(&ManagedObjects::new()), None, "lumen with no displays is no brightness");
        let tv_only = [(at("tv"), display(30))].into_iter().collect();
        assert_eq!(lumen_display(&tv_only), Some((at("tv"), 30)));
        let without = [(at("projector"), display(-1)), (at("tv"), display(30))].into_iter().collect();
        assert_eq!(lumen_display(&without), Some((at("tv"), 30)), "a display that has no brightness (-1) is passed over");
        let both = [(at("tv"), display(30)), (at("monitor"), display(70))].into_iter().collect();
        assert_eq!(lumen_display(&both), Some((at("monitor"), 70)), "with several, the same one every time, so reading and setting agree");
        let odd = [(at("tv"), display(250))].into_iter().collect();
        assert_eq!(lumen_display(&odd), None, "a level that is not a percentage is not shown as one");
        let other = [(at("tv"), [("org.example.Other".to_string(), display(30).into_values().next().unwrap())].into_iter().collect())].into_iter().collect();
        assert_eq!(lumen_display(&other), None, "only lumen's display interface carries a brightness");
    }

    #[test]
    fn a_backlight_reading_stays_a_percentage_whatever_sysfs_says() {
        assert_eq!(percent(0.0, 255.0), 0);
        assert_eq!(percent(255.0, 255.0), 100);
        assert_eq!(percent(128.0, 255.0), 50);
        assert_eq!(percent(1.0, 0.0), 0, "a maximum of zero would divide into infinity and read as 255%");
        assert_eq!(percent(0.0, 0.0), 0);
        assert_eq!(percent(300.0, 255.0), 100, "a reading above the maximum is still full, never more");
        assert_eq!(percent(-5.0, 255.0), 0);
    }
}
