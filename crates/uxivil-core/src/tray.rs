use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use tokio::sync::{watch, Notify};
use zbus::message::Header;
use zbus::object_server::SignalContext;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

use crate::apps::Icon;

pub const ICON_PX: u32 = 32;
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const POLL: Duration = Duration::from_secs(30);
const PIXMAP_MAX: i32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Active,
    Passive,
    Attention,
}

impl Status {
    fn parse(s: &str) -> Self {
        match s {
            "Passive" => Status::Passive,
            "NeedsAttention" => Status::Attention,
            _ => Status::Active,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub icon: Option<Icon>,
    pub tooltip: String,
    pub menu: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tray {
    pub available: bool,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuEntry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub toggle: Option<bool>,
    pub depth: usize,
}

#[derive(Debug, Clone)]
struct Handle {
    bus: String,
    path: OwnedObjectPath,
    menu: Option<OwnedObjectPath>,
}

#[derive(Default)]
struct Store {
    handles: HashMap<String, Handle>,
    hosts: Vec<String>,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Store::default()))
}

static CONN: OnceLock<Connection> = OnceLock::new();
static HOSTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static KICK: OnceLock<Arc<Notify>> = OnceLock::new();

pub fn kick() {
    if let Some(k) = KICK.get() {
        k.notify_one();
    }
}

fn item_id(bus: &str, path: &str) -> String {
    format!("{bus}{path}")
}

pub fn split_service(sender: Option<&str>, service: &str) -> Option<(String, String)> {
    if let Some(path) = service.strip_prefix('/') {
        return Some((sender?.to_string(), format!("/{path}")));
    }
    let (bus, path) = match service.find('/') {
        Some(at) => (&service[..at], &service[at..]),
        None => (service, ITEM_PATH),
    };
    Some((bus.to_string(), path.to_string()))
}

fn register(bus: String, path: String) -> bool {
    let id = item_id(&bus, &path);
    let Ok(object) = OwnedObjectPath::try_from(path.clone()) else { return false };
    let mut s = crate::lock::held(store());
    let fresh = !s.handles.contains_key(&id);
    s.handles.entry(id).or_insert(Handle { bus, path: object, menu: None });
    fresh
}

fn forget(id: &str) -> bool {
    crate::lock::held(store()).handles.remove(id).is_some()
}

pub struct Watcher;

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(&self, #[zbus(header)] header: Header<'_>, #[zbus(signal_context)] emitter: SignalContext<'_>, service: &str) {
        let sender = header.sender().map(|s| s.to_string());
        let Some((bus, path)) = split_service(sender.as_deref(), service) else { return };
        let id = item_id(&bus, &path);
        if register(bus, path) {
            let _ = Watcher::status_notifier_item_registered(&emitter, &id).await;
        }
        kick();
    }

    async fn register_status_notifier_host(&self, #[zbus(signal_context)] emitter: SignalContext<'_>, service: &str) {
        crate::lock::held(store()).hosts.push(service.to_string());
        let _ = Watcher::status_notifier_host_registered(&emitter).await;
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        crate::lock::held(store()).handles.keys().cloned().collect()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalContext<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(emitter: &SignalContext<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalContext<'_>) -> zbus::Result<()>;
}

async fn serve() -> zbus::Result<Connection> {
    let conn = zbus::connection::Builder::session()?.serve_at(WATCHER_PATH, Watcher)?.build().await?;
    let flags = [zbus::fdo::RequestNameFlags::DoNotQueue];
    match crate::bus::claimed(conn.request_name_with_flags(WATCHER, flags.into_iter().collect()).await)? {
        zbus::fdo::RequestNameReply::PrimaryOwner => {
            tracing::info!("serving {WATCHER}");
        }
        reply => {
            tracing::info!(?reply, "another watcher holds {WATCHER}; hosting against it");
            HOSTING.store(true, std::sync::atomic::Ordering::Relaxed);
            adopt(&conn).await?;
        }
    }
    Ok(conn)
}

async fn adopt(conn: &Connection) -> zbus::Result<()> {
    let watcher = Proxy::new(conn, WATCHER, WATCHER_PATH, WATCHER).await?;
    let me = conn.unique_name().map(|n| n.to_string()).unwrap_or_default();
    let _ = watcher.call_method("RegisterStatusNotifierHost", &(me.as_str())).await;
    Ok(())
}

fn stirred(member: &str) -> bool {
    matches!(member, "NewIcon" | "NewAttentionIcon" | "NewOverlayIcon" | "NewStatus" | "NewTitle" | "NewToolTip" | "StatusNotifierItemRegistered" | "StatusNotifierItemUnregistered")
}

fn ours(bus: &str) -> bool {
    crate::lock::held(store()).handles.values().any(|h| h.bus == bus)
}

async fn listen(conn: Connection) {
    let (Ok(items), Ok(watcher), Ok(bus)) = (crate::bus::signals().interface(ITEM), crate::bus::signals().interface(WATCHER), crate::bus::signals().interface("org.freedesktop.DBus")) else { return };
    let stale = |msg: &zbus::Message| match crate::bus::said_by(msg).1.as_str() {
        "NameOwnerChanged" => crate::bus::name_gone(msg).is_some_and(|(name, gone)| gone && ours(&name)),
        other => stirred(other),
    };
    crate::bus::watch(&conn, vec![items.build(), watcher.build(), bus.build()], Duration::from_millis(0), stale, kick).await;
}

async fn foreign_items(conn: &Connection) -> Vec<String> {
    let Ok(watcher) = Proxy::new(conn, WATCHER, WATCHER_PATH, WATCHER).await else { return Vec::new() };
    watcher.get_property::<Vec<String>>("RegisteredStatusNotifierItems").await.unwrap_or_default()
}

async fn alive(conn: &Connection, bus: &str) -> bool {
    let Ok(dbus) = zbus::fdo::DBusProxy::new(conn).await else { return true };
    match zbus::names::BusName::try_from(bus.to_string()) {
        Ok(name) => dbus.name_has_owner(name).await.unwrap_or(false),
        Err(_) => false,
    }
}

fn clone_value(v: &OwnedValue) -> OwnedValue {
    v.try_clone().unwrap_or_else(|_| OwnedValue::from(0u8))
}

async fn prop_str(p: &Proxy<'_>, name: &str) -> String {
    p.get_property::<String>(name).await.unwrap_or_default()
}

type Pixmap = (i32, i32, Vec<u8>);

pub fn rgba_of(pixmaps: &[Pixmap]) -> Option<Icon> {
    let best = pixmaps.iter().filter(|(w, h, bytes)| *w > 0 && *h > 0 && bytes.len() == (*w as usize) * (*h as usize) * 4).max_by_key(|(w, _, _)| if *w <= PIXMAP_MAX { *w + PIXMAP_MAX } else { PIXMAP_MAX - (*w - PIXMAP_MAX).min(PIXMAP_MAX - 1) })?;
    let (w, h, argb) = best;
    let rgba = argb.as_chunks::<4>().0.iter().flat_map(|px| [px[1], px[2], px[3], px[0]]).collect();
    Some(Icon { w: *w as u32, h: *h as u32, rgba })
}

fn find_under(root: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let dir = std::fs::read_dir(root).ok()?;
    let mut dirs = Vec::new();
    for entry in dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        } else if path.file_stem().is_some_and(|s| s == name) && path.extension().is_some_and(|e| e == "png" || e == "svg") {
            return Some(path);
        }
    }
    if depth == 0 {
        return None;
    }
    dirs.into_iter().find_map(|d| find_under(&d, name, depth - 1))
}

fn themed(name: &str, theme_path: &str) -> Option<Icon> {
    if name.is_empty() {
        return None;
    }
    if !theme_path.is_empty() {
        if let Some(found) = find_under(Path::new(theme_path), name, 4) {
            return crate::apps::rasterize(&found, ICON_PX);
        }
    }
    crate::apps::icon_for(&[name.to_string()], ICON_PX)
}

pub fn item_name(title: &str, tooltip: &str, id: &str) -> String {
    let named = [title, tooltip].into_iter().map(str::trim).find(|s| !s.is_empty());
    let name = named.unwrap_or_else(|| match id.rsplit_once("_status_icon_") {
        Some((app, n)) if !app.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => app,
        _ => id,
    });
    name.to_string()
}

async fn read_item(conn: &Connection, id: &str, h: &Handle) -> Option<Item> {
    let p = Proxy::new(conn, h.bus.clone(), h.path.clone(), ITEM).await.ok()?;
    let status = Status::parse(&prop_str(&p, "Status").await);
    let theme_path = prop_str(&p, "IconThemePath").await;
    let (name, pixmaps): (String, Vec<Pixmap>) = if status == Status::Attention {
        (prop_str(&p, "AttentionIconName").await, p.get_property("AttentionIconPixmap").await.unwrap_or_default())
    } else {
        (String::new(), Vec::new())
    };
    let (name, pixmaps) = if name.is_empty() && pixmaps.is_empty() {
        (prop_str(&p, "IconName").await, p.get_property::<Vec<Pixmap>>("IconPixmap").await.unwrap_or_default())
    } else {
        (name, pixmaps)
    };
    let icon = match tokio::task::spawn_blocking(move || themed(&name, &theme_path)).await.ok().flatten() {
        Some(i) => Some(i),
        None => rgba_of(&pixmaps),
    };
    let tooltip = p
        .get_property::<(String, Vec<Pixmap>, String, String)>("ToolTip")
        .await
        .map(|(_, _, t, _)| t)
        .unwrap_or_default();
    let title = item_name(&prop_str(&p, "Title").await, &tooltip, &prop_str(&p, "Id").await);
    let menu = p.get_property::<OwnedObjectPath>("Menu").await.ok().filter(|m| m.as_str() != "/");
    if let Some(entry) = crate::lock::held(store()).handles.get_mut(id) {
        entry.menu = menu.clone();
    }
    Some(Item { id: id.to_string(), title, status, icon, tooltip, menu: menu.is_some() })
}

async fn probe() -> Tray {
    let Some(conn) = CONN.get() else { return Tray::default() };
    if HOSTING.load(std::sync::atomic::Ordering::Relaxed) {
        for foreign in foreign_items(conn).await {
            if let Some((bus, path)) = split_service(None, &foreign) {
                register(bus, path);
            }
        }
    }
    let handles: Vec<(String, Handle)> = crate::lock::held(store()).handles.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut items = Vec::new();
    for (id, h) in handles {
        if !alive(conn, &h.bus).await {
            forget(&id);
            continue;
        }
        match read_item(conn, &id, &h).await {
            Some(item) => items.push(item),
            None => {
                forget(&id);
            }
        }
    }
    items.sort_by(|a, b| a.id.cmp(&b.id));
    Tray { available: true, items }
}

pub fn spawn() -> watch::Receiver<Tray> {
    let (tx, rx) = watch::channel(Tray::default());
    tokio::spawn(async move {
        let conn = loop {
            match serve().await {
                Ok(c) => break c,
                Err(e) => {
                    tracing::warn!(?e, "tray watcher unavailable; retrying");
                    tokio::time::sleep(Duration::from_secs(15)).await;
                }
            }
        };
        tokio::spawn(listen(conn.clone()));
        let _ = CONN.set(conn);
        let (mut poll, kick) = crate::poll::spawn_kickable(POLL, probe);
        let _ = KICK.set(kick);
        while poll.changed().await.is_ok() {
            let v = poll.borrow_and_update().clone();
            if tx.send(v).is_err() {
                break;
            }
        }
    });
    rx
}

fn handle_of(id: &str) -> Option<Handle> {
    crate::lock::held(store()).handles.get(id).cloned()
}

pub async fn activate(id: String) {
    let (Some(conn), Some(h)) = (CONN.get(), handle_of(&id)) else { return };
    let Ok(p) = Proxy::new(conn, h.bus.clone(), h.path.clone(), ITEM).await else { return };
    if let Err(e) = p.call_method("Activate", &(0i32, 0i32)).await {
        tracing::warn!(?e, id, "tray item refused Activate");
    }
    kick();
}

type Layout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

pub async fn menu(id: String) -> Vec<MenuEntry> {
    let (Some(conn), Some(h)) = (CONN.get(), handle_of(&id)) else { return Vec::new() };
    let Some(path) = h.menu.clone() else { return Vec::new() };
    let Ok(p) = Proxy::new(conn, h.bus.clone(), path, MENU).await else { return Vec::new() };
    let _ = p.call_method("AboutToShow", &(0i32,)).await;
    let props: Vec<&str> = vec!["label", "enabled", "visible", "type", "toggle-type", "toggle-state", "children-display"];
    let Ok(reply) = p.call_method("GetLayout", &(0i32, -1i32, props)).await else { return Vec::new() };
    let Ok((_, root)) = reply.body().deserialize::<(u32, Layout)>() else { return Vec::new() };
    let mut out = Vec::new();
    flatten(root, 0, &mut out);
    out
}

pub fn flatten(node: Layout, depth: usize, out: &mut Vec<MenuEntry>) {
    let (id, props, children) = node;
    let text = |key: &str| props.get(key).and_then(|v| String::try_from(clone_value(v)).ok()).unwrap_or_default();
    let flag = |key: &str, or: bool| props.get(key).and_then(|v| bool::try_from(clone_value(v)).ok()).unwrap_or(or);
    let visible = flag("visible", true);
    if depth > 0 && visible {
        let toggle = match text("toggle-type").as_str() {
            "checkmark" | "radio" => Some(props.get("toggle-state").and_then(|v| i32::try_from(clone_value(v)).ok()).unwrap_or(0) == 1),
            _ => None,
        };
        out.push(MenuEntry { id, label: text("label").replace('_', ""), enabled: flag("enabled", true), separator: text("type") == "separator", toggle, depth: depth - 1 });
    }
    if depth == 0 || visible {
        for child in children {
            if let Ok(inner) = Layout::try_from(Value::from(child)) {
                flatten(inner, depth + 1, out);
            }
        }
    }
}

pub async fn menu_click(id: String, entry: i32) {
    let (Some(conn), Some(h)) = (CONN.get(), handle_of(&id)) else { return };
    let Some(path) = h.menu.clone() else { return };
    let Ok(p) = Proxy::new(conn, h.bus.clone(), path, MENU).await else { return };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
    if let Err(e) = p.call_method("Event", &(entry, "clicked", Value::I32(0), stamp)).await {
        tracing::warn!(?e, id, entry, "tray menu refused the click");
    }
    kick();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_named_by_what_it_calls_itself_never_by_its_internal_id() {
        assert_eq!(item_name("", "Claude", "Claude_status_icon_1"), "Claude", "an Electron item leaves its title empty and says its name in the tooltip (user, 2026-10-03: \"the title does not make sense wtf\" over \"Claude_status_icon_1\")");
        assert_eq!(item_name("Syncthing", "3 folders", "syncthing"), "Syncthing", "a title the item gives is its name");
        assert_eq!(item_name("", "", "slack_status_icon_2"), "slack", "with nothing else to go on, the numbering Electron adds is not part of the name");
        assert_eq!(item_name("  ", "", "nm-applet"), "nm-applet", "an id that is a name already is kept");
    }

    #[test]
    fn a_service_names_its_item_by_bus_and_path_whichever_half_the_app_sent() {
        assert_eq!(split_service(Some(":1.42"), "/StatusNotifierItem"), Some((":1.42".into(), "/StatusNotifierItem".into())), "a path alone belongs to the sender");
        assert_eq!(split_service(Some(":1.42"), ":1.7"), Some((":1.7".into(), "/StatusNotifierItem".into())), "a bus name alone means the well-known path");
        assert_eq!(split_service(None, "org.kde.StatusNotifierItem-12-1/StatusNotifierItem"), Some(("org.kde.StatusNotifierItem-12-1".into(), "/StatusNotifierItem".into())), "a watcher lists items as bus/path");
        assert_eq!(split_service(None, "/StatusNotifierItem"), None, "a path with no sender names nothing");
        assert_eq!(item_id(":1.7", "/StatusNotifierItem"), ":1.7/StatusNotifierItem", "the id is stable for as long as the app keeps its bus name");
    }

    #[test]
    fn a_pixmap_is_argb_on_the_wire_and_rgba_for_the_shell_and_the_largest_reasonable_one_wins() {
        let small: Pixmap = (1, 1, vec![0x80, 0x10, 0x20, 0x30]);
        let big: Pixmap = (2, 1, vec![0xff, 1, 2, 3, 0x00, 4, 5, 6]);
        let huge: Pixmap = (256, 1, vec![0; 256 * 4]);
        let icon = rgba_of(&[small.clone(), big.clone(), huge]).expect("an icon");
        assert_eq!((icon.w, icon.h), (2, 1), "the largest pixmap that is still icon-sized is chosen over a wallpaper-sized one");
        assert_eq!(icon.rgba, vec![1, 2, 3, 0xff, 4, 5, 6, 0x00], "alpha moves from the front to the back of every pixel");
        assert!(rgba_of(&[(2, 2, vec![0; 3])]).is_none(), "a pixmap whose bytes do not fit its size is refused");
        assert!(rgba_of(&[]).is_none());
        assert_eq!(rgba_of(&[small]).map(|i| i.rgba), Some(vec![0x10, 0x20, 0x30, 0x80]));
    }

    #[test]
    fn what_an_item_says_when_it_changes_is_heard_and_the_rest_is_left_to_the_poll() {
        for said in ["NewIcon", "NewAttentionIcon", "NewOverlayIcon", "NewStatus", "NewTitle", "NewToolTip"] {
            assert!(stirred(said), "{said} means what we hold is stale");
        }
        assert!(!stirred("NewMenu"), "the menu is read when it is opened, not held");
        assert!(!stirred("PropertiesChanged"), "an item that only says this is what the backstop poll is for");
        assert!(!stirred("NameOwnerChanged"), "that one is answered by looking at the name, not at the member");
    }

    #[test]
    fn a_watcher_we_host_against_saying_an_item_came_or_went_is_heard_rather_than_left_to_the_poll() {
        for said in ["StatusNotifierItemRegistered", "StatusNotifierItemUnregistered"] {
            assert!(stirred(said), "{said} from another process's watcher is the only word we get that the list changed");
        }
        assert!(!stirred("StatusNotifierHostRegistered"), "a host arriving changes no item");
    }

    #[test]
    fn a_status_the_spec_names_maps_and_anything_else_is_active() {
        assert_eq!(Status::parse("Passive"), Status::Passive);
        assert_eq!(Status::parse("NeedsAttention"), Status::Attention);
        assert_eq!(Status::parse("Active"), Status::Active);
        assert_eq!(Status::parse(""), Status::Active);
    }

    fn node(id: i32, props: &[(&str, Value<'static>)], children: Vec<Layout>) -> Layout {
        let props: HashMap<String, OwnedValue> = props.iter().map(|(k, v)| (k.to_string(), OwnedValue::try_from(v).expect("value"))).collect();
        let kids: Vec<OwnedValue> = children
            .into_iter()
            .map(|(id, p, c)| {
                let p: HashMap<String, Value<'static>> = p.into_iter().map(|(k, v)| (k, Value::from(v))).collect();
                let c: Vec<Value<'static>> = c.into_iter().map(Value::from).collect();
                OwnedValue::try_from(Value::from((id, p, c))).expect("child")
            })
            .collect();
        (id, props, kids)
    }

    #[test]
    fn a_menu_layout_flattens_into_rows_with_toggles_separators_and_submenus_one_level_deeper() {
        let root = node(
            0,
            &[],
            vec![
                node(1, &[("label", Value::from("_Show window")), ("enabled", Value::from(true))], vec![]),
                node(2, &[("type", Value::from("separator"))], vec![]),
                node(3, &[("label", Value::from("Mute")), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(1i32))], vec![]),
                node(4, &[("label", Value::from("Hidden")), ("visible", Value::from(false))], vec![node(40, &[("label", Value::from("never"))], vec![])]),
                node(5, &[("label", Value::from("Output")), ("children-display", Value::from("submenu"))], vec![node(51, &[("label", Value::from("Speakers")), ("toggle-type", Value::from("radio")), ("toggle-state", Value::from(0i32))], vec![])]),
                node(6, &[("label", Value::from("Quit")), ("enabled", Value::from(false))], vec![]),
            ],
        );
        let mut out = Vec::new();
        flatten(root, 0, &mut out);
        let ids: Vec<i32> = out.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![1, 2, 3, 5, 51, 6], "the root is not a row, a hidden entry and its children are skipped, a submenu's children follow it");
        assert_eq!(out[0].label, "Show window", "mnemonic underscores are not part of a label");
        assert!(out[1].separator);
        assert_eq!(out[2].toggle, Some(true));
        assert_eq!(out[4].toggle, Some(false));
        assert_eq!((out[3].depth, out[4].depth), (0, 1), "a submenu's children sit one level deeper");
        assert!(!out[5].enabled);
        assert!(out.iter().all(|e| e.id != 40));
    }
}
