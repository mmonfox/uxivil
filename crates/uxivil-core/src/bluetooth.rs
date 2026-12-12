
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{watch, Notify};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::Proxy;

use crate::poll::{cmd, read_sys};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bluetooth {
    pub present: bool,
    pub service: bool,
    pub powered: bool,
    pub discovering: bool,
    pub blocked: bool,
    pub devices: Vec<Device>,
}

impl Bluetooth {
    pub fn usable(&self) -> bool {
        self.present && self.service
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Device {
    pub path: String,
    pub name: String,
    pub icon: String,
    pub connected: bool,
    pub paired: bool,
    pub trusted: bool,
    pub battery: Option<u8>,
}

use crate::bus::{property as get, ManagedObjects as Objects};

static KICK: OnceLock<Arc<Notify>> = OnceLock::new();

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

fn get_bool(m: &HashMap<String, OwnedValue>, k: &str) -> bool {
    get::<bool>(m, k).unwrap_or(false)
}
fn get_str(m: &HashMap<String, OwnedValue>, k: &str) -> String {
    get::<String>(m, k).unwrap_or_default()
}

fn rfkill_blocked() -> bool {
    let Ok(dir) = std::fs::read_dir("/sys/class/rfkill") else { return false };
    dir.flatten().any(|e| {
        let p = e.path().to_string_lossy().to_string();
        read_sys(&format!("{p}/type")).as_deref() == Some("bluetooth") && read_sys(&format!("{p}/soft")).as_deref() == Some("1")
    })
}

async fn objects() -> Option<Objects> {
    let conn = crate::bus::system().await?;
    let om = Proxy::new(&conn, "org.bluez", "/", "org.freedesktop.DBus.ObjectManager").await.ok()?;
    match om.call("GetManagedObjects", &()).await {
        Ok(objs) => Some(objs),
        Err(e) => {
            crate::bus::forget_broken_system(&e).await;
            None
        }
    }
}

async fn adapter_path(objs: &Objects) -> Option<OwnedObjectPath> {
    objs.iter().find(|(_, ifs)| ifs.contains_key("org.bluez.Adapter1")).map(|(p, _)| p.clone())
}

fn seen(objs: &Objects) -> Bluetooth {
    let mut b = Bluetooth { service: true, ..Default::default() };
    for (path, ifs) in objs {
        if let Some(a) = ifs.get("org.bluez.Adapter1") {
            b.powered |= get_bool(a, "Powered");
            b.discovering |= get_bool(a, "Discovering");
        }
        if let Some(d) = ifs.get("org.bluez.Device1") {
            let name = { let n = get_str(d, "Alias"); if n.is_empty() { get_str(d, "Name") } else { n } };
            if name.is_empty() {
                continue;
            }
            let battery = ifs.get("org.bluez.Battery1").and_then(|m| get::<u8>(m, "Percentage"));
            b.devices.push(Device {
                path: path.to_string(),
                name,
                icon: get_str(d, "Icon"),
                connected: get_bool(d, "Connected"),
                paired: get_bool(d, "Paired"),
                trusted: get_bool(d, "Trusted"),
                battery,
            });
        }
    }
    in_order(&mut b.devices);
    b
}

pub fn in_order(devices: &mut [Device]) {
    devices.sort_by(|x, y| y.connected.cmp(&x.connected).then(y.paired.cmp(&x.paired)).then(x.name.cmp(&y.name)).then_with(|| x.path.cmp(&y.path)));
}

async fn probe() -> Bluetooth {
    let present = std::fs::read_dir("/sys/class/bluetooth").map(|d| d.count() > 0).unwrap_or(false);
    let blocked = rfkill_blocked();
    let Some(objs) = objects().await else { return Bluetooth { present, blocked, ..Default::default() } };
    Bluetooth { present, blocked, ..seen(&objs) }
}

const POLL: Duration = Duration::from_secs(30);
const SETTLE: Duration = Duration::from_millis(500);

async fn listen(conn: zbus::Connection) {
    let Ok(mine) = crate::bus::signals().sender("org.bluez") else { return };
    crate::bus::watch(&conn, vec![mine.build()], SETTLE, |_| true, kick).await;
}

pub fn spawn() -> watch::Receiver<Bluetooth> {
    let (rx, kick) = crate::poll::spawn_kickable(POLL, probe);
    let _ = KICK.set(kick);
    tokio::spawn(async {
        match crate::bus::system().await {
            Some(conn) => listen(conn).await,
            None => tracing::warn!("no system bus for bluetooth signals; the poll is on its own"),
        }
    });
    rx
}

async fn adapter() -> Option<Proxy<'static>> {
    let conn = crate::bus::system().await?;
    let objs = objects().await?;
    let path = adapter_path(&objs).await?;
    Proxy::new(&conn, "org.bluez", path, "org.bluez.Adapter1").await.ok()
}

async fn device(path: String) -> Option<Proxy<'static>> {
    let conn = crate::bus::system().await?;
    let p = OwnedObjectPath::try_from(path).ok()?;
    Proxy::new(&conn, "org.bluez", p, "org.bluez.Device1").await.ok()
}

pub async fn set_powered(on: bool) -> Result<(), String> {
    if on && rfkill_blocked() {
        let _ = cmd("rfkill", &["unblock", "bluetooth"]).await;
    }
    let r = match adapter().await {
        Some(a) => a.set_property("Powered", on).await.map_err(|e| e.to_string()),
        None if on => Err("BlueZ is not running".into()),
        None => Ok(()),
    };
    if !on {
        let _ = cmd("rfkill", &["block", "bluetooth"]).await;
    }
    kick();
    r
}

pub async fn set_discovering(on: bool) {
    if let Some(a) = adapter().await {
        let _: Result<(), _> = a.call(if on { "StartDiscovery" } else { "StopDiscovery" }, &()).await;
    }
    kick();
}

pub async fn connect(path: String) -> Result<(), String> {
    let Some(d) = device(path).await else { return Err("Device gone".into()) };
    let paired = d.get_property::<bool>("Paired").await.unwrap_or(false);
    let r: Result<(), zbus::Error> = if paired {
        d.call("Connect", &()).await
    } else {
        let pair: Result<(), zbus::Error> = d.call("Pair", &()).await;
        match pair {
            Ok(()) => d.call("Connect", &()).await,
            Err(e) => Err(e),
        }
    };
    if r.is_ok() {
        let _ = d.set_property("Trusted", true).await;
    }
    kick();
    r.map_err(|e| tidy(e.to_string()))
}

pub async fn disconnect(path: String) {
    if let Some(d) = device(path).await {
        let _: Result<(), _> = d.call("Disconnect", &()).await;
    }
    kick();
}

pub async fn forget(path: String) {
    if let (Some(a), Ok(p)) = (adapter().await, OwnedObjectPath::try_from(path)) {
        let _: Result<(), _> = a.call("RemoveDevice", &(p,)).await;
    }
    kick();
}

const TROUBLES: [(&str, &str); 4] = [
    ("authenticationcanceled", "Pairing rejected"),
    ("authenticationfailed", "Pairing rejected"),
    ("failed", "Device did not answer"),
    ("timeout", "Device did not answer"),
];

fn tidy(e: String) -> String {
    match crate::trouble::named(&e, TROUBLES) {
        Some(said) => said.to_string(),
        None => crate::trouble::spoken(&e, "The device did not say why"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    #[test]
    fn two_devices_wearing_the_same_name_keep_the_same_places() {
        let device = |path: &str, name: &str| Device { path: path.into(), name: name.into(), ..Default::default() };
        let (one, two) = (device("/org/bluez/hci0/dev_AA", "Speaker"), device("/org/bluez/hci0/dev_BB", "Speaker"));
        let order = |mut ds: Vec<Device>| {
            in_order(&mut ds);
            ds.into_iter().map(|d| d.path).collect::<Vec<_>>()
        };
        assert_eq!(order(vec![one.clone(), two.clone()]), order(vec![two, one]), "bluez hands its objects back in a map's order, so alike devices must not trade places between polls");
    }

    fn props(pairs: &[(&str, Value<'static>)]) -> HashMap<String, OwnedValue> {
        pairs.iter().map(|(k, v)| (k.to_string(), OwnedValue::try_from(v).expect("a property"))).collect()
    }

    fn at(path: &str, ifs: Vec<(&str, HashMap<String, OwnedValue>)>) -> (OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>) {
        (OwnedObjectPath::try_from(path).expect("a path"), ifs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn an_adapter_and_its_devices_are_read_off_the_object_tree() {
        let objs: Objects = [
            at("/org/bluez/hci0", vec![("org.bluez.Adapter1", props(&[("Powered", Value::Bool(true)), ("Discovering", Value::Bool(true))]))]),
            at(
                "/org/bluez/hci0/dev_AA",
                vec![
                    ("org.bluez.Device1", props(&[("Alias", Value::new("Buds")), ("Name", Value::new("WF-1000")), ("Icon", Value::new("audio-headset")), ("Connected", Value::Bool(true)), ("Paired", Value::Bool(true))])),
                    ("org.bluez.Battery1", props(&[("Percentage", Value::U8(72))])),
                ],
            ),
            at("/org/bluez/hci0/dev_BB", vec![("org.bluez.Device1", props(&[("Name", Value::new("Keyboard")), ("Paired", Value::Bool(true))]))]),
            at("/org/bluez/hci0/dev_CC", vec![("org.bluez.Device1", props(&[("Alias", Value::new("")), ("Name", Value::new(""))]))]),
        ]
        .into_iter()
        .collect();

        let b = seen(&objs);
        assert!(b.service && b.powered && b.discovering);
        let names: Vec<&str> = b.devices.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, vec!["Buds", "Keyboard"], "a device with no name at all is not a device anyone can pick, and the connected one leads");
        assert_eq!(b.devices[0].battery, Some(72));
        assert_eq!(b.devices[0].icon, "audio-headset");
        assert_eq!(b.devices[1].name, "Keyboard", "a device with no alias falls back to its name");
        assert_eq!(b.devices[1].battery, None, "and reports no battery rather than a made up one");
    }

    #[test]
    fn a_bluez_with_nothing_on_it_is_still_a_running_service() {
        let b = seen(&Objects::new());
        assert!(b.service, "bluez answered, so the service is there");
        assert!(!b.powered && b.devices.is_empty());
        assert!(!b.usable(), "with no adapter present it is not usable");
    }

    #[test]
    fn what_bluez_says_becomes_something_a_person_can_read() {
        assert_eq!(tidy("org.bluez.Error.AuthenticationCanceled: Authentication Canceled".into()), "Pairing rejected");
        assert_eq!(tidy("org.bluez.Error.AuthenticationFailed".into()), "Pairing rejected");
        assert_eq!(tidy("org.bluez.Error.Failed: br-connection-profile-unavailable".into()), "Device did not answer");
        assert_eq!(tidy("Timeout was reached".into()), "Device did not answer");
        assert_eq!(tidy(String::new()), "The device did not say why");
        assert!(tidy("z".repeat(200)).chars().count() <= crate::trouble::LIMIT + 1);
    }
}
