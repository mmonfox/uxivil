use std::time::Duration;
use tokio::sync::watch;
use crate::poll::read_sys;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Battery {
    pub percent: Option<u8>,
    pub charging: bool,
}

fn probe() -> Battery {
    let Ok(dir) = std::fs::read_dir("/sys/class/power_supply") else { return Battery::default() };
    for e in dir.flatten() {
        let p = e.path();
        let ps = p.to_string_lossy().to_string();
        if read_sys(&format!("{ps}/type")).as_deref() != Some("Battery") { continue; }
        let percent = read_sys(&format!("{ps}/capacity")).and_then(|s| s.parse().ok());
        let charging = matches!(read_sys(&format!("{ps}/status")).as_deref(), Some("Charging") | Some("Full"));
        return Battery { percent, charging };
    }
    Battery::default()
}

pub fn spawn() -> watch::Receiver<Battery> {
    crate::poll::spawn(Duration::from_secs(10), || async { probe() })
}
