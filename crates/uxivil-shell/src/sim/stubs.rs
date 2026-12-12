use std::path::{Path, PathBuf};
use std::time::Duration;

use uxivil_core::calendar::Ymd;
use uxivil_core::{apps, audio, battery, bluetooth, clock, events, files, hyprland, keyboard, media, network, notify, tray};
use uxivil_model::model::Msg;

pub const VOLUME: u8 = 40;
pub const SONG: &str = "Song";
pub const ARTIST: &str = "Artist";
pub const PLAYER_BUS: &str = "org.mpris.MediaPlayer2.sim";

pub fn audio() -> audio::Audio {
    audio::Audio {
        available: true,
        volume: VOLUME,
        muted: false,
        mic: Some(audio::Level { volume: 62, muted: false }),
        sinks: vec![
            audio::Node { id: 1, name: "Built-in Speakers".into(), default: true, ..Default::default() },
            audio::Node { id: 2, name: "Headphones".into(), default: false, ..Default::default() },
        ],
        sources: vec![audio::Node { id: 3, name: "Built-in Microphone".into(), default: true, ..Default::default() }],
        streams: vec![audio::Stream { id: 4, name: "Music".into(), volume: 80, muted: false }],
    }
}

pub fn network() -> network::Network {
    network::Network {
        available: true,
        wifi_enabled: true,
        wifi: Some(network::Wifi { ssid: "Kestrel".into(), signal: 82, freq_mhz: 5180, device: "wlan0".into() }),
        wired: false,
        vpns: vec![network::Vpn { name: "office".into(), active: false }],
        aps: vec![
            network::Ap { ssid: "Kestrel".into(), signal: 82, secured: true, active: true, known: Some("Kestrel".into()) },
            network::Ap { ssid: "Heron".into(), signal: 47, secured: true, active: false, known: Some("Heron".into()) },
        ],
    }
}

pub fn bluetooth() -> bluetooth::Bluetooth {
    bluetooth::Bluetooth { present: true, service: true, powered: true, discovering: false, blocked: false, devices: Vec::new() }
}

pub fn battery() -> battery::Battery {
    battery::Battery { percent: Some(74), charging: false }
}

pub fn keyboard() -> keyboard::Keyboard {
    let layouts = vec![layout("us", ""), layout("lt", "")];
    keyboard::Keyboard { active: layouts[0].code.clone(), layouts, index: 0 }
}

fn layout(code: &str, variant: &str) -> keyboard::Layout {
    keyboard::Layout { code: code.into(), variant: variant.into() }
}

pub fn media() -> media::Media {
    media::Media {
        players: vec![media::Player {
            bus: PLAYER_BUS.into(),
            identity: "Simulator".into(),
            playing: true,
            title: SONG.into(),
            artist: ARTIST.into(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            track: "/sim/track/1".into(),
            art_url: String::new(),
            length: Duration::from_secs(200),
            position: Duration::from_secs(48),
        }],
    }
}

pub const ART_COLOR: (u8, u8, u8) = (200, 40, 40);

pub fn art_url() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join("uxivil-sim-media-art");
    std::fs::create_dir_all(&dir).ok();
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!("cover-{n}.png"));
    let (r, g, b) = ART_COLOR;
    let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([r, g, b, 255]));
    img.save(&path).ok();
    format!("file://{}", path.to_str().unwrap())
}

pub fn media_with_art() -> media::Media {
    let mut m = media();
    m.players[0].art_url = art_url();
    m
}

pub fn notifications() -> notify::Notifications {
    notify::Notifications { available: true, paused: false, waiting: 0, items: vec![notif(1, "Mail", "Two new messages", "From Robin and Sam", 90), notif(2, "Calendar", "Standup in 10 minutes", "Daily sync", 12)] }
}

pub fn many_notifications(n: u32) -> notify::Notifications {
    let items = (1..=n).map(|i| notif(i, "Mail", "A message", "from somebody", 30)).collect();
    notify::Notifications { available: true, paused: false, waiting: 0, items }
}

pub fn notified_apps_sample() -> notify::Notifications {
    notify::Notifications {
        available: true,
        paused: false,
        waiting: 0,
        items: vec![
            notif(1, "Mail", "Two new messages", "From Robin and Sam", 90),
            notif(2, "Calendar", "Standup in 10 minutes", "Daily sync", 12),
            notif(3, "Chat", "New message", "From Robin", 2),
        ],
    }
}

fn notif(id: u32, app: &str, summary: &str, body: &str, age_secs: u64) -> notify::Notif {
    notify::Notif {
        id,
        app: app.into(),
        summary: summary.into(),
        body: body.into(),
        age_secs,
        urgent: false,
        icon: None,
        entry: None,
        timeout_ms: None,
        transient: false,
        default_action: true,
        actions: vec![("open".into(), "Open".into())],
        reply: None,
        fresh: false,
        serial: id,
    }
}

pub fn replyable(id: u32) -> notify::Notif {
    notify::Notif { reply: Some(notify::Reply { placeholder: "Reply to Robin".into(), submit: "Send".into() }), ..popup_with_actions(id) }
}

pub fn popup_with_actions(id: u32) -> notify::Notif {
    notify::Notif {
        id,
        app: "Chat".into(),
        summary: "New message".into(),
        body: "From Robin".into(),
        age_secs: 0,
        urgent: false,
        icon: None,
        entry: None,
        timeout_ms: None,
        transient: false,
        default_action: true,
        actions: vec![("open".into(), "Open".into()), ("later".into(), "Later".into())],
        reply: None,
        fresh: true,
        serial: id,
    }
}

pub fn workspaces() -> hyprland::State {
    hyprland::State {
        workspaces: vec![
            hyprland::Workspace { id: 1, name: "1".into(), windows: 2 },
            hyprland::Workspace { id: 2, name: "2".into(), windows: 1 },
            hyprland::Workspace { id: 3, name: "3".into(), windows: 0 },
        ],
        active: 1,
        title: "Terminal".into(),
        windows: vec![
            window("0x1", "foot", "Terminal", 1, true),
            window("0x2", "firefox", "Simulator notes", 1, false),
            window("0x3", "files", "Downloads", 2, false),
        ],
    }
}

fn window(address: &str, class: &str, title: &str, workspace_id: i32, focused: bool) -> hyprland::Window {
    hyprland::Window { address: address.into(), class: class.into(), title: title.into(), workspace_id, focused, pid: 0 }
}

pub fn many_apps(n: usize) -> Vec<apps::App> {
    (0..n)
        .map(|i| apps::App { id: format!("app-{i}.desktop"), name: format!("App {i}"), comment: String::new(), exec: "/bin/true".into(), ..Default::default() })
        .collect()
}

pub fn apps() -> Vec<apps::App> {
    [
        ("firefox.desktop", "Firefox", "Web browser"),
        ("files.desktop", "Files", "Browse the file system"),
        ("finance.desktop", "Finance", "Track spending"),
        ("terminal.desktop", "Terminal", "Run commands"),
        ("settings.desktop", "Settings", "Configure the system"),
        ("music.desktop", "Music", "Play music"),
    ]
    .into_iter()
    .map(|(id, name, comment)| apps::App {
        id: id.into(),
        name: name.into(),
        comment: comment.into(),
        exec: "/bin/true".into(),
        terminal: false,
        icon: String::new(),
        wm_class: String::new(),
        icon_path: None,
        icon_rgba: None,
        mimes: match id {
            "files.desktop" => vec!["inode/directory".into()],
            "firefox.desktop" => vec!["x-scheme-handler/http".into(), "text/html".into()],
            "music.desktop" => vec!["audio/mpeg".into()],
            _ => Vec::new(),
        },
    })
    .collect()
}

pub fn calendar_events(today: Ymd) -> (i32, u32, Vec<events::Event>) {
    let day = |d: u32| Ymd { year: today.year, month: today.month, day: d };
    let at = |calendar: &str, uid: &str| Some(format!("https://caldav.fastmail.com/dav/calendars/user/user/{calendar}/{uid}.ics"));
    let out = vec![
        events::Event { day: day(today.day), minute: Some(9 * 60 + 30), end: Some(10 * 60), summary: "Standup".into(), uid: "sim-1".into(), lead: Some(10), calendar: "Work".into(), local: false, href: at("Work", "sim-1"), repeat: events::Repeat::Every(events::Every::Day, 1) },
        events::Event {
            day: day(today.day.saturating_add(2).min(27)),
            minute: Some(18 * 60),
            end: Some(19 * 60),
            summary: "Dinner with Robin".into(),
            uid: "sim-2".into(),
            lead: Some(30),
            calendar: "Home".into(),
            local: false,
            href: at("Home", "sim-2"),
            repeat: events::Repeat::Never,
        },
        events::Event { day: day(20), minute: Some(10 * 60), end: Some(11 * 60), summary: "Brunch".into(), uid: "sim-3".into(), lead: None, calendar: "Home".into(), local: false, href: at("Home", "sim-3"), repeat: events::Repeat::Never },
        events::Event { day: day(20), minute: Some(14 * 60), end: Some(15 * 60), summary: "Laundry".into(), uid: "sim-4".into(), lead: None, calendar: "Local".into(), local: true, href: None, repeat: events::Repeat::Never },
        events::Event { day: day(20), minute: Some(19 * 60), end: Some(20 * 60), summary: "Call Mum".into(), uid: "sim-5".into(), lead: Some(10), calendar: "Home".into(), local: false, href: at("Home", "sim-5"), repeat: events::Repeat::Never },
    ];
    (today.year, today.month, out)
}

pub fn today() -> Ymd {
    Ymd { year: 2026, month: 9, day: 12 }
}

pub fn clock() -> clock::Clock {
    clock::Clock {
        time: "09:20".into(),
        date: "2026-09-12".into(),
        today: Some(today()),
        minute: Some(9 * 60 + 20),
        times: vec!["09:20".into(), "09:20:11".into(), "09:20 AM".into()],
        dates: vec!["2026-09-12".into(), "12.09.2026".into(), "Sat 12 Sep".into()],
    }
}

pub fn scratch_dir() -> std::io::Result<PathBuf> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("uxivil-sim-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("Projects"))?;
    std::fs::create_dir_all(dir.join("Pictures"))?;
    std::fs::create_dir_all(dir.join("a extremely long folder name that certainly wraps across several lines of text"))?;
    std::fs::write(dir.join("notes.md"), b"simulator notes\n")?;
    std::fs::write(dir.join("report.pdf"), b"%PDF-1.4\n")?;
    std::fs::write(dir.join("song.flac"), b"fLaC")?;
    picture(&dir.join("Pictures/shot.png"))?;
    picture(&dir.join("holiday.png"))?;
    Ok(dir)
}

fn picture(path: &Path) -> std::io::Result<()> {
    let side = 96u32;
    let img = image::RgbaImage::from_fn(side, side, |x, y| {
        let k = (x + y) as f32 / (2.0 * side as f32);
        image::Rgba([(40.0 + 180.0 * k) as u8, (90.0 + 60.0 * (1.0 - k)) as u8, (200.0 - 60.0 * k) as u8, 255])
    });
    img.save(path).map_err(|e| std::io::Error::other(e.to_string()))
}

pub fn listing(gen: u64, dir: &Path) -> files::Files {
    let entries = read_entries(dir);
    files::Files { gen, dir: Some(dir.to_path_buf()), entries, recent: read_entries(dir).into_iter().filter(|e| !e.dir).take(3).collect(), downloads: Vec::new(), places: vec![place(dir)] }
}

fn place(dir: &Path) -> files::Entry {
    files::Entry { name: "Home".into(), path: dir.to_path_buf(), dir: true, hidden: false, size: 0, kind: files::Kind::Home, thumb: None, at: 0 }
}

fn read_entries(dir: &Path) -> Vec<files::Entry> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<files::Entry> = read
        .flatten()
        .map(|e| {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let is_dir = path.is_dir();
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            files::Entry { kind: files::kind_of(&name, is_dir), hidden: name.starts_with('.'), dir: is_dir, size, name, path, thumb: None, at: 0 }
        })
        .collect();
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    files::pictured(&mut out);
    out
}

pub fn caldav() -> uxivil_core::caldav::Remote {
    let cal = |name: &str, events: usize| uxivil_core::caldav::Calendar {
        account: "Fastmail".into(),
        name: name.into(),
        url: format!("https://caldav.fastmail.com/dav/calendars/user/user/{name}/"),
        color: None,
        tag: None,
        events,
    };
    uxivil_core::caldav::Remote {
        accounts: vec![uxivil_core::caldav::Status {
            account: "Fastmail".into(),
            list: vec![cal("Work", 1), cal("Home", 3)],
            error: None,
            writable: true,
        }],
        syncing: false,
    }
}

pub fn probed(provider: uxivil_core::caldav::Provider) -> Result<String, String> {
    let found = match provider {
        uxivil_core::caldav::Provider::Ics => uxivil_core::caldav::Found { calendars: Vec::new(), events: 12 },
        _ => uxivil_core::caldav::Found { calendars: vec!["Work".into(), "Home".into(), "Birthdays".into()], events: 0 },
    };
    Ok(uxivil_core::caldav::said(&found, provider))
}

pub fn samples(dir: &Path) -> Vec<Msg> {
    let (y, m, evs) = calendar_events(today());
    vec![
        Msg::Caldav(caldav()),
        Msg::Clock(clock()),
        Msg::Audio(audio()),
        Msg::Net(network()),
        Msg::Bt(bluetooth()),
        Msg::Bat(battery()),
        Msg::Kb(keyboard()),
        Msg::Notif(notifications()),
        Msg::Media(media()),
        Msg::Ws(workspaces()),
        Msg::AppsLoaded(apps()),
        Msg::Files(listing(0, dir)),
        Msg::EventsLoaded(y, m, evs),
    ]
}

pub const TRAY_DOT: &str = ":1.7/StatusNotifierItem";
pub const TRAY_LETTER: &str = ":1.9/StatusNotifierItem";

pub fn tray() -> tray::Tray {
    tray::Tray {
        available: true,
        items: vec![
            tray::Item { id: TRAY_DOT.into(), title: "Dot".into(), status: tray::Status::Active, icon: Some(dot(22, [0x4c, 0xaf, 0x50])), tooltip: "Dot is running".into(), menu: true },
            tray::Item { id: TRAY_LETTER.into(), title: "Keeper".into(), status: tray::Status::Active, icon: None, tooltip: String::new(), menu: false },
        ],
    }
}

pub fn tray_menu() -> Vec<tray::MenuEntry> {
    vec![
        tray::MenuEntry { id: 1, label: "Show window".into(), enabled: true, separator: false, toggle: None, depth: 0 },
        tray::MenuEntry { id: 2, label: "Mute".into(), enabled: true, separator: false, toggle: Some(true), depth: 0 },
        tray::MenuEntry { id: 3, label: String::new(), enabled: true, separator: true, toggle: None, depth: 0 },
        tray::MenuEntry { id: 4, label: "Update".into(), enabled: false, separator: false, toggle: None, depth: 0 },
        tray::MenuEntry { id: 5, label: "Quit".into(), enabled: true, separator: false, toggle: None, depth: 0 },
    ]
}

fn dot(side: u32, rgb: [u8; 3]) -> apps::Icon {
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    let r = side as f32 / 2.0;
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let inside = dx * dx + dy * dy <= (r - 1.0) * (r - 1.0);
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], if inside { 255 } else { 0 }]);
        }
    }
    apps::Icon { w: side, h: side, rgba }
}

pub fn activity_days() -> Vec<u32> {
    (0..uxivil_core::scripts::MAX_DAYS as u32).map(|i| if i % 7 == 5 || i % 11 == 3 { 0 } else { (i * 37 + i * i * 13) % 400 }).collect()
}

pub fn scripts() -> uxivil_core::scripts::Scripts {
    use uxivil_core::scripts::{Kind, Script, Scripts};
    let make = |id: &str, kind: Kind, label: &str, group: &str, icon: &str, text: &str, detail: &str, state: bool| Script {
        id: id.into(),
        path: std::path::PathBuf::from(format!("/tmp/uxivil-sim-scripts/{id}")),
        kind,
        label: label.into(),
        group: group.into(),
        icon: icon.into(),
        every: 60,
        text: text.into(),
        detail: detail.into(),
        state,
        ..Script::default()
    };
    Scripts {
        available: true,
        items: vec![
            make("api-usage", Kind::Widget, "API usage", "API", "\u{f0e0e}", "5 h 12 m", "weekly 18%", false),
            make("api-credits", Kind::Action, "Credits", "API", "\u{f0114}", "$12.40", "", false),
            make("stay-awake", Kind::Action, "Stay awake", "", "\u{f0176}", "", "", true),
            make("disk-free", Kind::Widget, "Disk", "", "\u{f02ca}", "412 GB", "", false),
            Script { days: activity_days(), day: Some(uxivil_core::calendar::Ymd { year: 2026, month: 10, day: 4 }), ..make("api-activity", Kind::Widget, "API", "API", "\u{f06c4}", "190 today", "", false) },
        ],
    }
}

pub const AUTH_MESSAGE: &str = "Authentication is needed to run `/run/current-system/sw/bin/true' as the super user";
pub const AUTH_LONG: &str = "Authentication is needed to run `/nix/store/0123456789abcdefghijklmnopqrstuv-coreutils-9.5/bin/true --a-flag --another-flag value and more' as the super user";

pub fn auth(stage: &str) -> Option<uxivil_core::polkit::Auth> {
    use uxivil_core::polkit::{Ask, Auth, Question, TRY_AGAIN};
    let ask = Ask { id: 1, message: AUTH_MESSAGE.into(), user: "user".into(), ..Default::default() };
    let password = Some(Question { label: "Password: ".into(), echo: false });
    let asks = match stage {
        "none" => vec![],
        "finger" => vec![Ask { info: Some("Place your finger on the fingerprint reader".into()), ..ask }],
        "password" => vec![Ask { question: password, asked: 1, ..ask }],
        "checking" => vec![Ask { asked: 1, ..ask }],
        "wrong" => vec![Ask { question: password, asked: 2, error: Some(TRY_AGAIN.into()), ..ask }],
        "all" => vec![Ask { message: AUTH_LONG.into(), question: password, asked: 2, info: Some("Place your finger on the fingerprint reader".into()), error: Some(TRY_AGAIN.into()), ..ask }],
        _ => return None,
    };
    Some(Auth { answering: true, asks })
}

pub fn clipboard_with_picture() -> uxivil_core::clipboard::Clipboard {
    use uxivil_core::clipboard::{Clipboard, Picture, THUMB};
    let entry = "\u{1}image:00000000000000aa.png".to_string();
    let rgba = (0..THUMB * THUMB).flat_map(|i| [(i % THUMB * 7) as u8, 120, (i / THUMB * 7) as u8, 255]).collect();
    let thumb = uxivil_core::apps::Icon { w: THUMB, h: THUMB, rgba };
    Clipboard {
        available: true,
        entries: vec![entry.clone(), "\u{1}image:00000000000000bb.png".into(), "hello there".into(), "second entry".into()],
        pictures: vec![Picture { entry, w: 1920, h: 1080, thumb: Some(thumb) }],
    }
}
