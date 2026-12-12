
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Notify};

use crate::poll::{cmd, cmd_res, field, multiline};

#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub available: bool,
    pub wifi_enabled: bool,
    pub wifi: Option<Wifi>,
    pub wired: bool,
    pub vpns: Vec<Vpn>,
    pub aps: Vec<Ap>,
}

impl Default for Network {
    fn default() -> Self {
        Self { available: true, wifi_enabled: false, wifi: None, wired: false, vpns: Vec::new(), aps: Vec::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wifi {
    pub ssid: String,
    pub signal: u8,
    pub freq_mhz: u32,
    pub device: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vpn {
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ap {
    pub ssid: String,
    pub signal: u8,
    pub secured: bool,
    pub active: bool,
    pub known: Option<String>,
}

impl Wifi {
    pub fn band(&self) -> &'static str {
        match self.freq_mhz {
            0 => "",
            f if f < 3000 => "2.4 GHz",
            f if f < 5900 => "5 GHz",
            _ => "6 GHz",
        }
    }
}

static KICK: OnceLock<Arc<Notify>> = OnceLock::new();

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub wired: bool,
    pub vpns: Vec<Vpn>,
    pub wifi: Vec<(String, String)>,
    pub device: String,
}

pub fn connections(text: &str) -> Saved {
    let mut out = Saved::default();
    for rec in multiline(text, "NAME") {
        let (name, ty, active, dev) = (field(&rec, "NAME"), field(&rec, "TYPE"), field(&rec, "ACTIVE") == "yes", field(&rec, "DEVICE"));
        match ty {
            "ethernet" | "802-3-ethernet" => out.wired |= active,
            "vpn" | "wireguard" | "tun" => out.vpns.push(Vpn { name: name.into(), active }),
            "wifi" | "802-11-wireless" => {
                let ssid = name.rsplit_once(' ').filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit())).map(|(s, _)| s).unwrap_or(name);
                out.wifi.push((name.into(), ssid.into()));
                if active {
                    out.device = dev.into();
                }
            }
            _ => {}
        }
    }
    out.vpns.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.cmp(&b.name)));
    out
}

pub fn networks(text: &str, saved: &Saved) -> (Option<Wifi>, Vec<Ap>) {
    let mut here = None;
    let mut aps: Vec<Ap> = Vec::new();
    for rec in multiline(text, "IN-USE") {
        let ssid = field(&rec, "SSID");
        if ssid.is_empty() || ssid == "--" {
            continue;
        }
        let signal: u8 = field(&rec, "SIGNAL").parse().unwrap_or(0);
        let active = field(&rec, "IN-USE").contains('*');
        let sec = field(&rec, "SECURITY");
        let secured = !(sec.is_empty() || sec == "--" || sec == "OWE");
        let freq: u32 = field(&rec, "FREQ").split_whitespace().next().and_then(|f| f.parse().ok()).unwrap_or(0);
        if active {
            here = Some(Wifi { ssid: ssid.into(), signal, freq_mhz: freq, device: saved.device.clone() });
        }
        match aps.iter_mut().find(|a| a.ssid == ssid) {
            Some(a) => {
                a.active |= active;
                a.signal = a.signal.max(signal);
            }
            None => aps.push(Ap {
                ssid: ssid.into(),
                signal,
                secured,
                active,
                known: saved.wifi.iter().find(|(_, s)| s == ssid).map(|(name, _)| name.clone()),
            }),
        }
    }
    in_order(&mut aps);
    (here, aps)
}

pub fn in_order(aps: &mut [Ap]) {
    aps.sort_by(|a, b| b.active.cmp(&a.active).then(b.known.is_some().cmp(&a.known.is_some())).then(b.signal.cmp(&a.signal)).then_with(|| a.ssid.cmp(&b.ssid)));
}

async fn probe() -> Network {
    let radio = match crate::poll::answered("nmcli", &["radio", "wifi"]).await {
        Some(Ok(radio)) => radio,
        Some(Err(_)) => return Network { available: false, ..Network::default() },
        None => return Network::default(),
    };
    let mut n = Network { wifi_enabled: radio == "enabled", ..Network::default() };
    let saved = connections(&cmd("nmcli", &["-m", "multiline", "-f", "NAME,TYPE,ACTIVE,DEVICE", "con", "show"]).await.unwrap_or_default());
    n.wired = saved.wired;
    n.vpns = saved.vpns.clone();
    if n.wifi_enabled {
        let list = cmd("nmcli", &["-m", "multiline", "-f", "IN-USE,SSID,SIGNAL,SECURITY,FREQ", "dev", "wifi", "list", "--rescan", "no"]).await.unwrap_or_default();
        let (here, aps) = networks(&list, &saved);
        n.wifi = here;
        n.aps = aps;
    }
    n
}

const POLL: Duration = Duration::from_secs(30);
const SETTLE: Duration = Duration::from_millis(500);

fn worth_looking(interface: &str, member: &str) -> bool {
    interface.starts_with("org.freedesktop.NetworkManager") && member != "PropertiesChanged"
}

async fn listen(conn: zbus::Connection) {
    let Ok(mine) = crate::bus::signals().sender("org.freedesktop.NetworkManager") else { return };
    let worth = |msg: &zbus::Message| {
        let (interface, member) = crate::bus::said_by(msg);
        worth_looking(&interface, &member)
    };
    crate::bus::watch(&conn, vec![mine.build()], SETTLE, worth, kick).await;
}

pub fn spawn() -> watch::Receiver<Network> {
    let (rx, kick) = crate::poll::spawn_kickable(POLL, probe);
    let _ = KICK.set(kick);
    tokio::spawn(async {
        match crate::bus::system().await {
            Some(conn) => listen(conn).await,
            None => tracing::warn!("no system bus for network signals; the poll is on its own"),
        }
    });
    rx
}

pub async fn set_wifi(on: bool) {
    let _ = cmd("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]).await;
    kick();
}

pub async fn rescan() {
    let _ = cmd("nmcli", &["dev", "wifi", "rescan"]).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    kick();
}

pub async fn connect(ap: Ap, password: Option<String>) -> Result<(), String> {
    let r = match (&ap.known, password) {
        (Some(profile), _) => cmd_res("nmcli", &["con", "up", "id", profile]).await,
        (None, Some(pw)) => cmd_res("nmcli", &["dev", "wifi", "connect", &ap.ssid, "password", &pw]).await,
        (None, None) => cmd_res("nmcli", &["dev", "wifi", "connect", &ap.ssid]).await,
    };
    kick();
    r.map(|_| ()).map_err(tidy_err)
}

pub async fn disconnect(device: String) {
    let _ = cmd("nmcli", &["dev", "disconnect", &device]).await;
    kick();
}

pub async fn forget(profile: String) {
    let _ = cmd("nmcli", &["con", "delete", "id", &profile]).await;
    kick();
}

pub async fn set_vpn(name: String, on: bool) -> Result<(), String> {
    let r = cmd_res("nmcli", &["con", if on { "up" } else { "down" }, "id", &name]).await;
    kick();
    r.map(|_| ()).map_err(tidy_err)
}

const TROUBLES: [(&str, &str); 2] = [("secrets", "Wrong password"), ("no network with ssid", "Network not found")];

fn tidy_err(e: String) -> String {
    let e = e.trim_start_matches("Error: ");
    match crate::trouble::named(e, TROUBLES) {
        Some(said) => said.to_string(),
        None => crate::trouble::spoken(e, "Failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_that_has_not_answered_yet_is_assumed_to_work_until_told_otherwise() {
        assert!(Network::default().available, "nothing has asked nmcli yet, so this is not the same as nmcli having answered absent");
    }

    #[test]
    fn a_point_getting_stronger_is_not_worth_three_nmcli_runs() {
        assert!(worth_looking("org.freedesktop.NetworkManager.Device", "StateChanged"), "a device connecting or dropping");
        assert!(worth_looking("org.freedesktop.NetworkManager.Device.Wireless", "AccessPointAdded"), "a network arriving");
        assert!(worth_looking("org.freedesktop.NetworkManager.Device.Wireless", "AccessPointRemoved"));
        assert!(worth_looking("org.freedesktop.NetworkManager", "DeviceAdded"));
        assert!(!worth_looking("org.freedesktop.DBus.Properties", "PropertiesChanged"), "every point in earshot says this every few seconds");
        assert!(!worth_looking("org.freedesktop.NetworkManager.AccessPoint", "PropertiesChanged"), "including on NetworkManager's own interface");
        assert!(!worth_looking("org.bluez.Device1", "StateChanged"), "and nothing else on the bus is ours to answer");
    }

    #[test]
    fn two_networks_as_strong_as_each_other_keep_the_same_places() {
        let ap = |ssid: &str| Ap { ssid: ssid.into(), signal: 62, secured: true, active: false, known: None };
        let (one, two) = (ap("Heron"), ap("Kestrel"));
        let order = |mut aps: Vec<Ap>| {
            in_order(&mut aps);
            aps.into_iter().map(|a| a.ssid).collect::<Vec<_>>()
        };
        assert_eq!(order(vec![one.clone(), two.clone()]), vec!["Heron", "Kestrel"]);
        assert_eq!(order(vec![two, one]), vec!["Heron", "Kestrel"], "a rescan that lists them the other way round must not move the row under the pointer");
    }

    const CONS: &str = "NAME:                                   Kestrel\nTYPE:                                   wifi\nACTIVE:                                 yes\nDEVICE:                                 wlan0\nNAME:                                   Kestrel 1\nTYPE:                                   802-11-wireless\nACTIVE:                                 no\nDEVICE:                                 --\nNAME:                                   Wired connection 1\nTYPE:                                   ethernet\nACTIVE:                                 yes\nDEVICE:                                 enp3s0\nNAME:                                   work-vpn\nTYPE:                                   vpn\nACTIVE:                                 no\nDEVICE:                                 --\nNAME:                                   home-wg\nTYPE:                                   wireguard\nACTIVE:                                 yes\nDEVICE:                                 wg0\nNAME:                                   lo\nTYPE:                                   loopback\nACTIVE:                                 yes\nDEVICE:                                 lo\n";

    const LIST: &str = "IN-USE:                                 \nSSID:                                   Heron\nSIGNAL:                                 40\nSECURITY:                               WPA2\nFREQ:                                   2412 MHz\nIN-USE:                                 *\nSSID:                                   Kestrel\nSIGNAL:                                 78\nSECURITY:                               WPA2\nFREQ:                                   5180 MHz\nIN-USE:                                 \nSSID:                                   Kestrel\nSIGNAL:                                 60\nSECURITY:                               WPA2\nFREQ:                                   2437 MHz\nIN-USE:                                 \nSSID:                                   --\nSIGNAL:                                 20\nSECURITY:                               \nFREQ:                                   2462 MHz\nIN-USE:                                 \nSSID:                                   Cafe\nSIGNAL:                                 12\nSECURITY:                               --\nFREQ:                                   2462 MHz\n";

    #[test]
    fn the_connection_list_says_what_is_wired_what_is_a_tunnel_and_what_wifi_is_saved() {
        let saved = connections(CONS);
        assert!(saved.wired, "an active ethernet connection is a wire");
        assert_eq!(saved.device, "wlan0", "the active wifi connection names the device the others are listed against");
        assert_eq!(saved.vpns, vec![Vpn { name: "home-wg".into(), active: true }, Vpn { name: "work-vpn".into(), active: false }], "a live tunnel leads, then by name");
        assert_eq!(saved.wifi, vec![("Kestrel".to_string(), "Kestrel".to_string()), ("Kestrel 1".to_string(), "Kestrel".to_string())], "a profile named after the network with a number is still that network");
    }

    #[test]
    fn the_scan_folds_one_network_seen_on_two_bands_into_one_row() {
        let saved = connections(CONS);
        let (here, aps) = networks(LIST, &saved);
        let here = here.expect("the network in use");
        assert_eq!(here.ssid, "Kestrel");
        assert_eq!(here.signal, 78);
        assert_eq!(here.band(), "5 GHz");
        assert_eq!(here.device, "wlan0");

        let names: Vec<&str> = aps.iter().map(|a| a.ssid.as_str()).collect();
        assert_eq!(names, vec!["Kestrel", "Heron", "Cafe"], "in use first, then the saved one, then by signal");
        assert_eq!(aps[0].signal, 78, "one network on two bands keeps the stronger reading");
        assert_eq!(aps[0].known.as_deref(), Some("Kestrel"), "and the profile that connects to it");
        assert!(aps[1].secured);
        assert!(!aps[2].secured, "a network with no security is open");
        assert!(aps.iter().all(|a| a.ssid != "--"), "a hidden network with no name is not offered");
    }

    #[test]
    fn nothing_from_nmcli_is_not_a_crash() {
        assert_eq!(connections(""), Saved::default());
        assert_eq!(networks("", &Saved::default()), (None, Vec::new()));
        assert_eq!(connections("garbage without colons\n"), Saved::default());
    }

    #[test]
    fn what_nmcli_says_becomes_something_a_person_can_read() {
        assert_eq!(tidy_err("Error: Secrets were required, but not provided.".into()), "Wrong password");
        assert_eq!(tidy_err("Error: 802-11-wireless-security.psk: secrets missing".into()), "Wrong password");
        assert_eq!(tidy_err("Error: No network with SSID 'Heron' found.".into()), "Network not found");
        assert_eq!(tidy_err("Error: Connection activation failed: device disconnected\nmore detail".into()), "Connection activation failed: device disconnected");
        assert_eq!(tidy_err(String::new()), "Failed", "a tool that fails silently still says something");
        assert!(tidy_err("Error: ".to_string() + &"x".repeat(200)).chars().count() <= crate::trouble::LIMIT + 1);
    }
}
