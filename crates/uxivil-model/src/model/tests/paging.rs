use super::support::*;
use super::super::*;

#[test]
fn calendar_months_queue_and_reverse_like_launcher_pages() {
    let mut m = model();
    m.update(Msg::ToggleCal, at(0));
    m.update(Msg::CalNext, at(10));
    m.update(Msg::Tick, at(60));
    assert!(m.cal.page.active());
    m.update(Msg::CalNext, at(60));
    assert_eq!(m.cal.page.target(), 2);
    m.update(Msg::CalPrev, at(70));
    assert_eq!(m.cal.page.target(), 1);
    m.update(Msg::CalPrev, at(80));
    assert_eq!(m.cal.page.get(), 0);
    assert_eq!(m.cal.page.prev(), Some(1));
    for ms in (100..=2000).step_by(16) {
        m.update(Msg::Tick, at(ms));
    }
    assert_eq!(m.cal_offset(), 0);
    assert!(!m.cal.page.active());
}

#[test]
fn a_launcher_page_switch_can_turn_back_midway() {
    let mut m = Model::new(Features::default(), at(0));
    m.update(Msg::Start, at(0));
    m.launcher.apps = (0..80).map(|i| apps::App { id: format!("a{i}"), name: format!("App {i}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(m.launcher.apps.clone()), at(0));
    m.update(Msg::OpenApps, at(0));
    m.update(Msg::AppsPage(1), at(10));
    assert_eq!(m.launcher.page.get(), 1);
    m.update(Msg::Tick, at(60));
    assert!(m.launcher.page.active());
    m.update(Msg::AppsPage(-1), at(60));
    assert_eq!(m.launcher.page.get(), 0);
    assert_eq!(m.launcher.page.prev(), Some(1));
    m.update(Msg::AppsPage(1), at(70));
    assert_eq!(m.launcher.page.get(), 1);
    m.update(Msg::AppsPage(1), at(80));
    assert_eq!(m.launcher.page.get(), 2, "a quick second flip retargets instead of queueing");
    assert_eq!(m.launcher.page.target(), 2);
    for ms in (100..=2000).step_by(16) {
        m.update(Msg::Tick, at(ms));
    }
    assert_eq!(m.launcher.page.get(), 2);
    assert!(!m.launcher.page.active());
}

#[test]
fn calendar_then_status_never_shows_a_stale_page() {
    let mut m = model();
    m.update(Msg::OpenNotif, at(0));
    assert!(m.nav.showing(Page::Notif));
    m.update(Msg::ToggleCal, at(0));
    settle(&mut m, 2000);
    m.update(Msg::TogglePanel, at(2000));
    assert!(m.nav.at_root());
}

#[test]
fn launcher_arrows_page_and_wrap() {
    let mut m = model();
    let list: Vec<apps::App> = (0..25).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    assert_eq!(m.app_pages(), 2);
    m.update(Msg::Move(Step::Prev), at(0));
    assert_eq!(m.launcher.sel, 24);
    assert_eq!(m.launcher.page.get(), 1);
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher.sel, 0);
    assert_eq!(m.launcher.page.get(), 0);
    settle(&mut m, 1000);
    m.update(Msg::Wheel(-WHEEL_PX, 0.0), at(1000));
    assert_eq!(m.launcher.page.get(), 1);
    m.update(Msg::Wheel(-WHEEL_PX, 0.0), at(1000));
    assert_eq!(m.launcher.page.get(), 1);
    settle(&mut m, 2000);
    m.update(Msg::Wheel(-WHEEL_PX, 0.0), at(2000));
    assert_eq!(m.launcher.page.get(), 1);
    let fx = m.update(Msg::Submit, at(0));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::Launch(_))));
    assert!(!m.nav.is_open());
}

#[test]
fn scroll_commands_use_the_last_measured_content_height() {
    let mut m = model();
    m.update(Msg::Go(Page::Notif), at(0));
    m.update(Msg::Wheel(-10.0, 500.0), at(0));
    m.update(Msg::Ipc(Command::ScrollDown), at(10));
    settle(&mut m, 400);
    assert!((m.paging.list.offset() - (10.0 + WHEEL_PX)).abs() < 0.1);
    for _ in 0..10 {
        m.update(Msg::Ipc(Command::ScrollDown), at(400));
    }
    settle(&mut m, 900);
    assert!((m.paging.list.offset() - (500.0 - LIST_MAX)).abs() < 0.1);
}

#[test]
fn small_pixel_scrolls_add_up_to_one_page_and_reset_on_reversal() {
    let mut m = model();
    let list: Vec<apps::App> = (0..25).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    let step = WHEEL_PX / 5.0;
    for _ in 0..4 {
        m.update(Msg::Wheel(-step, 0.0), at(1000));
    }
    assert_eq!(m.launcher.page.target(), 0);
    m.update(Msg::Wheel(-step, 0.0), at(1000));
    assert_eq!(m.launcher.page.target(), 1);
    for _ in 0..4 {
        m.update(Msg::Wheel(-step, 0.0), at(1000));
    }
    m.update(Msg::Wheel(step, 0.0), at(1000));
    assert_eq!(m.launcher.page.target(), 1);
}

#[test]
fn a_dot_jumps_straight_to_its_page() {
    let mut m = model();
    let list: Vec<apps::App> = (0..25).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    m.update(Msg::AppsGoto(1), at(1000));
    assert_eq!(m.launcher.page.target(), 1);
    m.update(Msg::AppsGoto(9), at(1000));
    assert_eq!(m.launcher.page.target(), 1);
}

#[test]
fn a_swipe_follows_the_finger_and_commits_past_halfway() {
    let mut m = model();
    let list: Vec<apps::App> = (0..90).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    assert!(m.app_pages() >= 3);
    m.update(Msg::PageDragStart(200.0), at(1000));
    m.update(Msg::PageDragMove(200.0 - SWIPE_PX * 0.25), at(1010));
    assert!((m.launcher.page.progress() - 0.25).abs() < 0.01);
    assert_eq!(m.launcher.page.get(), 1);
    m.update(Msg::Tick, at(1200));
    assert!((m.launcher.page.progress() - 0.25).abs() < 0.01);
    m.update(Msg::PageDragEnd, at(1210));
    settle(&mut m, 2000);
    assert_eq!(m.launcher.page.get(), 0);
    m.update(Msg::PageDragStart(200.0), at(2000));
    m.update(Msg::PageDragMove(200.0 - SWIPE_PX * 0.8), at(2010));
    m.update(Msg::PageDragEnd, at(2020));
    settle(&mut m, 3000);
    assert_eq!(m.launcher.page.get(), 1);
}

#[test]
fn a_swipe_on_the_calendar_moves_months_not_pages() {
    let mut m = model();
    m.update(Msg::Clock(clock::Clock { today: Some(Ymd { year: 2026, month: 9, day: 6 }), ..Default::default() }), at(0));
    m.update(Msg::ToggleCal, at(0));
    settle(&mut m, 1000);
    m.update(Msg::PageDragStart(100.0), at(1000));
    m.update(Msg::PageDragMove(100.0 + SWIPE_PX), at(1010));
    m.update(Msg::PageDragEnd, at(1020));
    settle(&mut m, 2000);
    assert_eq!(m.cal.page.get(), -1);
    assert_eq!(m.launcher.page.target(), 0);
}

#[test]
fn dragging_past_the_first_page_snaps_back_without_flipping() {
    let mut m = model();
    let list: Vec<apps::App> = (0..90).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    m.update(Msg::PageDragStart(200.0), at(1000));
    m.update(Msg::PageDragMove(200.0 - SWIPE_PX), at(1010));
    assert_eq!(m.launcher.page.get(), 1);
    m.update(Msg::PageDragMove(200.0), at(1020));
    assert_eq!(m.launcher.page.get(), 0);
    assert!(m.launcher.page.prev().is_none());
    m.update(Msg::PageDragMove(200.0 + SWIPE_PX), at(1030));
    assert_eq!(m.launcher.page.get(), 0);
    assert!(m.launcher.page.prev().is_none());
    m.update(Msg::PageDragEnd, at(1040));
    settle(&mut m, 2000);
    assert_eq!(m.launcher.page.get(), 0);
}

#[test]
fn one_long_drag_crosses_several_pages() {
    let mut m = model();
    let list: Vec<apps::App> = (0..90).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    assert_eq!(m.app_pages(), 3);
    m.update(Msg::PageDragStart(400.0), at(1000));
    m.update(Msg::PageDragMove(400.0 - SWIPE_PX * 1.5), at(1010));
    assert_eq!(m.launcher.page.get(), 2);
    assert_eq!(m.launcher.page.prev(), Some(1));
    m.update(Msg::PageDragMove(400.0 - SWIPE_PX * 2.5), at(1020));
    assert_eq!(m.launcher.page.get(), 2);
    assert!(m.launcher.page.prev().is_none());
    m.update(Msg::PageDragEnd, at(1030));
    settle(&mut m, 2000);
    assert_eq!(m.launcher.page.get(), 2);
}

#[test]
fn a_wheel_flip_keeps_the_highlight_on_its_slot() {
    let mut m = model();
    let list: Vec<apps::App> = (0..90).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
    m.update(Msg::AppsLoaded(list), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    m.update(Msg::HoverApp(3, true), at(1000));
    assert_eq!(m.hover.slot, Some(3));
    m.update(Msg::Wheel(-WHEEL_PX, 0.0), at(1010));
    m.update(Msg::HoverApp(7, true), at(1020));
    assert_eq!(m.hover.slot, Some(3));
    settle(&mut m, 2000);
    m.update(Msg::HoverApp(7, true), at(2000));
    assert_eq!(m.hover.slot, Some(7));
}

#[test]
fn every_way_of_turning_the_page_lands_on_the_app_the_pointer_last_reported() {
    let flips: Vec<(&str, Vec<Msg>)> = vec![
        ("wheel", vec![Msg::Wheel(-WHEEL_PX, 0.0)]),
        ("dots", vec![Msg::AppsGoto(1)]),
        ("page", vec![Msg::AppsPage(1)]),
        ("drag", vec![Msg::PageDragStart(400.0), Msg::PageDragMove(400.0 - SWIPE_PX * 0.8), Msg::PageDragEnd]),
    ];
    for (how, flip) in flips {
        for (reported, landed) in [(vec![(3, false), (7, true)], Some(7)), (vec![(3, false)], None), (vec![(7, true), (3, false)], Some(7))] {
            let mut m = model();
            let list: Vec<apps::App> = (0..90).map(|i| apps::App { id: format!("a{i:02}"), name: format!("a{i:02}"), ..Default::default() }).collect();
            m.update(Msg::AppsLoaded(list), at(0));
            m.update(Msg::OpenApps, at(0));
            settle(&mut m, 1000);
            m.update(Msg::HoverApp(3, true), at(1000));
            for (i, msg) in flip.iter().enumerate() {
                m.update(msg.clone(), at(1010 + i as u64));
            }
            for (i, (slot, over)) in reported.iter().enumerate() {
                m.update(Msg::HoverApp(*slot, *over), at(1020 + i as u64));
            }
            settle(&mut m, 2000);
            assert_eq!(m.launcher.page.get(), 1, "{how}: the page turned");
            assert_eq!(
                m.hover.slot, landed,
                "{how}, pointer said {reported:?} mid-flip: a cell reports the pointer once, on change, so what the model set aside while the pages moved is what the landed page shows"
            );
        }
    }
}

#[test]
fn scrolling_the_workspace_dots_walks_the_list_and_stops_at_the_ends() {
    let mut m = model();
    let ws = |active: i32| hyprland::State {
        workspaces: (1..=3).map(|id| hyprland::Workspace { id, name: id.to_string(), windows: 1 }).collect(),
        active,
        ..Default::default()
    };
    m.update(Msg::Ws(ws(2)), at(0));
    let fx = m.update(Msg::WsScroll(-WHEEL_PX), at(10));
    assert!(fx.contains(&Effect::Run(Action::SwitchWorkspace(3))));
    let fx = m.update(Msg::WsScroll(-WHEEL_PX), at(20));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Run(Action::SwitchWorkspace(_)))));
    let fx = m.update(Msg::WsScroll(WHEEL_PX), at(30));
    assert!(fx.contains(&Effect::Run(Action::SwitchWorkspace(2))));
}

#[test]
fn a_wheel_burst_queues_one_month_per_notch() {
    let mut m = model();
    m.update(Msg::ToggleCal, at(0));
    m.update(Msg::CalScroll(-WHEEL_PX), at(0));
    assert_eq!(m.cal_offset(), 1);
    m.update(Msg::CalScroll(-WHEEL_PX), at(10));
    assert_eq!(m.cal_offset(), 1);
    assert_eq!(m.cal.page.target(), 2);
    settle(&mut m, 800);
    assert_eq!(m.cal_offset(), 2);
    m.update(Msg::CalScroll(-WHEEL_PX), at(800));
    assert_eq!(m.cal_offset(), 3);
    m.update(Msg::CalToday, at(800));
    settle(&mut m, 2000);
    assert_eq!(m.cal_offset(), 0);
}

