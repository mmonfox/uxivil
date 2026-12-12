use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{watch, Notify};

use crate::lock::held;
use crate::poll::read_sys;

const EVERY: Duration = Duration::from_secs(2);
const SENSORS: [&str; 5] = ["k10temp", "coretemp", "zenpower", "cpu_thermal", "acpitz"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Load {
    pub available: bool,
    pub cpu: u8,
    pub mem: u8,
    pub temp: Option<u8>,
    pub disk: Option<u8>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Ticks {
    busy: u64,
    total: u64,
}

fn ticks(stat: &str) -> Option<Ticks> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = line.split_whitespace().skip(1).take(8).filter_map(|x| x.parse().ok()).collect();
    if v.len() < 4 {
        return None;
    }
    let idle = v[3] + v.get(4).copied().unwrap_or(0);
    let total: u64 = v.iter().sum();
    Some(Ticks { busy: total.saturating_sub(idle), total })
}

fn cpu_between(a: Ticks, b: Ticks) -> u8 {
    let total = b.total.saturating_sub(a.total);
    if total == 0 {
        return 0;
    }
    ((b.busy.saturating_sub(a.busy) as f64 * 100.0 / total as f64).round() as u64).min(100) as u8
}

fn mem_used(meminfo: &str) -> Option<u8> {
    let field = |k: &str| meminfo.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok());
    let (total, avail) = (field("MemTotal:")?, field("MemAvailable:")?);
    (total > 0).then(|| ((total - avail.min(total)) as f64 * 100.0 / total as f64).round() as u8)
}

fn disk_used(blocks: u64, free: u64, avail: u64) -> Option<u8> {
    let used = blocks.saturating_sub(free);
    let room = used + avail;
    (room > 0).then(|| ((used as f64 * 100.0 / room as f64).ceil() as u64).min(100) as u8)
}

fn root_disk() -> Option<u8> {
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    let ok = unsafe { libc::statvfs(c"/".as_ptr(), s.as_mut_ptr()) } == 0;
    let s = ok.then(|| unsafe { s.assume_init() })?;
    disk_used(s.f_blocks as u64, s.f_bfree as u64, s.f_bavail as u64)
}

fn hottest(sensors: &[(String, Option<u32>)]) -> Option<u8> {
    SENSORS.iter().find_map(|want| sensors.iter().filter(|(name, _)| name == want).filter_map(|(_, milli)| *milli).max()).map(|m| (m / 1000).min(150) as u8)
}

fn sensors() -> Vec<(String, Option<u32>)> {
    let Ok(dir) = std::fs::read_dir("/sys/class/hwmon") else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = read_sys(&p.join("name").to_string_lossy())?;
            Some((name, read_sys(&p.join("temp1_input").to_string_lossy()).and_then(|t| t.parse().ok())))
        })
        .collect()
}

pub fn available() -> bool {
    std::path::Path::new("/proc/stat").exists() && std::path::Path::new("/proc/meminfo").exists()
}

pub fn spawn(want: watch::Receiver<bool>) -> (watch::Receiver<Load>, Arc<Notify>) {
    let last: Arc<Mutex<Option<Ticks>>> = Arc::new(Mutex::new(None));
    crate::poll::spawn_gated(EVERY, want, move |watching| {
        let last = last.clone();
        async move {
            if !watching {
                return (Load::default(), false);
            }
            let now = read_sys("/proc/stat").and_then(|s| ticks(&s));
            let was = std::mem::replace(&mut *held(&last), now);
            let cpu = match (was, now) {
                (Some(a), Some(b)) => cpu_between(a, b),
                _ => 0,
            };
            let mem = read_sys("/proc/meminfo").and_then(|s| mem_used(&s));
            let load = Load { available: now.is_some() && mem.is_some(), cpu, mem: mem.unwrap_or(0), temp: hottest(&sensors()), disk: root_disk() };
            (load, true)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_processor_is_busy_for_the_share_of_ticks_that_were_not_idle() {
        let a = ticks("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 1 2 3 4\n").unwrap();
        let b = ticks("cpu  150 0 150 750 150 0 0 0 0 0\n").unwrap();
        assert_eq!(cpu_between(a, b), 50, "100 busy of 200 ticks; iowait counts as idle");
        assert_eq!(cpu_between(b, b), 0, "no ticks between two reads is not a division by zero");
        assert_eq!(ticks("intr 1 2 3"), None);
    }

    #[test]
    fn memory_in_use_is_what_is_not_available() {
        assert_eq!(mem_used("MemTotal:       1000 kB\nMemFree: 100 kB\nMemAvailable:    250 kB\n"), Some(75));
        assert_eq!(mem_used("MemTotal: 0 kB\nMemAvailable: 0 kB\n"), None);
        assert_eq!(mem_used(""), None);
    }

    #[test]
    fn a_disk_is_as_full_as_df_says_counting_only_the_room_a_user_can_have() {
        assert_eq!(disk_used(1000, 400, 350), Some(64), "600 used of the 950 a user can fill, rounded up the way df rounds");
        assert_eq!(disk_used(1000, 1000, 1000), Some(0));
        assert_eq!(disk_used(1000, 0, 0), Some(100));
        assert_eq!(disk_used(0, 0, 0), None, "a filesystem with no blocks has no fullness");
        assert!(root_disk().is_some(), "this machine's root filesystem answers");
    }

    #[test]
    fn the_processor_sensor_is_read_before_any_other_and_the_hottest_of_its_kind_wins() {
        let s = |n: &str, t: Option<u32>| (n.to_string(), t);
        assert_eq!(hottest(&[s("nct6779", Some(30000)), s("k10temp", Some(48250)), s("k10temp", Some(51000)), s("iwlwifi_1", None)]), Some(51));
        assert_eq!(hottest(&[s("acpitz", Some(40000)), s("coretemp", Some(62000))]), Some(62), "the processor's own sensor beats the board's");
        assert_eq!(hottest(&[s("nvme", Some(40000))]), None, "a disk is not the processor");
    }
}
