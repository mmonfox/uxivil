use super::support::*;
use super::super::*;

#[test]
fn a_departing_row_leaving_the_pointer_does_not_unhover_the_row_that_replaced_it() {
    assert_eq!(hover(None, 2, true), Some(2));
    assert_eq!(hover(Some(2), 1, false), Some(2));
    assert_eq!(hover(Some(2), 2, false), None);
    assert_eq!(hover(Some(1), 2, true), Some(2));
}

#[test]
fn held_volume_keys_are_monotonic_and_throttled() {
    let mut m = model();
    m.update(Msg::Audio(audio::Audio { volume: 40, ..Default::default() }), at(0));
    let mut last = 40;
    let mut sent = 0;
    for i in 0..10 {
        let fx = m.update(Msg::Ipc(Command::VolumeUp), at(i * 10));
        assert!(m.audio.volume >= last);
        last = m.audio.volume;
        sent += runs(&fx).iter().filter(|a| matches!(a, Action::SetVolume(_))).count();
    }
    assert_eq!(m.audio.volume, 90);
    assert!(sent < 10);
    let fx = m.update(Msg::Flush(Which::Vol, 0), at(200));
    assert_eq!(runs(&fx), vec![Action::SetVolume(90)]);
    m.update(Msg::Audio(audio::Audio { volume: 85, ..Default::default() }), at(300));
    assert_eq!(m.audio.volume, 85);
    assert_eq!(m.island.peek(), Some(Peek::Volume));
}

#[test]
fn keyboard_is_exclusive_while_anything_is_open() {
    let mut m = model();
    assert_eq!(m.keyboard(), KeyMode::None);
    let fx = m.update(Msg::OpenApps, at(0));
    assert!(fx.contains(&Effect::Keyboard(KeyMode::Exclusive)));
    assert!(fx.contains(&Effect::Focus(Field::Search)));
    let fx = m.update(Msg::Escape, at(0));
    assert!(fx.contains(&Effect::Keyboard(KeyMode::None)));
    let fx = m.update(Msg::TogglePanel, at(0));
    assert!(fx.contains(&Effect::Keyboard(KeyMode::Exclusive)));
    m.update(Msg::Go(Page::Wifi), at(0));
    m.net.aps.push(network::Ap { ssid: "x".into(), secured: true, ..Default::default() });
    m.update(Msg::PickAp(0), at(0));
    assert_eq!(m.keyboard(), KeyMode::Exclusive);
    m.update(Msg::Escape, at(0));
    assert!(m.prompt.pw.is_none());
    assert!(m.nav.showing(Page::Wifi));
    assert_eq!(m.keyboard(), KeyMode::Exclusive);
    m.update(Msg::Escape, at(0));
    assert!(m.nav.at_root());
    let fx = m.update(Msg::Escape, at(0));
    assert!(fx.contains(&Effect::Keyboard(KeyMode::None)));
}

#[test]
fn region_follows_visibility() {
    let mut m = model();
    assert_eq!(m.region_h(), BAR + HINT);
    m.update(Msg::Enter, at(0));
    m.update(Msg::DwellDone(at(0)), at(140));
    assert_eq!(m.region_h(), BAR);
    let fx = m.update(Msg::TogglePanel, at(140));
    assert!(fx.contains(&Effect::Region(SURFACE_H)));
}

#[test]
fn the_input_region_is_restated_even_when_it_has_not_changed() {
    let mut m = model();
    let fx = m.update(Msg::Start, at(0));
    assert!(fx.contains(&Effect::Region(BAR + HINT)), "a shell that has just started says what it takes input over: {fx:?}");
    let quiet = m.update(Msg::Tick, at(100));
    assert!(!quiet.iter().any(|e| matches!(e, Effect::Region(_))), "it does not repeat itself every frame");
    let later = m.update(Msg::Tick, at(REGION_RESTATE.as_millis() as u64 + 100));
    assert!(later.contains(&Effect::Region(BAR + HINT)), "and it says it again, so a region the compositor dropped cannot stay dropped: {later:?}");
}

#[test]
fn stale_timers_do_nothing() {
    let mut m = model();
    m.update(Msg::Toast("a".into()), at(0));
    m.update(Msg::Toast("b".into()), at(10));
    m.update(Msg::ToastHide(1), at(20));
    assert!(m.prompt.toast.target());
    m.update(Msg::ToastHide(2), at(30));
    assert!(!m.prompt.toast.target());
    m.update(Msg::Leave, at(0));
    m.update(Msg::Leave, at(1));
    m.update(Msg::Enter, at(2));
    m.update(Msg::HideNow(1), at(500));
    assert!(m.island.hovered());
}

#[test]
fn degraded_machine_has_no_optional_features() {
    let m = model();
    assert!(!m.bt.usable());
    assert!(m.bat.percent.is_none());
    assert!(!m.backlight.available);
    assert!(!m.caps.night && !m.caps.shot && !m.caps.pick);
    assert!(!m.notif.available);
}

#[test]
fn ipc_opened_panel_closes_when_idle_but_not_while_hovered() {
    let mut m = model();
    let fx = m.update(Msg::Ipc(Command::OpenPanel), at(0));
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::IpcIdle(1), .. })));
    m.update(Msg::Enter, at(100));
    m.update(Msg::IpcIdle(1), at(8000));
    assert!(m.nav.is_open());
    m.update(Msg::Leave, at(8001));
    m.update(Msg::Ipc(Command::Close), at(8500));
    m.update(Msg::Ipc(Command::OpenPanel), at(9000));
    m.update(Msg::IpcIdle(2), at(20000));
    assert!(!m.nav.is_open());
}

#[test]
fn only_a_command_that_opens_something_arms_the_idle_close() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    let fx = m.update(Msg::Ipc(Command::VolumeUp), at(10));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::IpcIdle(_), .. })));
    let fx = m.update(Msg::Ipc(Command::Close), at(20));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::IpcIdle(_), .. })));
    let fx = m.update(Msg::Ipc(Command::OpenPanel), at(30));
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::IpcIdle(_), .. })));
}

#[test]
fn switches_snap_on_the_first_sample_and_animate_afterwards() {
    let mut m = model();
    m.update(Msg::Net(network::Network { wifi_enabled: true, ..Default::default() }), at(0));
    assert!(m.radios.sw_wifi.settled_on());
    m.update(Msg::Bt(bluetooth::Bluetooth { powered: true, ..Default::default() }), at(0));
    assert!(m.radios.sw_bt.settled_on());
    m.update(Msg::Notif(notify::Notifications { paused: true, available: true, ..Default::default() }), at(0));
    assert!(m.radios.sw_dnd.settled_on());
    m.update(Msg::Net(network::Network { wifi_enabled: false, ..Default::default() }), at(10));
    assert!(m.radios.sw_wifi.active());
    m.update(Msg::Bt(bluetooth::Bluetooth { powered: false, ..Default::default() }), at(10));
    assert!(m.radios.sw_bt.active());
    m.update(Msg::Notif(notify::Notifications { paused: false, available: true, ..Default::default() }), at(10));
    assert!(m.radios.sw_dnd.active());
}

#[test]
fn a_stale_flush_generation_writes_nothing() {
    let mut m = model();
    m.update(Msg::Drag(Which::Vol, 0, 0.2), at(0));
    let fx = m.update(Msg::Drag(Which::Vol, 0, 0.4), at(10));
    let gen = fx
        .iter()
        .find_map(|e| if let Effect::Timer { msg: Msg::Flush(_, g), .. } = e { Some(*g) } else { None })
        .expect("flush armed");
    m.update(Msg::Release(Which::Vol, 0, 0.4), at(20));
    assert!(runs(&m.update(Msg::Flush(Which::Vol, gen), at(60))).is_empty());
}

#[test]
fn with_animations_off_the_panel_settles_in_one_tick() {
    let mut m = Model::new(scaled(0.0), at(0));
    m.update(Msg::TogglePanel, at(0));
    m.update(Msg::Tick, at(10));
    assert!(!m.animating());
    assert!(m.nav.panel.settled_on());
}

#[test]
fn first_frame_has_no_animation() {
    for pinned in [false, true] {
        let m = Model::new(Features { pinned, ..Default::default() }, at(0));
        assert!(!m.animating(), "pinned {pinned}");
        assert!(m.probe().iter().all(|(_, x)| x.is_finite()));
    }
}

#[test]
fn the_first_frame_after_a_long_idle_is_one_frame_long() {
    let mut m = model();
    m.update(Msg::Go(Page::Notif), at(0));
    settle(&mut m, 2000);
    assert!(!m.animating());
    m.update(Msg::Wheel(-100.0, 500.0), at(60_000));
    assert!(m.animating());
    m.update(Msg::Tick, at(60_016));
    assert!(m.paging.list.offset() < 40.0, "{}", m.paging.list.offset());
}

#[test]
fn the_confirm_dialog_keeps_its_labels_while_fading() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    m.update(Msg::Power(PowerAction::Restart), at(0));
    assert_eq!(m.dialog(), &Dialog::Power(PowerAction::Restart));
    m.update(Msg::Tick, at(100));
    m.update(Msg::ConfirmNo, at(100));
    assert!(m.prompt.power().is_none());
    assert!(m.prompt.modal.active());
    assert_eq!(m.dialog(), &Dialog::Power(PowerAction::Restart));
}

#[test]
fn a_day_click_selects_and_a_second_click_clears_it() {
    let mut m = model();
    let d = Ymd { year: 2026, month: 9, day: 6 };
    m.update(Msg::CalDay(d), at(0));
    assert_eq!(m.cal.sel, Some(d));
    m.update(Msg::CalDay(d), at(10));
    assert_eq!(m.cal.sel, None);
}

#[test]
fn presence_timings_follow_the_animation_scale() {
    let mut fast = Model::new(scaled(1.0), at(0));
    let mut slow = Model::new(scaled(8.0), at(0));
    for m in [&mut fast, &mut slow] {
        m.update(Msg::Start, at(0));
        m.update(Msg::Notif(notify::Notifications { items: vec![notify::Notif { id: 1, ..Default::default() }], available: true, ..Default::default() }), at(0));
        m.update(Msg::Tick, at(100));
    }
    assert!(fast.presences.k(Key::Notif(1)) > slow.presences.k(Key::Notif(1)));
}

#[test]
fn losing_focus_while_editing_is_ignored_until_edit_mode_ends() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 300);
    m.update(Msg::GridEdit(true), at(300));
    settle(&mut m, 700);
    assert!(m.drag.live);
    m.update(Msg::Unfocused, at(800));
    assert!(m.nav.is_open(), "a lost pointer or keyboard must not close the panel out from under a drag");
    assert!(m.drag.live);
    m.update(Msg::GridEdit(false), at(900));
    settle(&mut m, 1400);
    m.update(Msg::Unfocused, at(1500));
    assert!(!m.nav.is_open(), "leaving edit mode re-arms the normal behaviour");
}

#[test]
fn losing_keyboard_focus_closes_whatever_is_open() {
    let mut m = model();
    m.update(Msg::OpenApps, at(0));
    let fx = m.update(Msg::Unfocused, at(0));
    assert!(!m.nav.is_open());
    assert!(fx.contains(&Effect::Keyboard(KeyMode::None)));
    m.update(Msg::TogglePanel, at(10));
    m.update(Msg::Go(Page::Wifi), at(10));
    m.net.aps.push(network::Ap { ssid: "x".into(), secured: true, ..Default::default() });
    m.update(Msg::PickAp(0), at(10));
    assert!(m.prompt.pw.is_some());
    let fx = m.update(Msg::Unfocused, at(10));
    assert!(m.prompt.pw.is_none());
    assert!(!m.nav.is_open());
    assert!(fx.contains(&Effect::Keyboard(KeyMode::None)));
}

#[test]
fn nothing_animates_at_rest() {
    let mut m = model();
    settle(&mut m, 1000);
    assert!(!m.animating());
}

#[test]
fn an_ipc_opened_panel_never_idles_away_while_editing() {
    let mut m = model();
    m.update(Msg::Ipc(Command::OpenPanel), at(0));
    m.update(Msg::Ipc(Command::Edit(Some(true))), at(10));
    m.update(Msg::IpcIdle(1), at(20000));
    assert!(m.nav.is_open());
    m.update(Msg::Ipc(Command::Edit(Some(false))), at(20010));
    m.update(Msg::IpcIdle(1), at(40000));
    assert!(!m.nav.is_open());
}

#[test]
fn every_system_gauge_glides_one_way_to_its_reading_and_rests_exactly_on_it() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    let load = |cpu, disk| Msg::Load(uxivil_core::sysmon::Load { available: true, cpu, mem: 40, temp: Some(91), disk });
    let mut t = 0;
    for (cpu, disk) in [(30, Some(89)), (12, None), (100, Some(3))] {
        let reading = load(cpu, disk);
        let Msg::Load(l) = &reading else { unreachable!() };
        let want = |g: Meter| match g {
            Meter::Cpu => l.cpu,
            Meter::Memory => l.mem,
            Meter::Disk => l.disk.unwrap_or(0),
            Meter::Heat => l.temp.unwrap_or(0),
        } as f32
            / 100.0;
        let wants: Vec<f32> = Meter::ALL.map(want).to_vec();
        m.update(reading, at(t));
        let mut before: Vec<f32> = Meter::ALL.map(|g| m.meter_shown(g)).to_vec();
        let mut frames = 0;
        while m.animating() {
            t += 16;
            frames += 1;
            assert!(frames < 400, "the gauges settle");
            m.update(Msg::Tick, at(t));
            for (i, g) in Meter::ALL.into_iter().enumerate() {
                let now = m.meter_shown(g);
                let toward = (wants[i] - before[i]).signum();
                assert!((now - before[i]) * toward >= 0.0, "{g:?} never turns back on its way to {}: {} then {now}", wants[i], before[i]);
                before[i] = now;
            }
        }
        for (i, g) in Meter::ALL.into_iter().enumerate() {
            assert_eq!(m.meter_shown(g), wants[i], "{g:?} rests on its reading");
        }
        assert!(frames > 1, "a new reading is travelled to, not snapped");
    }
    assert_eq!(m.meter_text(Meter::Disk), "3%");
    assert!(m.meter_warns(Meter::Cpu) && m.meter_warns(Meter::Heat), "a full processor and a 91° die are said in the warning colour");
    assert!(!m.meter_warns(Meter::Memory) && !m.meter_warns(Meter::Disk));
    m.update(load(12, None), at(t + 16));
    assert_eq!(m.meter_text(Meter::Disk), "–", "a disk nobody measured says so instead of 0%");
}

#[test]
fn a_released_slider_rests_exactly_where_the_written_percent_is() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    m.update(Msg::Release(Which::Vol, 0, 0.6543), at(20));
    let rest = m.levels.vol_shown.get();
    assert_eq!(rest, 0.65);
    for i in 0..30 {
        m.update(Msg::Tick, at(30 + i * 16));
    }
    assert_eq!(m.levels.vol_shown.get(), rest, "the handle must not creep after release");
}

#[test]
fn a_popup_takes_input_over_its_own_band_and_leaves_the_rest_of_the_screen_alone() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Enter, at(0));
    m.update(Msg::DwellDone(at(0)), at(140));
    assert_eq!(m.region_h(), BAR);
    m.set_popup_band(96.0);
    let fx = m.update(
        Msg::Notif(uxivil_core::notify::Notifications {
            available: true,
            paused: false,
            waiting: 0,
            items: vec![uxivil_core::notify::Notif { id: 7, app: "Chat".into(), summary: "New message".into(), fresh: true, ..Default::default() }],
        }),
        at(200),
    );
    let region = fx.iter().find_map(|e| if let Effect::Region(h) = e { Some(*h) } else { None }).expect("a popup restates what it takes input over");
    assert!(region < SURFACE_H, "a notification never takes the whole screen: {region}");
    assert_eq!(region, BAR + CARD_GAP + 96, "it takes the bar and the band its cards fill, nothing more");
}

#[test]
fn the_system_widget_is_only_read_while_it_is_on_screen() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    assert!(m.blocks().is_on(Block::System), "a new native widget arrives on, like every one before it");
    let watched = |fx: &[Effect]| fx.iter().find_map(|e| match e {
        Effect::Run(Action::LoadWatch(on)) => Some(*on),
        _ => None,
    });
    let features = Features { load: true, boards: vec![(0, vec!["system".into(), "tiles".into()])], ..Features::default() };
    let mut m = Model::new(features, at(0));
    let mut fx = m.update(Msg::Start, at(0));
    assert_eq!(watched(&fx), None, "nothing is read while the panel is shut");
    fx = m.update(Msg::TogglePanel, at(10));
    for t in (20..400).step_by(16) {
        fx.extend(m.update(Msg::Tick, at(t)));
    }
    assert_eq!(watched(&fx), Some(true), "opened with the widget on the dashboard, the load is read");
    let fx = m.update(Msg::TogglePanel, at(500));
    let mut all = fx;
    for t in (510..900).step_by(16) {
        all.extend(m.update(Msg::Tick, at(t)));
    }
    assert_eq!(watched(&all), Some(false), "and it stops when the panel shuts");
}
