use std::time::Duration;

use iced::{Event, Subscription};
use uxivil_core::{audio, battery, bluetooth, clock, hyprland, keyboard, media, network, notify, session};
use uxivil_model::model::{Model, Mods, Msg, Step};

use crate::Message;

pub fn event_msg(ev: &Event) -> Option<Msg> {
    Some(match ev {
        Event::Mouse(iced::mouse::Event::CursorEntered) => Msg::Enter,
        Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Msg::Pointer(position.y),
        Event::Mouse(iced::mouse::Event::CursorLeft) => Msg::Leave,
        Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => Msg::Press,
        Event::Window(iced::window::Event::Unfocused) => Msg::Unfocused,
        Event::Keyboard(iced::keyboard::Event::ModifiersChanged(m)) => Msg::Mods(Mods { shift: m.shift(), ctrl: m.control() }),
        Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Character(_), text: Some(t), modifiers, .. })
            if !modifiers.command() && !modifiers.control() && !modifiers.alt() =>
        {
            Msg::Typed(t.to_string())
        }
        Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(named), .. }) => {
            use iced::keyboard::key::Named;
            match named {
                Named::Escape => Msg::Escape,
                Named::Enter => Msg::Submit,
                Named::ArrowRight => Msg::Move(Step::Next),
                Named::Tab => Msg::Move(Step::Tab),
                Named::ArrowLeft => Msg::Move(Step::Prev),
                Named::ArrowDown => Msg::Move(Step::Down),
                Named::ArrowUp => Msg::Move(Step::Up),
                Named::PageDown => Msg::AppsPage(1),
                Named::PageUp => Msg::AppsPage(-1),
                _ => return None,
            }
        }
        _ => return None,
    })
}

pub fn subscription(model: &Model) -> Subscription<Message> {
    Subscription::batch([
        iced::event::listen_with(|ev, _, _| event_msg(&ev).map(Message::Model)),
        if model.animating() { iced::window::frames().map(|_| Message::Model(Msg::Tick)) } else { Subscription::none() },
        if model.nav.showing(uxivil_model::nav::Page::Wifi) && model.net.wifi_enabled {
            iced::time::every(Duration::from_secs(12)).map(|_| Message::Model(Msg::Rescan))
        } else {
            Subscription::none()
        },
        watch("clock", clock::spawn, Msg::Clock),
        watch("audio", audio::spawn, Msg::Audio),
        watch("net", network::spawn, Msg::Net),
        watch("bt", bluetooth::spawn, Msg::Bt),
        watch("bat", battery::spawn, Msg::Bat),
        watch("kb", keyboard::spawn, Msg::Kb),
        watch("notif", notify::spawn, Msg::Notif),
        watch("caldav", crate::actions::caldav_feed, Msg::Caldav),
        watch("reminders", uxivil_core::reminders::spawn, |_| Msg::Noop),
        watch("air", session::spawn_airplane, Msg::Air),
        watch("backlight", session::spawn_backlight, Msg::Backlight),
        watch("media", media::spawn, Msg::Media),
        watch("ws", hyprland::spawn, Msg::Ws),
        watch("files", crate::actions::files_feed, Msg::Files),
        watch("caffeine", uxivil_core::caffeine::spawn, Msg::Caffeine),
        watch("clipboard", crate::actions::clipboard_feed, Msg::Clip),
        watch("profiles", crate::actions::profiles_feed, Msg::Profiles),
        watch("tray", uxivil_core::tray::spawn, Msg::Tray),
        watch("scripts", crate::actions::scripts_feed, Msg::Scripts),
        watch("polkit", uxivil_core::polkit::spawn, Msg::Auth),
        watch("load", crate::actions::load_feed, Msg::Load),
        {
            let after = model.idle_timeouts();
            watch(("idle", after.clone()), move || uxivil_core::idle::spawn(after.clone()), Msg::Idle)
        },
        Subscription::run_with_id(
            "output",
            iced::stream::channel(1, |mut out| async move {
                use iced::futures::SinkExt;
                hyprland::output_recreated().await;
                let _ = out.send(Message::OutputRecreated).await;
            }),
        ),
        Subscription::run_with_id(
            "ipc",
            iced::stream::channel(8, |mut out| async move {
                use iced::futures::SinkExt;
                let mut rx = uxivil_core::ipc::listen();
                while let Some(line) = rx.recv().await {
                    match uxivil_model::ipc::parse(&line) {
                        Some(cmd) => {
                            let _ = out.send(Message::Model(Msg::Ipc(cmd))).await;
                        }
                        None => tracing::warn!(%line, "unknown ipc command"),
                    }
                }
            }),
        ),
    ])
}

fn watch<I, T, F>(id: I, spawn: F, map: fn(T) -> Msg) -> Subscription<Message>
where
    I: std::hash::Hash + 'static,
    T: Clone + Default + PartialEq + Send + Sync + 'static,
    F: Fn() -> tokio::sync::watch::Receiver<T> + Send + Sync + 'static,
{
    Subscription::run_with_id(
        id,
        iced::stream::channel(8, move |mut out| async move {
            use iced::futures::SinkExt;
            let mut rx = spawn();
            loop {
                let v = rx.borrow_and_update().clone();
                if v != T::default() {
                    let _ = out.send(Message::Model(map(v))).await;
                }
                if rx.changed().await.is_err() {
                    break;
                }
            }
        }),
    )
}
