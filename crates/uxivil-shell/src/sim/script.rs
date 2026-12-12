use std::path::Path;

use uxivil_model::ipc;
use uxivil_model::model::Msg;
use uxivil_model::nav::Page;

use super::Sim;

#[derive(Debug)]
pub struct Run {
    pub shots: Vec<std::path::PathBuf>,
}

pub fn run(sim: &mut Sim, source: &str, out: &Path) -> Result<Run, String> {
    let mut shots = Vec::new();
    for (n, raw) in source.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        step(sim, line, out, &mut shots).map_err(|e| format!("line {}: {line}: {e}", n + 1))?;
    }
    Ok(Run { shots })
}

fn step(sim: &mut Sim, line: &str, out: &Path, shots: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.as_slice() {
        ["move", x, y] => sim.move_to(num(x)?, num(y)?),
        ["press"] => sim.press(),
        ["release"] => sim.release(),
        ["click", x, y] => sim.click(num(x)?, num(y)?),
        ["hold", x, y, ms] => sim.hold(num(x)?, num(y)?, millis(ms)?),
        ["drag", x1, y1, x2, y2, steps, ms] => sim.drag((num(x1)?, num(y1)?), (num(x2)?, num(y2)?), millis(steps)? as u32, millis(ms)?),
        ["wheel", x, y, dy] => sim.wheel(num(x)?, num(y)?, num(dy)?),
        ["key", name] => sim.key(named(name)?),
        ["type", rest @ ..] => sim.type_text(&rest.join(" ")),
        ["tick", ms] => sim.tick(millis(ms)?),
        ["rclick", x, y] => sim.right_click(num(x)?, num(y)?),
        ["scripts"] => sim.dispatch(uxivil_model::model::Msg::Scripts(super::stubs::scripts())),
        ["scripts", n] => {
            let mut feed = super::stubs::scripts();
            feed.items.truncate(millis(n)? as usize);
            sim.dispatch(uxivil_model::model::Msg::Scripts(feed));
        }
        ["notif", n] => sim.dispatch(uxivil_model::model::Msg::Notif(super::stubs::many_notifications(millis(n)? as u32))),
        ["notify-apps"] => sim.dispatch(uxivil_model::model::Msg::Notif(super::stubs::notified_apps_sample())),
        ["mute", app] => sim.dispatch(uxivil_model::model::Msg::ToggleMuted(app.to_string())),
        ["wallpaper", path] => sim.dispatch(Msg::WallPick(std::path::PathBuf::from(*path))),
        ["screens", rest @ ..] => sim.dispatch(uxivil_model::model::Msg::Screens(rest.iter().map(|s| s.to_string()).collect())),
        ["load", cpu, mem, temp, disk @ ..] if disk.len() <= 1 => sim.dispatch(Msg::Load(uxivil_core::sysmon::Load {
            available: true,
            cpu: millis(cpu)?.min(100) as u8,
            mem: millis(mem)?.min(100) as u8,
            temp: Some(millis(temp)?.min(150) as u8),
            disk: disk.first().map(|d| millis(d).map(|d| d.min(100) as u8)).transpose()?,
        })),
        ["idle"] => sim.dispatch(uxivil_model::model::Msg::Idle(uxivil_core::idle::Idle { available: true, idle: Vec::new() })),
        ["backlight", n] => sim.dispatch(uxivil_model::model::Msg::Backlight(uxivil_core::session::Backlight { available: true, percent: millis(n)?.min(100) as u8 })),
        ["net", "down"] => sim.dispatch(uxivil_model::model::Msg::Net(uxivil_core::network::Network { available: false, ..Default::default() })),
        ["net", "up"] => sim.dispatch(uxivil_model::model::Msg::Net(super::stubs::network())),
        ["audio", "down"] => sim.dispatch(uxivil_model::model::Msg::Audio(uxivil_core::audio::Audio { available: false, ..Default::default() })),
        ["audio", "up"] => sim.dispatch(uxivil_model::model::Msg::Audio(super::stubs::audio())),
        ["media", "paused"] => {
            let mut feed = super::stubs::media();
            feed.players[0].playing = false;
            sim.dispatch(uxivil_model::model::Msg::Media(feed));
        }
        ["media", "none"] => sim.dispatch(uxivil_model::model::Msg::Media(uxivil_core::media::Media::default())),
        ["kb", "down"] => sim.dispatch(uxivil_model::model::Msg::Kb(uxivil_core::keyboard::Keyboard::default())),
        ["kb", "up"] => sim.dispatch(uxivil_model::model::Msg::Kb(super::stubs::keyboard())),
        ["clip", "picture"] => sim.dispatch(uxivil_model::model::Msg::Clip(super::stubs::clipboard_with_picture())),
        ["clip", "remove", row] => {
            let i = millis(row)? as usize;
            let entry = sim.model.board.entries.get(i).ok_or("clip remove: row out of range")?;
            sim.dispatch(Msg::ClipRemove(uxivil_model::presence::id_of(entry)));
        }
        ["auth", stage] => sim.dispatch(uxivil_model::model::Msg::Auth(super::stubs::auth(stage).ok_or("auth takes none, finger, password, checking, wrong or all")?)),
        ["tray", n] => {
            let mut feed = super::stubs::tray();
            feed.items.truncate(millis(n)? as usize);
            sim.dispatch(uxivil_model::model::Msg::Tray(feed));
        }
        ["shot", name] => {
            let path = out.join(format!("{name}.png"));
            sim.write_shot(&path).map_err(|e| e.to_string())?;
            shots.push(path);
        }
        ["assert", rest @ ..] => assert(sim, &rest.join(" "))?,
        _ => {
            let command = ipc::parse(line).ok_or("unknown command")?;
            sim.dispatch(Msg::Ipc(command));
        }
    }
    Ok(())
}

fn assert(sim: &Sim, check: &str) -> Result<(), String> {
    let ok = match check {
        "open" => sim.model.nav.is_open(),
        "closed" => !sim.model.nav.is_open(),
        "animating" => sim.model.animating(),
        "still" => !sim.model.animating(),
        "edit=on" => sim.model.drag.live,
        "edit=off" => !sim.model.drag.live,
        other => match other.strip_prefix("page=") {
            Some("root") => sim.model.nav.is_open() && sim.model.nav.page().is_none(),
            Some(name) => sim.model.nav.page() == Some(Page::parse(name).ok_or_else(|| format!("unknown page {name}"))?),
            None => return Err(format!("unknown check {other}")),
        },
    };
    if ok {
        Ok(())
    } else {
        Err(format!("assert {check} failed (open={} page={:?} edit={} animating={})", sim.model.nav.is_open(), sim.model.nav.page(), sim.model.drag.live, sim.model.animating()))
    }
}

fn num(s: &str) -> Result<f32, String> {
    s.parse().map_err(|_| format!("{s} is not a number"))
}

fn millis(s: &str) -> Result<u64, String> {
    s.trim_end_matches("ms").parse().map_err(|_| format!("{s} is not a whole number"))
}

fn named(name: &str) -> Result<iced::keyboard::key::Named, String> {
    use iced::keyboard::key::Named;
    Ok(match name.to_ascii_lowercase().as_str() {
        "escape" | "esc" => Named::Escape,
        "enter" | "return" => Named::Enter,
        "down" => Named::ArrowDown,
        "up" => Named::ArrowUp,
        "left" => Named::ArrowLeft,
        "right" => Named::ArrowRight,
        "tab" => Named::Tab,
        "backspace" => Named::Backspace,
        "space" => Named::Space,
        _ => return Err(format!("unknown key {name}")),
    })
}
