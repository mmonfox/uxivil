pub mod actions;
pub mod icons;
pub mod layout;
pub mod sim;
pub mod subs;
pub mod theme;
pub mod views;
pub mod widgets;
#[cfg(test)]
mod docs;

use std::time::{Duration, Instant};

use iced::{Element, Subscription, Theme};
use iced_layershell::actions::ActionCallback;
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use iced_layershell::Application;
use uxivil_core::{apps, color, config, session, typing, wallpaper};
use uxivil_model::model::{Effect, Features, KeyMode, LayoutSection, Model, Msg, SURFACE_H, SURFACE_W};

fn present_without_waiting_on_the_compositor() {
    if std::env::var_os("ICED_PRESENT_MODE").is_none() {
        std::env::set_var("ICED_PRESENT_MODE", "mailbox");
    }
}

pub fn run() -> Result<(), iced_layershell::Error> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::from_default_env()).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        let rt = tokio::runtime::Runtime::new().expect("tokio");
        return match rt.block_on(uxivil_core::ipc::send(&args.join(" "))) {
            Ok(()) => Ok(()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
    }
    present_without_waiting_on_the_compositor();
    let cfg = config::load();
    Shell::run(Settings {
        layer_settings: LayerShellSettings {
            size: Some((SURFACE_W, SURFACE_H)),
            exclusive_zone: 0,
            anchor: anchor(cfg.at_bottom()),
            start_mode: screen(&cfg.output),
            layer: Layer::Overlay,
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        },
        default_font: iced::Font::with_name("Noto Sans"),
        fonts: color_emoji(),
        ..Default::default()
    })
}

pub fn color_emoji() -> Vec<std::borrow::Cow<'static, [u8]>> {
    let Ok(out) = std::process::Command::new("fc-match").args(["-f", "%{file}", "Noto Color Emoji"]).output() else {
        return Vec::new();
    };
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !path.contains("Emoji") {
        return Vec::new();
    }
    std::fs::read(path).map(|b| vec![std::borrow::Cow::Owned(b)]).unwrap_or_default()
}

#[to_layer_message]
#[derive(Debug, Clone)]
pub enum Message {
    Model(Msg),
    OutputRecreated,
    Noop,
}

type Task = iced::Task<Message>;

pub struct Shell {
    model: Model,
    margin: i32,
    bottom: bool,
    keeping: Option<&'static str>,
    frames: u32,
    said: Instant,
}

const STILL_DRAWING: Duration = Duration::from_secs(10);

fn screen(output: &str) -> iced_layershell::settings::StartMode {
    match output {
        "" => iced_layershell::settings::StartMode::Active,
        name => iced_layershell::settings::StartMode::TargetScreen(name.to_string()),
    }
}

fn anchor(bottom: bool) -> Anchor {
    if bottom {
        Anchor::Bottom
    } else {
        Anchor::Top
    }
}

fn boards(pill: &[String]) -> Vec<(u8, Vec<String>)> {
    let ids = pill.iter().filter_map(|l| uxivil_model::pill_items::PillItem::parse(l.trim_start_matches('-'))?.dash());
    ids.map(|n| (n, config::layout_state(LayoutSection::board_file(n)))).collect()
}

pub fn features() -> Features {
    let cfg = config::load();
    config::adopt_state(LayoutSection::Dashboard.state_name(), LayoutSection::board_file(0));
    let pill = config::layout_state(LayoutSection::Island.state_name());
    Features {
        pinned: std::env::var_os("UXIVIL_PINNED").is_some(),
        night: session::night_light().available,
        lock: session::lock_available(),
        screenshot: session::screenshot_available(),
        record: uxivil_core::record::available(),
        load: uxivil_core::sysmon::available(),
        pick: color::available(),
        copy: color::can_copy(),
        type_text: typing::can_type(),
        colors: color::history(),
        recent_apps: apps::recent(),
        tiles: config::layout_state(LayoutSection::Tiles.state_name()),
        boards: boards(&pill),
        pill,
        wallpapers: wallpaper::available(),
        emoji: uxivil_core::emoji::available(),
        emoji_recents: uxivil_core::emoji::recent(),
        muted: uxivil_core::notify::muted(),
        config: cfg,
    }
}

impl Application for Shell {
    type Message = Message;
    type Flags = ();
    type Theme = Theme;
    type Executor = iced::executor::Default;

    fn new(_: ()) -> (Self, Task) {
        let now = Instant::now();
        let features = features();
        let bottom = features.config.at_bottom();
        let mut shell = Shell { model: Model::new(features, now), margin: 0, bottom, keeping: None, frames: 0, said: now };
        let mut tasks = vec![shell.dispatch(Msg::Start, now)];
        if let Ok(v) = std::env::var("UXIVIL_OPEN") {
            tasks.push(shell.dispatch(Msg::DevOpen(v), now));
        }
        (shell, iced::Task::batch(tasks))
    }

    fn namespace(&self) -> String {
        "uxivil-bar".into()
    }

    fn update(&mut self, message: Message) -> Task {
        match message {
            Message::Model(msg) => self.dispatch(msg, Instant::now()),
            Message::OutputRecreated => iced::exit(),
            _ => iced::Task::none(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        subs::subscription(&self.model)
    }

    fn view(&self) -> Element<'_, Message> {
        views::shell(&self.model).map(Message::Model)
    }

    fn style(&self, theme: &Theme) -> iced_layershell::Appearance {
        iced_layershell::Appearance { background_color: iced::Color::TRANSPARENT, text_color: theme.palette().text }
    }
}

impl Shell {
    fn note_motion(&mut self, now: Instant) {
        let keeping = self.model.in_motion();
        let due = now.duration_since(self.said) >= STILL_DRAWING;
        if keeping == self.keeping && !(keeping.is_some() && due) {
            return;
        }
        if self.keeping.is_some() || keeping.is_some() {
            tracing::debug!(was = ?self.keeping, now = ?keeping, frames = self.frames, "still drawing");
        }
        self.keeping = keeping;
        self.frames = 0;
        self.said = now;
    }

    fn dispatch(&mut self, msg: Msg, now: Instant) -> Task {
        self.frames += u32::from(matches!(msg, Msg::Tick));
        let effects = self.model.update(msg, now);
        self.note_motion(now);
        let mut tasks: Vec<Task> = effects.into_iter().map(|e| self.effect(e)).collect();
        let bottom = self.model.settings.cfg.at_bottom();
        let docked = bottom != self.bottom;
        if docked {
            self.bottom = bottom;
            tasks.push(iced::Task::done(Message::AnchorChange(anchor(bottom))));
            tasks.push(self.effect(Effect::Region(self.model.region_h())));
        }
        let margin = self.model.edge_margin();
        if margin != self.margin || docked {
            self.margin = margin;
            let slots = if bottom { (0, 0, margin, 0) } else { (margin, 0, 0, 0) };
            tasks.push(iced::Task::done(Message::MarginChange(slots)));
        }
        self.model.set_list_view(views::list_view(&self.model));
        self.model.set_popup_band(views::popups::band_h(&self.model));
        self.model.pair_travels_to(views::root::pair_target(&self.model));
        self.model.set_geom(views::root::geometry(&self.model));
        views::forget(&self.model);
        iced::Task::batch(tasks)
    }

    fn effect(&self, effect: Effect) -> Task {
        match effect {
            Effect::Timer { after, msg } => iced::Task::perform(tokio::time::sleep(after), move |_| Message::Model(msg.clone())),
            Effect::Run(action) => actions::run(action),
            Effect::Focus(field) => iced::Task::batch([iced::widget::text_input::focus(views::field_id(field)), iced::widget::text_input::move_cursor_to_end(views::field_id(field))]),
            Effect::Keyboard(mode) => iced::Task::done(Message::KeyboardInteractivityChange(match mode {
                KeyMode::None => KeyboardInteractivity::None,
                KeyMode::Exclusive => KeyboardInteractivity::OnDemand,
            })),
            Effect::Region(h) => {
                tracing::debug!(h, "input region");
                let y = if self.model.settings.cfg.at_bottom() { SURFACE_H as i32 - h as i32 } else { 0 };
                iced::Task::done(Message::SetInputRegion(ActionCallback::new(move |region| {
                    region.add(0, y, SURFACE_W as i32, h as i32);
                })))
            }
        }
    }
}

