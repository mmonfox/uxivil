mod auth;
mod calendar;
mod calendars;
mod commands;
mod defaults;
mod dash_keys;
mod drag;
mod files;
mod focus;
mod picker;
mod popups;
mod quick;
mod radios;
mod island;
mod launcher;
mod listing;
mod media;
mod navigation;
mod night;
mod notifications;
mod paging;
mod power;
mod settings;
mod shell;
mod support;
mod tiles_page;
mod scripts;
mod timer;
mod tray;
mod workspaces;

#[cfg(test)]
mod continuity {
    use super::super::*;
    use std::time::{Duration, Instant};
    use std::collections::HashMap;

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    const FRAME: u64 = 16;
    const SLOPE: f32 = 4.5;

    struct Run {
        m: Model,
        t: u64,
        last: HashMap<String, f32>,
    }

    impl Run {
        fn new() -> Self {
            let m = Model::new(
            Features {
                night: true,
                screenshot: true,
                pick: true,
                copy: true,
                type_text: true,
                emoji: true,
                colors: vec!["#123456".into()],
                ..Features::default()
            },
            at(0),
        );
            let mut r = Run { m, t: 0, last: HashMap::new() };
            r.event(Msg::Start);
            r.event(Msg::Audio(audio::Audio { volume: 40, ..Default::default() }));
            r.event(Msg::Net(network::Network { wifi_enabled: true, aps: vec![network::Ap { ssid: "a".into(), ..Default::default() }, network::Ap { ssid: "b".into(), secured: true, ..Default::default() }], ..Default::default() }));
            r.event(Msg::Notif(notify::Notifications { available: true, items: vec![notify::Notif { id: 1, ..Default::default() }, notify::Notif { id: 2, ..Default::default() }], ..Default::default() }));
            r.event(Msg::AppsLoaded((0..25).map(|i| apps::App { id: format!("a{i}"), name: format!("a{i}"), ..Default::default() }).collect()));
            r.settle();
            r
        }

        fn event(&mut self, msg: Msg) {
            let before: HashMap<String, f32> = self.m.probe().into_iter().collect();
            self.m.update(msg.clone(), at(self.t));
            let after: HashMap<String, f32> = self.m.probe().into_iter().collect();
            for (name, x) in &after {
                if let Some(y) = before.get(name) {
                    assert!((x - y).abs() < 1e-4, "{msg:?} moved {name} from {y} to {x} without a tick");
                }
            }
            self.last = after;
        }

        fn tick(&mut self) {
            self.t += FRAME;
            let before = self.last.clone();
            self.m.update(Msg::Tick, at(self.t));
            let after: HashMap<String, f32> = self.m.probe().into_iter().collect();
            for (name, x) in &after {
                if let Some(y) = before.get(name) {
                    let limit = if name == "margin" { 14.0 } else if name == "list" { 40.0 } else { SLOPE * FRAME as f32 / 170.0 };
                    assert!((x - y).abs() <= limit, "tick moved {name} from {y} to {x} at {}ms", self.t);
                }
            }
            self.last = after;
        }

        fn frames(&mut self, n: usize) {
            for _ in 0..n {
                self.tick();
            }
        }

        fn settle(&mut self) {
            for _ in 0..200 {
                self.tick();
                if !self.m.animating() {
                    break;
                }
            }
            assert!(!self.m.animating(), "still animating after 200 frames");
        }
    }

    #[test]
    fn opening_and_switching_pages_never_jumps() {
        let mut r = Run::new();
        r.event(Msg::Enter);
        r.event(Msg::DwellDone(at(r.t)));
        r.frames(4);
        r.event(Msg::TogglePanel);
        r.frames(6);
        r.event(Msg::Go(Page::Wifi));
        r.frames(5);
        r.event(Msg::Back);
        r.frames(3);
        r.event(Msg::Go(Page::Wifi));
        r.settle();
        r.event(Msg::ToggleCal);
        r.frames(4);
        r.event(Msg::CalNext);
        r.frames(5);
        r.event(Msg::OpenNotif);
        r.frames(2);
        r.event(Msg::OpenApps);
        r.settle();
        r.event(Msg::TogglePanel);
        r.settle();
    }

    #[test]
    fn peeks_and_hiding_never_jump() {
        let mut r = Run::new();
        r.event(Msg::Ipc(Command::VolumeUp));
        r.frames(5);
        r.event(Msg::Ipc(Command::VolumeUp));
        r.frames(3);
        r.event(Msg::PeekEnd(1));
        r.event(Msg::PeekEnd(2));
        r.frames(4);
        r.event(Msg::Enter);
        r.frames(3);
        r.event(Msg::Leave);
        r.event(Msg::HideNow(1));
        r.settle();
    }

    #[test]
    fn notifications_leave_and_switches_flip_without_jumps() {
        let mut r = Run::new();
        r.event(Msg::Enter);
        r.event(Msg::DwellDone(at(r.t)));
        r.settle();
        r.event(Msg::OpenNotif);
        r.settle();
        r.event(Msg::HoverNotif(1, true));
        r.frames(3);
        r.event(Msg::NotifRemove(1));
        r.frames(1);
        r.event(Msg::HoverNotif(1, false));
        r.frames(1);
        r.event(Msg::Notif(notify::Notifications { available: true, items: vec![notify::Notif { id: 2, ..Default::default() }], ..Default::default() }));
        r.frames(4);
        r.event(Msg::Notif(notify::Notifications { available: true, items: vec![notify::Notif { id: 2, ..Default::default() }, notify::Notif { id: 3, ..Default::default() }], ..Default::default() }));
        r.frames(2);
        r.event(Msg::HoverNotif(2, true));
        r.frames(3);
        r.event(Msg::HoverNotif(2, false));
        r.frames(2);
        r.event(Msg::SetDnd(true));
        r.frames(3);
        r.event(Msg::NotifRemove(2));
        r.settle();
    }

    #[test]
    fn a_popup_arriving_with_the_island_closed_reveals_it_and_retracts_when_it_clears() {
        let mut r = Run::new();
        assert!(!r.m.island.visible(), "the island starts closed");
        r.event(Msg::Notif(notify::Notifications { available: true, items: vec![notify::Notif { id: 9, fresh: true, ..Default::default() }], ..Default::default() }));
        assert!(r.m.island.reveal.target(), "a fresh popup must reveal the island, not just float on its own");
        assert!(r.m.popups().iter().any(|(n, _, _)| n.id == 9), "the popup itself is admitted");
        r.frames(40);
        assert!(!r.m.animating(), "settled well within the scaled reveal and popup durations");
        assert_eq!(r.m.island.reveal.k(), 1.0, "rest is exact: a settled reveal reports full k, not epsilon short");
        assert_eq!(r.m.popups().iter().find(|(n, _, _)| n.id == 9).map(|(_, k, _)| *k), Some(1.0));
        r.event(Msg::PopupDismiss(9));
        assert!(r.m.island.visible(), "the island stays up while the popup is still fading out");
        r.frames(40);
        assert!(!r.m.animating());
        assert!(r.m.island.visible(), "still up: dismissing the last popup only arms HideNow, it does not hide on the next tick");
        r.event(Msg::HideNow(1));
        assert!(!r.m.island.reveal.target(), "HideNow arms the island's own retreat");
        r.settle();
        assert!(!r.m.island.visible(), "nothing else needs the island once the retreat settles");
        assert!(r.m.popups().is_empty());
    }

    #[test]
    fn a_popup_never_hides_the_island_out_from_under_a_hovering_pointer() {
        let mut r = Run::new();
        r.event(Msg::Enter);
        r.event(Msg::DwellDone(at(r.t)));
        r.settle();
        assert!(r.m.island.shown());
        r.event(Msg::Notif(notify::Notifications { available: true, items: vec![notify::Notif { id: 11, fresh: true, ..Default::default() }], ..Default::default() }));
        r.frames(40);
        r.event(Msg::PopupDismiss(11));
        r.frames(40);
        assert!(!r.m.animating());
        r.event(Msg::HideNow(1));
        assert!(r.m.island.shown(), "the pointer is still on the bar, so a cleared popup queue must not pull it away");
    }

    #[test]
    fn launcher_search_and_paging_never_jump() {
        let mut r = Run::new();
        r.event(Msg::Enter);
        r.event(Msg::DwellDone(at(r.t)));
        r.settle();
        r.event(Msg::OpenApps);
        r.settle();
        r.event(Msg::Wheel(-WHEEL_PX, 0.0));
        r.frames(6);
        r.event(Msg::Wheel(-WHEEL_PX, 0.0));
        r.frames(3);
        r.event(Msg::Wheel(WHEEL_PX, 0.0));
        r.settle();
        r.event(Msg::AppsQuery("a1".into()));
        r.frames(5);
        r.event(Msg::AppsQuery(String::new()));
        r.settle();
    }
}
