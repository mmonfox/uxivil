use super::support::*;
use super::super::*;

#[test]
fn removed_notification_cannot_be_resurrected_by_a_refresh() {
    let mut m = model();
    let items = vec![notify::Notif { id: 1, ..Default::default() }, notify::Notif { id: 2, ..Default::default() }];
    m.update(Msg::Notif(notify::Notifications { items: items.clone(), available: true, ..Default::default() }), at(0));
    m.update(Msg::NotifRemove(1), at(0));
    assert_eq!(m.notif.items.len(), 1);
    m.update(Msg::Notif(notify::Notifications { items, available: true, ..Default::default() }), at(10));
    assert_eq!(m.notif.items.len(), 1);
    m.update(Msg::Notif(notify::Notifications { items: vec![notify::Notif { id: 2, ..Default::default() }], available: true, ..Default::default() }), at(20));
    assert!(m.notices.removed.is_empty());
}

#[test]
fn a_short_notification_drag_springs_back_and_a_long_one_dismisses() {
    let mut m = model();
    m.update(Msg::Notif(notify::Notifications { items: vec![notify::Notif { id: 7, ..Default::default() }], available: true, ..Default::default() }), at(0));
    m.update(Msg::NotifDragStart(7, 100.0), at(0));
    m.update(Msg::NotifDragMove(120.0), at(10));
    assert_eq!(m.notif_dx(7), 20.0);
    assert_eq!(m.notif_dx(8), 0.0);
    let fx = m.update(Msg::NotifDragEnd, at(20));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifRemove(_)))));
    assert!(m.notif_dx(7) > 0.0);
    settle(&mut m, 1000);
    assert_eq!(m.notif_dx(7), 0.0);
    m.update(Msg::NotifDragStart(7, 100.0), at(1000));
    m.update(Msg::NotifDragMove(100.0 - NOTIF_DRAG_PX), at(1010));
    let fx = m.update(Msg::NotifDragEnd, at(1020));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifRemove(7)))));
    assert!(m.notif_dx(7) <= -NOTIF_DRAG_PX);
    m.update(Msg::Tick, at(1040));
    assert!(m.notif_dx(7) < -NOTIF_DRAG_PX);
}

#[test]
fn the_pill_shows_one_icon_per_app_up_to_three_then_says_there_are_more() {
    let of = |id: u32, app: &str| notify::Notif { id, app: app.into(), ..notify::Notif::default() };
    let mut m = model();
    m.update(Msg::Start, at(0));
    let feed = |m: &mut Model, items: Vec<notify::Notif>, t: u64| {
        m.update(Msg::Notif(notify::Notifications { available: true, paused: false, waiting: 0, items }), at(t));
    };
    feed(&mut m, vec![of(1, "chat"), of(2, "chat"), of(3, "mail")], 10);
    let (icons, more) = m.notif_badges();
    assert_eq!(icons.iter().map(|n| n.id).collect::<Vec<_>>(), vec![1, 3], "one badge per app, newest first");
    assert!(!more);
    feed(&mut m, vec![of(1, "chat"), of(3, "mail"), of(4, "music"), of(5, "files")], 20);
    let (icons, more) = m.notif_badges();
    assert_eq!(icons.len(), PILL_ICONS);
    assert!(more, "the fourth app collapses into the more icon");
}

#[test]
fn dismissing_the_last_notification_hands_the_row_height_to_empty_without_a_dip() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(notify::Notifications { items: vec![notify::Notif { id: 9, ..Default::default() }], available: true, ..Default::default() }), at(0));
    settle(&mut m, 400);
    assert_eq!(m.presences.k(Key::Notif(9)), 1.0);
    assert_eq!(m.presences.k(Key::NotifEmpty), 0.0);
    m.update(Msg::NotifRemove(9), at(400));
    for t in (400..=800).step_by(10) {
        m.update(Msg::Tick, at(t));
        let leaving = m.presences.k(Key::Notif(9));
        let empty = m.presences.k(Key::NotifEmpty);
        assert!((leaving + empty - 1.0).abs() < 1e-3, "at {t}ms leaving={leaving} empty={empty} should be complementary, not sequential");
    }
    settle(&mut m, 800);
    assert_eq!(m.presences.k(Key::Notif(9)), 0.0);
    assert_eq!(m.presences.k(Key::NotifEmpty), 1.0);
}

#[test]
fn tapping_an_action_invokes_it_and_forgets_the_notification() {
    let mut m = model();
    let with_actions = notify::Notif { id: 4, actions: vec![("ok".into(), "Open".into()), ("later".into(), "Later".into())], ..Default::default() };
    m.update(Msg::Notif(notify::Notifications { items: vec![with_actions], available: true, ..Default::default() }), at(0));
    let fx = m.update(Msg::NotifAct(4, "later".into()), at(10));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifActivate(4, key)) if key == "later")));
    assert!(m.notif.items.is_empty(), "an acted notification leaves the list");
    let fx = m.update(Msg::NotifAct(4, "later".into()), at(20));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifActivate(..)))), "a gone notification cannot be acted on twice");
}

#[test]
fn a_body_tap_without_a_default_action_only_dismisses() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let plain = notify::Notif { id: 5, actions: vec![("ok".into(), "Open".into())], ..Default::default() };
    m.update(Msg::Notif(notify::Notifications { items: vec![plain], available: true, ..Default::default() }), at(10));
    let fx = m.update(Msg::PopupActivate(5), at(20));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifRemove(5)))));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifActivate(..)))), "the first action is not the default one");
}

fn replyable(id: u32) -> notify::Notif {
    notify::Notif { id, reply: Some(notify::Reply { placeholder: "Reply to Robin".into(), submit: "Send".into() }), ..Default::default() }
}

#[test]
fn a_reply_is_typed_into_the_notification_it_answers_and_sent_with_it_closing() {
    let mut m = model();
    m.update(Msg::Notif(notify::Notifications { items: vec![replyable(3), notify::Notif { id: 4, ..Default::default() }], available: true, ..Default::default() }), at(0));
    m.update(Msg::NotifReply(4), at(1));
    assert!(m.notices.reply.is_none(), "a notification without a reply action never opens a field");
    m.update(Msg::NotifReply(3), at(2));
    assert_eq!(m.replying_to(3), Some(""), "the field opens on the notification that was asked");
    assert_eq!(m.keyboard(), KeyMode::Exclusive, "typing wants the keyboard even while nothing else is open");
    settle(&mut m, 400);
    assert_eq!(m.presences.k(Key::NotifReply(3)), 1.0);
    assert_eq!(m.presences.k(Key::NotifReply(4)), 0.0, "the other row keeps no field");
    let fx = m.update(Msg::NotifReplySubmit, at(500));
    assert!(fx.iter().all(|e| !matches!(e, Effect::Run(Action::NotifReply(..)))), "an empty reply sends nothing");
    assert!(m.notif.items.iter().any(|n| n.id == 3), "and the notification stays");
    m.update(Msg::NotifReplyInput("on my way".into()), at(510));
    m.update(Msg::Notif(notify::Notifications { items: vec![replyable(3), notify::Notif { id: 4, ..Default::default() }, notify::Notif { id: 5, ..Default::default() }], available: true, ..Default::default() }), at(520));
    assert_eq!(m.replying_to(3), Some("on my way"), "a draft survives another notification arriving");
    let fx = m.update(Msg::NotifReplySubmit, at(600));
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Action::NotifReply(3, t)) if t == "on my way")), "the text goes back to the app");
    assert!(!m.notif.items.iter().any(|n| n.id == 3), "and the notification leaves like an acted one");
    assert!(m.notices.reply.is_none());
    assert_eq!(m.keyboard(), KeyMode::None, "the keyboard is released");
}

#[test]
fn notified_apps_lists_each_app_once_until_its_last_notification_leaves_and_never_counts_an_unnamed_app() {
    let mut m = model();
    assert!(m.notified_apps().is_empty(), "no notifications means no apps");
    let feed = |m: &mut Model, items: Vec<notify::Notif>, t: u64| {
        m.update(Msg::Notif(notify::Notifications { available: true, paused: false, waiting: 0, items }), at(t));
    };
    let of = |id: u32, app: &str| notify::Notif { id, app: app.into(), ..Default::default() };
    feed(&mut m, vec![of(1, "Mail")], 10);
    assert_eq!(m.notified_apps(), vec!["Mail".to_string()], "one notification means one app");
    feed(&mut m, vec![of(1, "Mail"), of(2, "Mail"), of(3, "Calendar"), of(4, "")], 20);
    assert_eq!(m.notified_apps(), vec!["Mail".to_string(), "Calendar".to_string()], "each app once, and an app with no name is never listed");
    m.update(Msg::NotifRemove(3), at(30));
    assert_eq!(m.notified_apps(), vec!["Mail".to_string()], "the app's last notification leaving drops it from the list");
    m.update(Msg::NotifRemove(1), at(40));
    m.update(Msg::NotifRemove(2), at(50));
    assert!(m.notified_apps().is_empty(), "the last app leaving empties the list");
}

#[test]
fn escape_leaves_the_reply_field_before_it_closes_anything_and_a_gone_notification_takes_its_draft() {
    let mut m = model();
    m.update(Msg::Notif(notify::Notifications { items: vec![replyable(3)], available: true, ..Default::default() }), at(0));
    m.update(Msg::Go(Page::Notif), at(1));
    m.update(Msg::NotifReply(3), at(2));
    m.update(Msg::NotifReplyInput("half".into()), at(3));
    m.update(Msg::Escape, at(4));
    assert!(m.notices.reply.is_none(), "escape closes the field first");
    assert!(m.nav.showing(Page::Notif), "and nothing else");
    m.update(Msg::NotifReply(3), at(5));
    m.update(Msg::NotifReplyInput("half".into()), at(6));
    m.update(Msg::NotifRemove(3), at(7));
    assert!(m.notices.reply.is_none(), "a dismissed notification takes its draft with it");
    assert_eq!(m.keyboard(), KeyMode::Exclusive, "the page still holds the keyboard");
}
