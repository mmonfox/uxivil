use super::support::*;
use super::super::*;
use crate::pill_items::PillItem;

#[test]
fn a_hidden_tile_also_hides_its_status_icon() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    assert!(m.presences.shown(Key::WifiStatus));
    m.update(Msg::LayoutToggle(LayoutRow::Tile(Tile::Wifi)), at(1));
    settle(&mut m, 1000);
    assert!(!m.presences.shown(Key::WifiStatus));
    m.update(Msg::LayoutToggle(LayoutRow::Tile(Tile::Wifi)), at(1001));
    settle(&mut m, 2000);
    assert!(m.presences.shown(Key::WifiStatus));
}

#[test]
fn first_service_sample_never_peeks() {
    let mut m = model();
    m.update(Msg::Audio(audio::Audio { volume: 30, ..Default::default() }), at(0));
    assert_eq!(m.island.peek(), None);
    m.update(Msg::Audio(audio::Audio { volume: 35, ..Default::default() }), at(10));
    assert_eq!(m.island.peek(), Some(Peek::Volume));
}

#[test]
fn peek_is_suppressed_while_a_popover_is_open_but_the_action_runs() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    let fx = m.update(Msg::Ipc(Command::VolumeUp), at(0));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::SetVolume(5))));
    assert_eq!(m.island.peek(), None);
}

#[test]
fn a_toast_shows_the_island_and_lets_it_go_again() {
    let mut m = model();
    assert!(!m.island.visible());
    let fx = m.update(Msg::Toast("hello".into()), at(0));
    assert!(m.island.shown());
    assert!(!m.nav.is_open());
    let gen = fx
        .iter()
        .find_map(|e| if let Effect::Timer { msg: Msg::IpcIdle(g), .. } = e { Some(*g) } else { None })
        .expect("idle close armed");
    m.update(Msg::IpcIdle(gen), at(20_000));
    assert!(!m.island.shown());
}

#[test]
fn the_island_holds_while_a_popover_is_open() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    m.update(Msg::Leave, at(0));
    let fx = m.update(Msg::HideNow(1), at(500));
    assert!(m.nav.is_open());
    assert!(m.island.shown());
    assert!(!fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::HideNow(_), .. })));
    let fx = m.update(Msg::Backdrop, at(600));
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::HideNow(2), .. })));
    m.update(Msg::HideNow(2), at(1100));
    assert!(!m.island.shown());
}

#[test]
fn screenshot_waits_until_the_island_is_hidden() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 400);
    assert!(m.island.visible());
    let fx = m.update(Msg::Screenshot, at(400));
    assert!(runs(&fx).is_empty());
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::RunHidden(Action::Screenshot), .. })));
    let fx = m.update(Msg::RunHidden(Action::Screenshot), at(440));
    assert!(runs(&fx).is_empty());
    settle(&mut m, 1200);
    assert!(!m.island.visible());
    let fx = m.update(Msg::RunHidden(Action::Screenshot), at(1200));
    assert_eq!(runs(&fx), vec![Action::Screenshot]);
}

#[test]
fn the_bar_retracts_only_after_the_popover_has_finished_closing() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 1000);
    assert!(m.island.shown());
    m.update(Msg::Ipc(Command::Close), at(1000));
    assert!(m.island.shown());
    settle(&mut m, 2000);
    assert!(!m.island.shown());
}

#[test]
fn losing_focus_retracts_the_bar_as_the_popover_finishes() {
    let mut m = model();
    m.update(Msg::TogglePanel, at(0));
    settle(&mut m, 1000);
    assert!(m.island.shown());
    m.update(Msg::Unfocused, at(1000));
    assert!(m.island.shown());
    settle(&mut m, 2000);
    assert!(!m.island.shown());
}

#[test]
fn opening_from_hidden_puts_the_bar_in_place_before_the_card_arrives() {
    let mut m = model();
    assert!(!m.island.visible());
    m.update(Msg::OpenNotif, at(0));
    assert_eq!(m.edge_margin(), 0);
    assert!(m.nav.panel.k() < 0.2);
}

#[test]
fn a_hovered_notification_reveals_its_dismiss_button() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(notify::Notifications { available: true, items: vec![notify::Notif { id: 9, ..Default::default() }], ..Default::default() }), at(0));
    assert_eq!(m.presences.k(Key::NotifDismiss(9)), 0.0);
    m.update(Msg::HoverNotif(9, true), at(0));
    assert!(m.presences.shown(Key::NotifDismiss(9)));
    assert_eq!(m.presences.k(Key::NotifDismiss(9)), 0.0);
    settle(&mut m, 400);
    assert_eq!(m.presences.k(Key::NotifDismiss(9)), 1.0);
    m.update(Msg::Notif(notify::Notifications { available: true, ..Default::default() }), at(400));
    settle(&mut m, 900);
    assert!(!m.presences.shown(Key::NotifDismiss(9)));
}

fn timer_for(fx: &[Effect], want: fn(&Msg) -> bool) -> Option<Duration> {
    fx.iter().find_map(|e| match e {
        Effect::Timer { after, msg } if want(msg) => Some(*after),
        _ => None,
    })
}

#[test]
fn a_slowed_shell_holds_a_toast_longer_than_it_takes_to_fade_in() {
    for scale in [1.0f32, 8.0, 20.0] {
        let mut m = Model::new(scaled(scale), at(0));
        let fx = m.update(Msg::Toast("hello".into()), at(0));
        let held = timer_for(&fx, |msg| matches!(msg, Msg::ToastHide(_))).expect("a toast arms its own hide");
        let fade_in = Duration::from_millis(dur(scale, TOAST_IN_MS));
        assert!(held > fade_in, "at scale {scale} the toast hides after {held:?}, before it has finished appearing in {fade_in:?}");
    }
}

#[test]
fn a_slowed_shell_holds_a_peek_longer_than_it_takes_the_island_to_arrive() {
    for scale in [1.0f32, 8.0, 20.0] {
        let mut m = Model::new(scaled(scale), at(0));
        let fx = m.update(Msg::Ipc(Command::Peek(Peek::Volume)), at(0));
        let held = timer_for(&fx, |msg| matches!(msg, Msg::PeekEnd(_))).expect("a peek arms its own end");
        let reveal = Duration::from_millis(dur(scale, crate::island::REVEAL_MS));
        assert!(held > reveal, "at scale {scale} the peek ends after {held:?}, before the island has finished arriving in {reveal:?}");
    }
}

#[test]
fn the_island_dwell_and_hide_delays_follow_the_animation_scale() {
    let fast = Island::new(false, 1.0, Timings::default(), at(0));
    let slow = Island::new(false, 20.0, Timings::default(), at(0));
    assert_eq!(fast.dwell_delay(), Duration::from_millis(crate::island::DWELL_MS));
    assert_eq!(slow.dwell_delay(), fast.dwell_delay() * 20);
    assert_eq!(slow.hide_delay(), fast.hide_delay() * 20);
    assert!(slow.hide_delay() > slow.hide_duration(), "the island must finish sliding away before the surface is dropped");
}

#[test]
fn an_island_tab_wash_fades_in_and_out_with_its_page_and_its_hover_never_snaps() {
    let mut m = Model::new(scaled(1.0), at(0));
    let tab = crate::nav::View::Page(Page::Notif);
    assert_eq!(m.pill_k(tab), 0.0);
    m.update(Msg::OpenNotif, at(0));
    assert!(m.pill_state(tab));
    let mut prev = m.pill_k(tab);
    for ms in (16..400).step_by(16) {
        m.update(Msg::Tick, at(ms));
        let k = m.pill_k(tab);
        assert!(k >= prev, "the active wash only rises while the page opens: {k} after {prev}");
        prev = k;
    }
    assert_eq!(prev, 1.0, "at rest the tab is fully lit");
    m.update(Msg::HoverTab(tab, true), at(400));
    m.update(Msg::Tick, at(416));
    let hover = m.island.tab_hover_k(tab);
    assert!(hover > 0.0 && hover < 1.0, "hover is a transition, not a switch: {hover}");
    m.update(Msg::OpenNotif, at(500));
    assert!(!m.pill_state(tab));
    let mut prev = m.pill_k(tab);
    assert_eq!(prev, 1.0, "closing does not drop the wash on the spot");
    for ms in (516..1000).step_by(16) {
        m.update(Msg::Tick, at(ms));
        let k = m.pill_k(tab);
        assert!(k <= prev, "the active wash only falls while the page closes: {k} after {prev}");
        prev = k;
    }
    assert_eq!(prev, 0.0);
    assert_eq!(m.island.tab_hover_k(tab), 1.0, "the pointer never left, so the hover wash is still there when the page is gone");
}

fn seat_of(m: &Model, i: PillItem) -> usize {
    m.drag.pills.shown().iter().position(|x| *x == i).unwrap_or_else(|| panic!("{i:?} is on the island"))
}

fn open_page(m: &mut Model, p: Page, now: u64) -> f32 {
    m.update(Msg::Go(p), at(now));
    m.page_direction()
}

fn open_dash(m: &mut Model, now: u64) -> f32 {
    m.update(Msg::TogglePanel, at(now));
    m.page_direction()
}

#[test]
fn a_page_arrives_from_the_side_its_own_tab_sits_on() {
    let mut m = model();
    m.update(Msg::Start, at(0));

    m.drag.pills.move_before(PillItem::Cal, PillItem::Dash(0));
    assert!(seat_of(&m, PillItem::Cal) < seat_of(&m, PillItem::Dash(0)), "the calendar tab has been arranged to the left of the dashboard tab");
    open_dash(&mut m, 10);
    assert_eq!(open_page(&mut m, Page::Cal, 20), -1.0, "so the calendar arrives from the left");
    assert_eq!(open_dash(&mut m, 30), 1.0, "and the dashboard comes back from the right");

    m.drag.pills.move_before(PillItem::Dash(0), PillItem::Cal);
    assert!(seat_of(&m, PillItem::Dash(0)) < seat_of(&m, PillItem::Cal), "now the dashboard tab is the left of the two");
    assert_eq!(open_page(&mut m, Page::Cal, 40), 1.0, "the same page arrives from the other side, because its tab moved");
    assert_eq!(open_dash(&mut m, 50), -1.0);
}

#[test]
fn a_page_with_no_tab_of_its_own_still_travels_in_from_beyond_the_one_that_opened_it() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    open_dash(&mut m, 10);
    assert_eq!(open_page(&mut m, Page::Wifi, 20), 1.0, "a page nothing on the island opens lies deeper than the dashboard");
    m.update(Msg::Back, at(30));
    assert_eq!(m.page_direction(), -1.0, "and backing out of it comes the other way");
}

#[test]
fn the_chips_read_left_to_right_the_way_the_dashboard_reads_top_to_bottom() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(
        Msg::Media(media::Media {
            players: vec![media::Player { bus: "a".into(), identity: "a".into(), title: "One".into(), playing: true, ..Default::default() }],
        }),
        at(1),
    );
    m.kb.active = "us".into();
    m.tiles.set_on(Tile::Kb, true);
    m.tiles.set_on(Tile::Wifi, true);
    m.tiles.move_before(Tile::Wifi, Tile::Kb);
    let board = m.drag.boards.get_mut(0);
    board.move_to(Block::Volume, 0);
    board.move_before(Block::Media, Block::Tiles);
    board.move_to_end(Block::Tiles);
    settle(&mut m, 2000);

    let seats = |m: &Model| m.chips_on(0).iter().map(|c| m.chip_seat(0, *c)).collect::<Vec<_>>();
    let mut sorted = seats(&m);
    sorted.sort();
    assert_eq!(seats(&m), sorted, "every chip that answers to something on the dashboard sits in that order: {:?}", m.chips_on(0));
    let row = m.chips_on(0);
    let seat = |i: PillItem| row.iter().position(|c| *c == i);
    assert!(seat(PillItem::Volume) < seat(PillItem::Music), "the volume slider is above the media block, so its chip is to the left: {row:?}");
    assert!(seat(PillItem::Music) < seat(PillItem::Wifi), "the media block is above the quick actions, so its chip comes before theirs: {row:?}");
    assert!(seat(PillItem::Wifi) < seat(PillItem::Layout), "wi-fi's button comes before the keyboard's: {row:?}");

    m.drag.boards.get_mut(0).move_to_end(Block::Volume);
    settle(&mut m, 4000);
    let row = m.chips_on(0);
    let seat = |i: PillItem| row.iter().position(|c| *c == i);
    assert!(seat(PillItem::Volume) > seat(PillItem::Layout), "sending the slider to the bottom sends its chip to the end: {row:?}");
}

#[test]
fn a_status_chip_sits_where_its_quick_action_sits() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    for t in [Tile::Wifi, Tile::Kb, Tile::Bt] {
        m.tiles.set_on(t, true);
    }
    m.kb.active = "us".into();
    for ms in [16, 200, 500] {
        m.update(Msg::Tick, at(ms));
    }
    m.tiles.move_to_end(Tile::Bt);
    m.tiles.move_before(Tile::Kb, Tile::Bt);
    m.tiles.move_before(Tile::Wifi, Tile::Kb);
    let action_seat = |m: &Model, t: Tile| m.tiles.shown_index(t).expect("a quick action on the dashboard");
    assert!(action_seat(&m, Tile::Wifi) < action_seat(&m, Tile::Kb), "wi-fi's button comes before the keyboard's");
    assert!(action_seat(&m, Tile::Kb) < action_seat(&m, Tile::Bt), "and the keyboard's before bluetooth's");

    let chip_seat = |m: &Model, i: PillItem| m.chips_on(0).iter().position(|c| *c == i);
    let shown: Vec<PillItem> = m.chips_on(0);
    let (wifi, kb) = (chip_seat(&m, PillItem::Wifi), chip_seat(&m, PillItem::Layout));
    assert!(wifi.is_some() && kb.is_some(), "both indicators are on the island: {shown:?}");
    assert!(wifi < kb, "the wi-fi indicator sits where its button sits, before the keyboard's: {shown:?}");

    m.tiles.move_to_end(Tile::Wifi);
    let shown: Vec<PillItem> = m.chips_on(0);
    let moved = shown.iter().position(|c| *c == PillItem::Wifi);
    assert!(moved > chip_seat(&m, PillItem::Layout), "sending the button to the end sends its indicator after the keyboard's too: {shown:?}");
}

#[test]
fn only_a_shell_with_no_saved_dashboard_starts_one_from_the_default_widgets() {
    let pill: Vec<String> = ["board3", "status"].map(String::from).to_vec();
    let file: Vec<String> = Block::NATIVE.iter().map(|b| if *b == Block::Volume { b.name().to_string() } else { format!("-{}", b.name()) }).collect();
    let saved = Model::new(Features { pill: pill.clone(), boards: vec![(0, file)], ..Features::default() }, at(0));
    assert!(saved.drag.boards.get(2).shown().is_empty(), "a made dashboard whose file is missing starts empty, even first in the island");
    assert_eq!(saved.drag.boards.get(0).shown(), vec![Block::Volume], "and the one that was saved loads as saved");
    let fresh = Model::new(Features { pill, ..Features::default() }, at(0));
    assert!(!fresh.drag.boards.get(2).shown().is_empty(), "with nothing saved at all, the first dashboard in the island starts from the defaults");
    assert!(fresh.drag.boards.get(0).shown().is_empty(), "and the next one starts empty, the way every made one does");
}

#[test]
fn the_panel_starts_on_the_oldest_dashboard_wherever_its_tab_sits() {
    let pill: Vec<String> = ["board3", "status"].map(String::from).to_vec();
    let file = |b: Block| Block::NATIVE.iter().map(|x| if *x == b { x.name().to_string() } else { format!("-{}", x.name()) }).collect::<Vec<_>>();
    let m = Model::new(Features { pill, boards: vec![(0, file(Block::Media)), (2, file(Block::Volume))], ..Features::default() }, at(0));
    assert_eq!(m.board(), 0, "the first one the user had opens first, even with a made one's tab to its left");
    assert_eq!(m.drag.boards.ids(), vec![0, 2]);
}
