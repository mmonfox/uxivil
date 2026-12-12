use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tokio::sync::watch;
use zbus::object_server::SignalContext;
use zbus::zvariant::{OwnedValue, Value};

use super::{history, plain, Notif, Notifications, Reply, HISTORY_MAX};
use crate::apps;

pub const REPLY_ACTION: &str = "inline-reply";
const REPLY_PLACEHOLDER_HINT: &str = "x-kde-reply-placeholder-text";
const REPLY_SUBMIT_HINT: &str = "x-kde-reply-submit-button-text";
const DEFAULT_REPLY_PLACEHOLDER: &str = "Reply";
const DEFAULT_REPLY_SUBMIT: &str = "Send";

pub const CLOSED_EXPIRED: u32 = 1;
pub const CLOSED_DISMISSED: u32 = 2;
pub const CLOSED_REQUESTED: u32 = 3;
pub const ICON_PX: u32 = 48;
pub const DEFAULT_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gone {
    Expired,
    Dismissed,
    Acted,
    Requested,
}

pub fn reason_of(gone: Gone) -> u32 {
    match gone {
        Gone::Expired => CLOSED_EXPIRED,
        Gone::Dismissed | Gone::Acted => CLOSED_DISMISSED,
        Gone::Requested => CLOSED_REQUESTED,
    }
}

struct Store {
    items: Vec<(Instant, Notif)>,
    next: u32,
    paused: bool,
    waiting: u32,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Store { items: Vec::new(), next: 1, paused: false, waiting: 0 }))
}

fn feed() -> &'static Mutex<Option<watch::Sender<Notifications>>> {
    static FEED: OnceLock<Mutex<Option<watch::Sender<Notifications>>>> = OnceLock::new();
    FEED.get_or_init(|| Mutex::new(None))
}

static OWNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn owned() -> bool {
    OWNED.load(std::sync::atomic::Ordering::Relaxed)
}

fn snapshot(s: &Store) -> Notifications {
    let now = Instant::now();
    Notifications {
        available: true,
        paused: s.paused,
        waiting: s.waiting,
        items: s
            .items
            .iter()
            .map(|(at, n)| {
                let mut out = n.clone();
                out.age_secs = now.saturating_duration_since(*at).as_secs();
                out
            })
            .collect(),
    }
}

fn publish() {
    let snap = { snapshot(&crate::lock::held(store())) };
    history::remember();
    if let Some(tx) = crate::lock::held(feed()).as_ref() {
        crate::poll::publish(tx, snap);
    }
}

fn u8_of(hints: &HashMap<String, OwnedValue>, key: &str) -> Option<u8> {
    hints.get(key).and_then(|v| u8::try_from(&**v).ok())
}

fn str_of(hints: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    hints.get(key).and_then(|v| <&str>::try_from(&**v).ok()).filter(|s| !s.is_empty()).map(str::to_string)
}

fn bool_of(hints: &HashMap<String, OwnedValue>, key: &str) -> bool {
    hints.get(key).and_then(|v| bool::try_from(&**v).ok()).unwrap_or(false)
}

pub fn reply_of(actions: &[String], hints: &HashMap<String, OwnedValue>) -> Option<Reply> {
    actions.chunks(2).any(|c| c.first().is_some_and(|k| k == REPLY_ACTION)).then(|| Reply {
        placeholder: str_of(hints, REPLY_PLACEHOLDER_HINT).unwrap_or_else(|| DEFAULT_REPLY_PLACEHOLDER.to_string()),
        submit: str_of(hints, REPLY_SUBMIT_HINT).unwrap_or_else(|| DEFAULT_REPLY_SUBMIT.to_string()),
    })
}

pub fn image_of(hints: &HashMap<String, OwnedValue>) -> Option<apps::Icon> {
    ["image-data", "image_data", "icon_data"].iter().filter_map(|key| hints.get(*key)).filter_map(raw_of).find_map(from_raw)
}

type RawImage = (i32, i32, i32, bool, i32, i32, Vec<u8>);

fn raw_of(v: &OwnedValue) -> Option<RawImage> {
    let Value::Structure(s) = &**v else { return None };
    let f = s.fields();
    if f.len() < 7 {
        return None;
    }
    let bytes = match &f[6] {
        Value::Array(a) => a.iter().map(|b| u8::try_from(b).unwrap_or(0)).collect(),
        _ => return None,
    };
    Some((
        i32::try_from(&f[0]).ok()?,
        i32::try_from(&f[1]).ok()?,
        i32::try_from(&f[2]).ok()?,
        bool::try_from(&f[3]).ok()?,
        i32::try_from(&f[4]).ok()?,
        i32::try_from(&f[5]).ok()?,
        bytes,
    ))
}

pub fn from_raw(raw: (i32, i32, i32, bool, i32, i32, Vec<u8>)) -> Option<apps::Icon> {
    let (w, h, stride, alpha, bits, channels, data) = raw;
    if w <= 0 || h <= 0 || bits != 8 || !(3..=4).contains(&channels) {
        return None;
    }
    let (w, h, stride, channels) = (w as usize, h as usize, stride as usize, channels as usize);
    if data.len() < (h - 1) * stride + w * channels {
        return None;
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let p = y * stride + x * channels;
            rgba.extend_from_slice(&[data[p], data[p + 1], data[p + 2]]);
            rgba.push(if alpha && channels == 4 { data[p + 3] } else { 255 });
        }
    }
    Some(apps::Icon { w: w as u32, h: h as u32, rgba })
}

fn timeout_of(expire: i32) -> Option<u64> {
    match expire {
        0 => None,
        t if t < 0 => Some(DEFAULT_MS),
        t => Some(t as u64),
    }
}

pub struct Server;

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let urgent = u8_of(&hints, "urgency").unwrap_or(1) >= 2;
        let entry = str_of(&hints, "desktop-entry");
        let image = image_of(&hints);
        let path = str_of(&hints, "image-path").or_else(|| str_of(&hints, "image_path"));
        let hunt = image.is_none();
        let named = if hunt { path.or_else(|| (!app_icon.is_empty()).then(|| app_icon.clone())).or_else(|| entry.clone()) } else { None };
        let icon = match image {
            Some(i) => Some(i),
            None => match named {
                Some(name) => tokio::task::spawn_blocking(move || apps::icon_for(&[name], ICON_PX)).await.ok().flatten(),
                None => None,
            },
        };
        let reply = reply_of(&actions, &hints);
        let pairs = actions.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].clone(), c[1].clone())).filter(|(k, _)| k != "default" && k != REPLY_ACTION).collect();
        let mut s = crate::lock::held(store());
        let id = if replaces_id > 0 { replaces_id } else { s.next };
        s.next = s.next.max(id) + 1;
        let notif = Notif {
            id,
            app: plain(&app_name),
            summary: plain(&summary),
            body: {
                let b = plain(&body);
                if b == plain(&summary) {
                    String::new()
                } else {
                    b
                }
            },
            age_secs: 0,
            urgent,
            icon,
            entry,
            timeout_ms: timeout_of(expire_timeout),
            transient: bool_of(&hints, "transient"),
            default_action: actions.chunks(2).any(|c| c.first().is_some_and(|k| k == "default")),
            actions: pairs,
            reply,
            fresh: !s.paused,
            serial: serial(),
        };
        if s.paused {
            s.waiting = s.waiting.saturating_add(1);
        }
        s.items.retain(|(_, n)| n.id != id);
        s.items.insert(0, (Instant::now(), notif));
        s.items.truncate(HISTORY_MAX);
        drop(s);
        publish();
        id
    }

    async fn close_notification(&self, #[zbus(signal_context)] emitter: SignalContext<'_>, id: u32) {
        if drop_item(id) {
            let _ = Self::notification_closed(&emitter, id, reason_of(Gone::Requested)).await;
            publish();
        }
    }

    fn get_capabilities(&self) -> Vec<String> {
        ["body", "actions", "icon-static", "persistence", REPLY_ACTION].iter().map(|s| s.to_string()).collect()
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        ("uxivil".into(), "uxivil".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }

    #[zbus(signal)]
    async fn notification_closed(emitter: &SignalContext<'_>, id: u32, reason: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalContext<'_>, id: u32, key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_replied(emitter: &SignalContext<'_>, id: u32, text: String) -> zbus::Result<()>;
}

pub(super) fn current_items() -> Vec<(Instant, Notif)> {
    crate::lock::held(store()).items.clone()
}

pub(super) fn restore(items: Vec<(Instant, Notif)>) {
    let mut s = crate::lock::held(store());
    s.next = items.iter().map(|(_, n)| n.id).max().unwrap_or(0) + 1;
    s.items = items;
}

fn serial() -> u32 {
    static SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn drop_item(id: u32) -> bool {
    let mut s = crate::lock::held(store());
    let before = s.items.len();
    s.items.retain(|(_, n)| n.id != id);
    s.items.len() != before
}

fn emitter() -> &'static Mutex<Option<SignalContext<'static>>> {
    static EMITTER: OnceLock<Mutex<Option<SignalContext<'static>>>> = OnceLock::new();
    EMITTER.get_or_init(|| Mutex::new(None))
}

enum Told {
    Action(String),
    Reply(String),
}

async fn tell(id: u32, told: Option<Told>, gone: Gone) {
    let Some(e) = crate::lock::held(emitter()).clone() else { return };
    match told {
        Some(Told::Action(key)) => {
            let _ = Server::action_invoked(&e, id, key).await;
        }
        Some(Told::Reply(text)) => {
            let _ = Server::notification_replied(&e, id, text).await;
        }
        None => {}
    }
    let _ = Server::notification_closed(&e, id, reason_of(gone)).await;
}

async fn finish(id: u32, told: Option<Told>, gone: Gone) {
    let _ = drop_item(id);
    tell(id, told, gone).await;
    publish();
}

pub async fn close(id: u32, expired: bool) {
    finish(id, None, if expired { Gone::Expired } else { Gone::Dismissed }).await;
}

pub async fn close_all() {
    let ids: Vec<u32> = crate::lock::held(store()).items.iter().map(|(_, n)| n.id).collect();
    for id in ids {
        let _ = drop_item(id);
        tell(id, None, Gone::Dismissed).await;
    }
    publish();
}

pub async fn invoke(id: u32, key: String) {
    finish(id, Some(Told::Action(key)), Gone::Acted).await;
}

pub async fn reply(id: u32, text: String) {
    finish(id, Some(Told::Reply(text)), Gone::Dismissed).await;
}

pub fn post(app: &str, summary: &str, body: &str) {
    {
        let mut s = crate::lock::held(store());
        let id = s.next;
        s.next += 1;
        let notif = Notif {
            id,
            app: plain(app),
            summary: plain(summary),
            body: plain(body),
            age_secs: 0,
            urgent: false,
            timeout_ms: None,
            fresh: !s.paused,
            serial: serial(),
            ..Notif::default()
        };
        if s.paused {
            s.waiting = s.waiting.saturating_add(1);
        }
        s.items.insert(0, (Instant::now(), notif));
        s.items.truncate(HISTORY_MAX);
    }
    publish();
}

pub fn pause(on: bool) {
    {
        let mut s = crate::lock::held(store());
        s.paused = on;
        if !on {
            s.waiting = 0;
        }
    }
    publish();
}

pub async fn serve(tx: watch::Sender<Notifications>) -> zbus::Result<()> {
    let conn = zbus::connection::Builder::session()?.serve_at("/org/freedesktop/Notifications", Server)?.build().await?;
    let flags = [zbus::fdo::RequestNameFlags::ReplaceExisting, zbus::fdo::RequestNameFlags::DoNotQueue];
    let reply = crate::bus::claimed(conn.request_name_with_flags("org.freedesktop.Notifications", flags.into_iter().collect()).await)?;
    if reply != zbus::fdo::RequestNameReply::PrimaryOwner {
        tracing::warn!(?reply, "another notification daemon holds org.freedesktop.Notifications");
        return Err(zbus::Error::NameTaken);
    }
    let object = conn.object_server().interface::<_, Server>("/org/freedesktop/Notifications").await?;
    *crate::lock::held(emitter()) = Some(object.signal_context().to_owned());
    *crate::lock::held(feed()) = Some(tx);
    OWNED.store(true, std::sync::atomic::Ordering::Relaxed);
    history::recall();
    publish();
    tokio::spawn(async move {
        let _hold = conn;
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            publish();
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_a_notification_goes_away_maps_to_its_close_reason() {
        assert_eq!(reason_of(Gone::Expired), 1, "a timeout closes with reason 1");
        assert_eq!(reason_of(Gone::Dismissed), 2, "a swipe or the dismiss button closes with reason 2");
        assert_eq!(reason_of(Gone::Acted), 2, "tapping an action closes with reason 2 as well");
        assert_eq!(reason_of(Gone::Requested), 3, "CloseNotification closes with reason 3");
    }

    #[test]
    fn a_timeout_of_zero_never_expires_and_a_negative_one_is_the_default() {
        assert_eq!(timeout_of(0), None);
        assert_eq!(timeout_of(-1), Some(DEFAULT_MS));
        assert_eq!(timeout_of(2500), Some(2500));
    }

    #[test]
    fn raw_image_data_becomes_rgba_and_bad_data_is_refused() {
        let rgb = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let icon = from_raw((2, 2, 6, false, 8, 3, rgb)).expect("rgb");
        assert_eq!((icon.w, icon.h), (2, 2));
        assert_eq!(icon.rgba.len(), 16);
        assert_eq!(&icon.rgba[0..4], &[1, 2, 3, 255]);
        assert_eq!(&icon.rgba[4..8], &[4, 5, 6, 255]);
        assert!(from_raw((2, 2, 6, false, 8, 3, vec![0; 3])).is_none(), "short buffer");
        assert!(from_raw((2, 2, 8, true, 16, 4, vec![0; 64])).is_none(), "16 bit channels");
        assert!(from_raw((0, 2, 0, false, 8, 3, vec![])).is_none(), "no width");
    }

    #[test]
    fn a_padded_stride_is_honoured() {
        let mut data = vec![0u8; 2 * 10];
        data[0..4].copy_from_slice(&[9, 9, 9, 255]);
        data[10..14].copy_from_slice(&[7, 7, 7, 128]);
        let icon = from_raw((1, 2, 10, true, 8, 4, data)).expect("padded");
        assert_eq!(icon.rgba, vec![9, 9, 9, 255, 7, 7, 7, 128]);
    }

    #[test]
    fn a_notification_that_asks_for_a_reply_gets_a_field_and_the_reply_key_is_never_a_pill() {
        let hints: HashMap<String, OwnedValue> = [
            ("x-kde-reply-placeholder-text".to_string(), OwnedValue::try_from(Value::from("Reply to Robin")).expect("value")),
            ("x-kde-reply-submit-button-text".to_string(), OwnedValue::try_from(Value::from("Send it")).expect("value")),
        ]
        .into_iter()
        .collect();
        let actions: Vec<String> = ["inline-reply", "Reply", "open", "Open"].iter().map(|s| s.to_string()).collect();
        let reply = reply_of(&actions, &hints).expect("the inline-reply action asks for a field");
        assert_eq!(reply.placeholder, "Reply to Robin");
        assert_eq!(reply.submit, "Send it");
        assert!(reply_of(&["open".to_string(), "Open".to_string()], &hints).is_none(), "without the action the hints alone open nothing");
        let bare = reply_of(&actions, &HashMap::new()).expect("the field does not need the hints");
        assert_eq!((bare.placeholder.as_str(), bare.submit.as_str()), (DEFAULT_REPLY_PLACEHOLDER, DEFAULT_REPLY_SUBMIT));
        assert!(Server.get_capabilities().iter().any(|c| c == REPLY_ACTION), "the app is told replies are welcome");
    }
}
