use uxivil_core::{apps, audio, bluetooth, caffeine, caldav, calendars, clipboard, color, config, emoji, events, hyprland, keyboard, media, network, notify, polkit, profiles, session, typing, wallpaper};
use uxivil_model::model::{Action, Msg};

use crate::{Message, Task};

const FOCUS_HANDOFF_MS: u64 = 120;

fn done<T>(_: T) -> Message {
    Message::Noop
}

fn reply(msg: Msg) -> Message {
    Message::Model(msg)
}

pub fn run(action: Action) -> Task {
    use iced::Task as T;
    match action {
        Action::SetVolume(p) => T::perform(audio::set_volume(p), done),
        Action::SetMicVolume(p) => T::perform(audio::set_mic_volume(p), done),
        Action::SetStreamVolume(id, p) => T::perform(audio::set_stream_volume(id, p), done),
        Action::ToggleMute => T::perform(audio::toggle_mute(), done),
        Action::ToggleMicMute => T::perform(audio::toggle_mic_mute(), done),
        Action::ToggleStreamMute(id) => T::perform(audio::toggle_stream_mute(id), done),
        Action::SetDefaultNode(id) => T::perform(audio::set_default(id), done),
        Action::SetBacklight(p) => T::perform(session::set_backlight(p), done),
        Action::SetWifi(on) => T::perform(network::set_wifi(on), done),
        Action::Rescan => T::perform(network::rescan(), done),
        Action::Connect(ap, pw) => {
            let ssid = ap.ssid.clone();
            T::perform(network::connect(ap, pw), move |r| reply(Msg::WifiResult(ssid.clone(), r.err())))
        }
        Action::Disconnect(dev) => T::perform(network::disconnect(dev), done),
        Action::Forget(profile) => T::perform(network::forget(profile), done),
        Action::SetVpn(name, on) => T::perform(network::set_vpn(name, on), |r| match r {
            Ok(()) => Message::Noop,
            Err(e) => reply(Msg::Toast(e)),
        }),
        Action::SetBt(on) => T::perform(bluetooth::set_powered(on), |r| reply(Msg::BtResult(r.err()))),
        Action::SetDiscovering(on) => T::perform(bluetooth::set_discovering(on), done),
        Action::BtConnect(path) => T::perform(bluetooth::connect(path), |r| reply(Msg::BtResult(r.err()))),
        Action::BtDisconnect(path) => T::perform(bluetooth::disconnect(path), done),
        Action::BtForget(path) => T::perform(bluetooth::forget(path), done),
        Action::SetAirplane(on) => T::perform(session::set_airplane(on), done),
        Action::SetDnd(on) => T::perform(notify::set_paused(on), done),
        Action::SetNight(on) => T::perform(session::set_night_light(on), done),
        Action::KbSwitch(i) => T::perform(keyboard::switch(i), done),
        Action::NotifRemove(id) => T::perform(notify::remove(id), done),
        Action::NotifExpire(id) => T::perform(notify::expire(id), done),
        Action::NotifActivate(id, key) => T::perform(notify::activate(id, key), done),
        Action::NotifReply(id, text) => T::perform(notify::reply(id, text), done),
        Action::NotifClear => T::perform(notify::clear(), done),
        Action::TrayActivate(id) => T::perform(uxivil_core::tray::activate(id), done),
        Action::TrayMenu(id) => T::perform(async move { let entries = uxivil_core::tray::menu(id.clone()).await; (id, entries) }, |(id, entries)| reply(Msg::TrayMenuLoaded(id, entries))),
        Action::TrayMenuClick(id, entry) => T::perform(uxivil_core::tray::menu_click(id, entry), done),
        Action::MediaPlayPause(bus) => T::perform(media::play_pause(bus), done),
        Action::MediaNext(bus) => T::perform(media::next(bus), done),
        Action::MediaPrev(bus) => T::perform(media::previous(bus), done),
        Action::MediaSeek(bus, track, to) => T::perform(media::seek(bus, track, to), done),
        Action::MediaRaise(bus) => T::perform(media::raise(bus), done),
        Action::Lock => T::perform(session::lock(), done),
        Action::Suspend => T::perform(session::suspend(), done),
        Action::SaveLayout(_, file, names) => T::perform(config::save_state(file, names), done),
        Action::ResetLayout(names) => T::perform(config::reset_layout(names), done),
        Action::SaveMuted(apps) => T::perform(notify::save_muted(apps), done),
        Action::CalAdd(draft) => T::perform(cal_add(draft), saved),
        Action::CalDelete(event) => T::perform(cal_delete(event, false), saved),
        Action::CalDeleteSeries(event) => T::perform(cal_delete(event, true), saved),
        Action::CalEdit(event, draft) => T::perform(cal_edit(event, draft), saved),
        Action::CalAccountAdd(editing, provider, entry) => T::perform(
            async move {
                match editing {
                    Some(name) => caldav::edit(name, provider, entry).await,
                    None => caldav::add(provider, entry).await.map(|_| ()),
                }
            },
            |r| reply(Msg::CalChanged(r.err())),
        ),
        Action::CalAccountRemove(name) => T::perform(async move { caldav::remove(name).await }, |r| reply(Msg::CalChanged(r.err()))),
        Action::CalAccountFind(name) => {
            let asked = name.clone();
            T::perform(async move { caldav::find(asked.clone()).await.ok_or_else(|| format!("{asked} is no longer there")) }, move |r| reply(Msg::CalAccountFound(name.clone(), r)))
        }
        Action::CalProbe(editing, provider, entry, gen) => T::perform(
            async move {
                let secret = resolved_secret(editing, entry.secret).await;
                caldav::probe(provider, &entry.url, &entry.user, &secret, &entry.file).await.map(|f| caldav::said(&f, provider))
            },
            move |r| reply(Msg::CalProbed(gen, r)),
        ),
        Action::LoadDefaults => T::perform(async { tokio::task::spawn_blocking(uxivil_core::mimeapps::defaults).await.unwrap_or_default() }, |set| reply(Msg::DefaultsLoaded(set))),
        Action::SaveDefault(role, id) => {
            uxivil_core::mimeapps::save(role, id);
            T::none()
        }
        Action::LoadCalSources => T::perform(async { tokio::task::spawn_blocking(calendars::detect).await.unwrap_or_default() }, |list| reply(Msg::CalSourcesLoaded(list))),
        Action::WantMonth(y, mo) => {
            uxivil_core::poll::publish(month_channel(), (y, mo));
            T::none()
        }
        Action::CaldavRefresh(y, mo) => T::perform(caldav::refresh(y, mo), |remote| reply(Msg::Caldav(remote))),
        Action::LoadEvents(y, mo) => T::perform(async move { tokio::task::spawn_blocking(move || events::month(y, mo)).await.unwrap_or_default() }, move |list| reply(Msg::EventsLoaded(y, mo, list))),
        Action::LoadWalls => {
            let dir = wallpaper::dir(&config::load().wallpaper_dir);
            T::perform(async move { tokio::task::spawn_blocking(move || (wallpaper::black(), wallpaper::scan(&dir), wallpaper::current())).await.unwrap_or_default() }, |(black, list, cur)| reply(Msg::WallsLoaded(black, list, cur)))
        }
        Action::SetWall(path) => T::perform(wallpaper::apply(path), |r| match r {
            Ok(()) => Message::Noop,
            Err(e) => reply(Msg::Toast(e)),
        }),
        Action::SampleWallpaperAccent(path) => {
            T::perform(async move { tokio::task::spawn_blocking(move || wallpaper::accent_for(&path)).await.ok().flatten() }, |accent| accent.map_or(Message::Noop, |a| reply(Msg::WallpaperAccent(a))))
        }
        Action::PickWallDir => T::perform(wallpaper::pick_dir(wallpaper::dir(&config::load().wallpaper_dir)), |d| reply(Msg::WallDirPicked(d))),
        Action::SaveConfig(cfg) => T::perform(config::save(cfg), done),
        Action::SetWallDir(dir) => T::perform(async move { config::set("wallpaper_dir", &dir.to_string_lossy()).await }, done),
        Action::Reboot => T::perform(session::reboot(), done),
        Action::PowerOff => T::perform(session::poweroff(), done),
        Action::Screenshot => T::perform(session::screenshot_region(), done),
        Action::Pick => T::perform(color::pick(), |hex| reply(Msg::Picked(hex))),
        Action::SwitchWorkspace(id) => T::perform(hyprland::switch_workspace(id), done),
        Action::ScanWindows => T::perform(hyprland::refresh(), done),
        Action::FocusWindow(address) => T::perform(hyprland::focus_window(address), done),
        Action::LoadApps => T::perform(async { tokio::task::spawn_blocking(apps::scan).await.unwrap_or_default() }, |list| reply(Msg::AppsLoaded(list))),
        Action::Launch(app) => T::perform(async move { tokio::task::spawn_blocking(move || apps::launch(&app)).await.ok() }, done),
        Action::RunTerminal(line) => T::perform(async move { tokio::task::spawn_blocking(move || apps::run_terminal(&line)).await.ok() }, done),
        Action::Copy(s) => T::perform(async move { tokio::task::spawn_blocking(move || color::copy(&s)).await.ok() }, done),
        Action::EmojiPick(g) => T::perform(async move { tokio::task::spawn_blocking(move || emoji::remember(&g)).await.ok() }, done),
        Action::EmojiType(g) => T::perform(
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(FOCUS_HANDOFF_MS)).await;
                tokio::task::spawn_blocking(move || typing::type_text(&g)).await.ok()
            },
            |_| reply(Msg::EmojiTyped),
        ),
        Action::FilesCd(gen, dir) => {
            uxivil_core::poll::publish(files_channel(), (gen, dir));
            T::none()
        }
        Action::Open(path) => T::perform(uxivil_core::files::open(path), done),
        Action::SetCaffeine(on) => T::perform(async move { tokio::task::spawn_blocking(move || caffeine::set(on)).await.ok() }, done),
        Action::ClipWatch(on) => {
            uxivil_core::poll::publish(clip_channel(), on);
            T::none()
        }
        Action::ClipCopy(text) => T::perform(clipboard::copy(text), done),
        Action::ClipSave(entries) => T::perform(async move {
            clipboard::save(entries).await;
            clip_kick().notify_one();
        }, done),
        Action::ProfileWatch(on) => {
            uxivil_core::poll::publish(profile_channel(), on);
            T::none()
        }
        Action::LoadWatch(on) => {
            uxivil_core::poll::publish(load_channel(), on);
            T::none()
        }
        Action::SetProfile(name) => {
            let kick = profile_kick();
            T::perform(
                async move {
                    profiles::set(name).await;
                    kick.notify_one();
                },
                done,
            )
        }
        Action::RunScript(path) => T::perform(async move { script_feed().run(path).await }, done),
        Action::Notify(summary, body) => T::perform(async move { tokio::task::spawn_blocking(move || notify::post(&summary, &body)).await.ok() }, done),
        Action::LoadEmojiRecents => T::perform(async { tokio::task::spawn_blocking(emoji::recent).await.unwrap_or_default() }, |list| reply(Msg::EmojiRecents(list))),
        Action::AuthAnswer(id, text) => {
            polkit::answer(id, text);
            T::none()
        }
        Action::AuthCancel(id) => {
            polkit::cancel(id);
            T::none()
        }
        Action::RecordStart => T::perform(uxivil_core::record::start(), |r| reply(Msg::RecordStarted(r))),
        Action::RecordStop => T::perform(uxivil_core::record::stop(), |saved| reply(Msg::RecordStopped(saved))),
        Action::LoadScreens => T::perform(hyprland::screens(), |list| reply(Msg::Screens(list))),
        Action::Restart => iced::exit(),
    }
}

async fn resolved_secret(editing: Option<String>, secret: String) -> String {
    let Some(name) = editing else { return secret };
    if !secret.trim().is_empty() {
        return secret;
    }
    let stored = tokio::task::spawn_blocking(move || caldav::load().into_iter().find(|a| a.name.eq_ignore_ascii_case(&name)).and_then(|a| a.secret()).unwrap_or_default())
        .await
        .unwrap_or_default();
    caldav::probe_secret(&secret, &stored)
}

async fn cal_add(draft: uxivil_core::quickadd::Draft) -> Result<Option<String>, String> {
    let uid = uxivil_core::local::add(&draft).await?;
    if draft.calendar.is_empty() || draft.calendar == uxivil_core::local::NAME {
        return Ok(None);
    }
    let Some((account, url)) = caldav::target_of(&draft.calendar).await else {
        return Ok(Some(format!("{} is out of reach; kept on this machine", draft.calendar)));
    };
    let body = uxivil_core::local::vevent(&draft, &uid, uxivil_core::clock::now_unix(), uxivil_core::local::zone().as_deref());
    match caldav::put_event(&account, &url, &uid, &body).await {
        Ok(_) => uxivil_core::local::delete(&uid).await.map(|()| None),
        Err(e) => Ok(Some(format!("{e}; kept on this machine"))),
    }
}

async fn cal_delete(event: uxivil_core::events::Event, whole: bool) -> Result<Option<String>, String> {
    let Some(href) = event.href.clone() else {
        return match whole {
            true => uxivil_core::local::delete(&event.uid).await.map(|()| None),
            false => uxivil_core::local::delete_on(&event.uid, event.day).await.map(|()| None),
        };
    };
    let Some((account, url)) = caldav::target_of(&event.calendar).await else {
        return Ok(Some(format!("{} is out of reach; the event is still there", event.calendar)));
    };
    let struck = match whole {
        true => Ok(None),
        false => caldav::rewrite(&account, &url, &href, |ics| uxivil_core::events::without_day(ics, &event.uid, event.day)).await,
    };
    match struck {
        Ok(None) if !whole && event.repeats() => Ok(Some(format!("{} could not be read just now; the event is still there", event.calendar))),
        Ok(None) => match caldav::delete_event(&account, &url, &href).await {
            Ok(()) => Ok(None),
            Err(e) => Ok(Some(format!("{e}; the event is still there"))),
        },
        Ok(Some(w)) => {
            caldav::put_cached(&url, &event.calendar, &href, &w.body, event.day, w.tag.as_deref()).await;
            Ok(None)
        }
        Err(e) => Ok(Some(format!("{e}; the event is still there"))),
    }
}

async fn cal_edit(event: uxivil_core::events::Event, draft: uxivil_core::quickadd::Draft) -> Result<Option<String>, String> {
    let body = uxivil_core::local::vevent(&draft, &event.uid, uxivil_core::clock::now_unix(), uxivil_core::local::zone().as_deref());
    let stays = draft.calendar.eq_ignore_ascii_case(&event.calendar);
    if stays {
        let Some(href) = event.href.clone() else { return uxivil_core::local::put(&draft, &event.uid).await.map(|()| None) };
        let Some((account, url)) = caldav::target_of(&draft.calendar).await else {
            return Ok(Some(format!("{} is out of reach; nothing was changed", draft.calendar)));
        };
        let keeps = draft.repeat != uxivil_core::events::Repeat::Never;
        let written = caldav::rewrite(&account, &url, &href, |old| {
            Some(match keeps {
                true => uxivil_core::events::carrying(old, &event.uid, &body),
                false => body.clone(),
            })
        })
        .await;
        return match written {
            Ok(Some(w)) => {
                caldav::put_cached(&url, &draft.calendar, &href, &w.body, draft.day, w.tag.as_deref()).await;
                Ok(None)
            }
            Ok(None) => Ok(None),
            Err(e) => Ok(Some(format!("{e}; nothing was changed"))),
        };
    }
    let landed = cal_put(&draft, &event.uid, &body).await?;
    let left = cal_delete(event, true).await?;
    Ok(left.or(landed))
}

async fn cal_put(draft: &uxivil_core::quickadd::Draft, uid: &str, body: &str) -> Result<Option<String>, String> {
    if draft.calendar.is_empty() || draft.calendar == uxivil_core::local::NAME {
        return uxivil_core::local::put(draft, uid).await.map(|()| None);
    }
    let Some((account, url)) = caldav::target_of(&draft.calendar).await else {
        uxivil_core::local::put(draft, uid).await?;
        return Ok(Some(format!("{} is out of reach; kept on this machine", draft.calendar)));
    };
    match caldav::put_event(&account, &url, uid, body).await {
        Ok(tag) => {
            caldav::put_cached(&url, &draft.calendar, &caldav::event_url(&url, uid), body, draft.day, tag.as_deref()).await;
            Ok(None)
        }
        Err(e) => {
            uxivil_core::local::put(draft, uid).await?;
            Ok(Some(format!("{e}; kept on this machine")))
        }
    }
}

fn saved(r: Result<Option<String>, String>) -> Message {
    match r {
        Ok(None) => reply(Msg::CalChanged(None)),
        Ok(Some(why)) => reply(Msg::CalKept(why)),
        Err(e) => reply(Msg::CalChanged(Some(e))),
    }
}

pub fn month_channel() -> &'static tokio::sync::watch::Sender<(i32, u32)> {
    static MONTH: std::sync::OnceLock<tokio::sync::watch::Sender<(i32, u32)>> = std::sync::OnceLock::new();
    MONTH.get_or_init(|| tokio::sync::watch::channel((0, 0)).0)
}

pub fn caldav_feed() -> tokio::sync::watch::Receiver<caldav::Remote> {
    caldav::spawn(month_channel().subscribe())
}

pub fn files_channel() -> &'static tokio::sync::watch::Sender<(u64, Option<std::path::PathBuf>)> {
    static WANT: std::sync::OnceLock<tokio::sync::watch::Sender<(u64, Option<std::path::PathBuf>)>> = std::sync::OnceLock::new();
    WANT.get_or_init(|| tokio::sync::watch::channel((0, None)).0)
}

pub fn files_feed() -> tokio::sync::watch::Receiver<uxivil_core::files::Files> {
    uxivil_core::files::spawn(files_channel().subscribe())
}

pub fn clip_channel() -> &'static tokio::sync::watch::Sender<bool> {
    static WANT: std::sync::OnceLock<tokio::sync::watch::Sender<bool>> = std::sync::OnceLock::new();
    WANT.get_or_init(|| tokio::sync::watch::channel(false).0)
}

fn clip_feed() -> &'static (tokio::sync::watch::Receiver<clipboard::Clipboard>, std::sync::Arc<tokio::sync::Notify>) {
    static FEED: std::sync::OnceLock<(tokio::sync::watch::Receiver<clipboard::Clipboard>, std::sync::Arc<tokio::sync::Notify>)> = std::sync::OnceLock::new();
    FEED.get_or_init(|| clipboard::spawn(clip_channel().subscribe()))
}

pub fn clip_kick() -> std::sync::Arc<tokio::sync::Notify> {
    clip_feed().1.clone()
}

pub fn clipboard_feed() -> tokio::sync::watch::Receiver<clipboard::Clipboard> {
    clip_feed().0.clone()
}

pub fn load_channel() -> &'static tokio::sync::watch::Sender<bool> {
    static WANT: std::sync::OnceLock<tokio::sync::watch::Sender<bool>> = std::sync::OnceLock::new();
    WANT.get_or_init(|| tokio::sync::watch::channel(false).0)
}

pub fn load_feed() -> tokio::sync::watch::Receiver<uxivil_core::sysmon::Load> {
    static FEED: std::sync::OnceLock<tokio::sync::watch::Receiver<uxivil_core::sysmon::Load>> = std::sync::OnceLock::new();
    FEED.get_or_init(|| uxivil_core::sysmon::spawn(load_channel().subscribe()).0).clone()
}

pub fn profile_channel() -> &'static tokio::sync::watch::Sender<bool> {
    static WANT: std::sync::OnceLock<tokio::sync::watch::Sender<bool>> = std::sync::OnceLock::new();
    WANT.get_or_init(|| tokio::sync::watch::channel(false).0)
}

fn profile_feed() -> &'static (tokio::sync::watch::Receiver<profiles::Profiles>, std::sync::Arc<tokio::sync::Notify>) {
    static FEED: std::sync::OnceLock<(tokio::sync::watch::Receiver<profiles::Profiles>, std::sync::Arc<tokio::sync::Notify>)> = std::sync::OnceLock::new();
    FEED.get_or_init(|| profiles::spawn(profile_channel().subscribe()))
}

pub fn profile_kick() -> std::sync::Arc<tokio::sync::Notify> {
    profile_feed().1.clone()
}

pub fn profiles_feed() -> tokio::sync::watch::Receiver<profiles::Profiles> {
    profile_feed().0.clone()
}

fn script_feed() -> &'static uxivil_core::scripts::Feed {
    static FEED: std::sync::OnceLock<uxivil_core::scripts::Feed> = std::sync::OnceLock::new();
    FEED.get_or_init(uxivil_core::scripts::spawn)
}

pub fn scripts_feed() -> tokio::sync::watch::Receiver<uxivil_core::scripts::Scripts> {
    script_feed().scripts.clone()
}
