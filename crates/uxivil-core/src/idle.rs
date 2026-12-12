use tokio::sync::watch;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{self, ExtIdleNotificationV1};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Idle {
    pub available: bool,
    pub idle: Vec<u32>,
}

impl Idle {
    fn heard(&mut self, secs: u32, idle: bool) {
        self.idle.retain(|s| *s != secs);
        if idle {
            self.idle.push(secs);
        }
    }
}

struct Watch {
    tx: watch::Sender<Idle>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Watch {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_seat::WlSeat, ()> for Watch {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtIdleNotifierV1, ()> for Watch {
    fn event(_: &mut Self, _: &ExtIdleNotifierV1, _: <ExtIdleNotifierV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtIdleNotificationV1, u32> for Watch {
    fn event(state: &mut Self, _: &ExtIdleNotificationV1, event: ext_idle_notification_v1::Event, secs: &u32, _: &Connection, _: &QueueHandle<Self>) {
        let idle = match event {
            ext_idle_notification_v1::Event::Idled => true,
            ext_idle_notification_v1::Event::Resumed => false,
            _ => return,
        };
        state.tx.send_modify(|i| i.heard(*secs, idle));
    }
}

fn run(tx: watch::Sender<Idle>, timeouts: &[u32]) -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Watch>(&conn)?;
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ())?;
    let notifier: ExtIdleNotifierV1 = globals.bind(&qh, 1..=1, ())?;
    let mut state = Watch { tx };
    state.tx.send_modify(|i| i.available = true);
    let held: Vec<ExtIdleNotificationV1> = timeouts.iter().filter(|t| **t > 0).map(|t| notifier.get_idle_notification(t.saturating_mul(1000), &seat, &qh, *t)).collect();
    if held.is_empty() {
        return Ok(());
    }
    while !state.tx.is_closed() {
        queue.blocking_dispatch(&mut state)?;
    }
    Ok(())
}

pub fn spawn(timeouts: Vec<u32>) -> watch::Receiver<Idle> {
    let (tx, rx) = watch::channel(Idle::default());
    std::thread::spawn(move || {
        if let Err(e) = run(tx, &timeouts) {
            tracing::info!(%e, "the compositor does not say when the seat is idle; lock and suspend after idle are off");
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_is_idle_from_its_idled_until_its_resumed_and_each_is_its_own() {
        let mut i = Idle::default();
        i.heard(300, true);
        i.heard(900, true);
        i.heard(300, true);
        assert_eq!(i.idle, [900, 300], "said twice is still once");
        i.heard(300, false);
        assert_eq!(i.idle, [900]);
        i.heard(900, false);
        assert!(i.idle.is_empty());
    }
}

#[cfg(test)]
mod live {
    use super::*;

    #[tokio::test]
    #[ignore = "talks to the running compositor; run by hand with --ignored"]
    async fn the_compositor_answers_for_the_seat() {
        let mut rx = spawn(vec![1]);
        let heard = tokio::time::timeout(std::time::Duration::from_secs(5), rx.wait_for(|i| i.available)).await.map(|r| r.is_ok()).unwrap_or(false);
        assert!(heard, "the compositor offers ext-idle-notify: {:?}", *rx.borrow());
    }
}
