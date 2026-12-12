use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::watch;

use crate::poll::has_bin;

pub const BIN: &str = "systemd-inhibit";
pub const WHO: &str = "uxivil";
pub const WHAT: &str = "idle:sleep";
pub const WHY: &str = "Caffeine";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Caffeine {
    pub available: bool,
    pub on: bool,
}

pub fn available() -> bool {
    has_bin(BIN)
}

struct Guard {
    child: Child,
    pipe: Option<ChildStdin>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.pipe.take();
        let _ = self.child.start_kill();
    }
}

fn held() -> &'static Mutex<Option<Guard>> {
    static HELD: OnceLock<Mutex<Option<Guard>>> = OnceLock::new();
    HELD.get_or_init(|| Mutex::new(None))
}

fn channel() -> &'static watch::Sender<Caffeine> {
    static TX: OnceLock<watch::Sender<Caffeine>> = OnceLock::new();
    TX.get_or_init(|| watch::channel(Caffeine { available: available(), on: false }).0)
}

pub fn spawn() -> watch::Receiver<Caffeine> {
    let tx = channel();
    let on = tx.borrow().on;
    crate::poll::publish(tx, Caffeine { available: available(), on });
    tx.subscribe()
}

fn start() -> Option<Guard> {
    start_at(BIN)
}

fn start_at(bin: &str) -> Option<Guard> {
    let mut child = Command::new(bin)
        .arg(format!("--what={WHAT}"))
        .arg(format!("--who={WHO}"))
        .arg(format!("--why={WHY}"))
        .arg("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| tracing::warn!(%e, "caffeine could not start"))
        .ok()?;
    let pipe = child.stdin.take();
    Some(Guard { child, pipe })
}

fn alive(slot: &mut Option<Guard>) -> bool {
    let Some(g) = slot.as_mut() else { return false };
    match g.child.try_wait() {
        Ok(None) => true,
        _ => {
            slot.take();
            false
        }
    }
}

pub fn on() -> bool {
    alive(&mut crate::lock::held(held()))
}

pub fn set(want: bool) {
    {
        let mut slot = crate::lock::held(held());
        let running = alive(&mut slot);
        if want && !running {
            *slot = start();
        } else if !want && running {
            slot.take();
        }
    }
    crate::poll::publish(channel(), Caffeine { available: available(), on: on() });
}

pub fn release() {
    set(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_tool_that_is_not_installed_never_leaves_us_claiming_to_hold_anything() {
        let mut slot = start_at("uxivil-no-such-inhibitor-here");
        assert!(slot.is_none(), "a tool that will not start is no hold at all");
        assert!(!alive(&mut slot));
    }

    #[tokio::test]
    async fn a_hold_whose_tool_has_died_is_let_go_of_rather_than_reported_as_still_held() {
        let mut slot = Some(start_at("false").expect("a tool that exits at once still starts"));
        for _ in 0..100 {
            if !alive(&mut slot) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(!alive(&mut slot), "the tool exited, so nothing is holding the screen awake");
        assert!(slot.is_none(), "and the dead hold is dropped, not kept about");
    }

    #[tokio::test]
    async fn what_it_can_do_is_published_without_disturbing_what_it_is_doing() {
        let rx = spawn();
        assert_eq!(rx.borrow().available, available(), "the channel says what the machine can do");
        assert_eq!(rx.borrow().on, on(), "and asking again never changes whether a hold is taken");
    }
}
