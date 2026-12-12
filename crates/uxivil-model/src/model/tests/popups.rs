use super::super::*;
use super::support::*;

fn arrive(id: u32, urgent: bool) -> notify::Notif {
    notify::Notif { id, app: "app".into(), summary: format!("n{id}"), fresh: true, urgent, ..notify::Notif::default() }
}

fn sample(items: Vec<notify::Notif>) -> notify::Notifications {
    notify::Notifications { available: true, paused: false, waiting: 0, items }
}

#[test]
fn only_three_popups_show_at_once_and_the_rest_wait_their_turn() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let items: Vec<notify::Notif> = (1..=6).rev().map(|id| arrive(id, false)).collect();
    m.update(Msg::Notif(sample(items)), at(10));
    assert_eq!(m.popups().len(), POPUP_MAX);
    assert_eq!(m.popups_more(), 3, "the flood queues instead of stacking forever");
    let shown: Vec<u32> = m.popups().iter().map(|(n, _, _)| n.id).collect();
    assert_eq!(shown, vec![1, 2, 3], "oldest first, in arrival order");
}

#[test]
fn a_popup_leaves_when_it_expires_and_lets_the_next_one_in() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let items: Vec<notify::Notif> = (1..=4).rev().map(|id| arrive(id, false)).collect();
    let fx = m.update(Msg::Notif(sample(items)), at(10));
    let expiries: Vec<Msg> = fx
        .iter()
        .filter_map(|e| match e {
            Effect::Timer { msg, .. } => Some(msg.clone()),
            _ => None,
        })
        .filter(|msg| matches!(msg, Msg::PopupExpire(..)))
        .collect();
    assert_eq!(expiries.len(), POPUP_MAX, "every shown popup gets its own timer");
    let Msg::PopupExpire(id, gen) = expiries[0].clone() else { panic!("expiry") };
    assert_eq!(id, 1);
    m.update(Msg::PopupExpire(id, gen), at(20));
    settle(&mut m, 400);
    let shown: Vec<u32> = m.popups().iter().map(|(n, _, _)| n.id).collect();
    assert_eq!(shown, vec![2, 3, 4], "the queued one takes the free slot");
    assert_eq!(m.popups_more(), 0);
    m.update(Msg::PopupExpire(id, gen), at(500));
    assert_eq!(m.popups().len(), 3, "a stale timer cannot close a later popup");
}

#[test]
fn an_urgent_popup_stays_until_it_is_touched() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Notif(sample(vec![arrive(1, true)])), at(10));
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::PopupExpire(..), .. })),
        "urgent popups are never put on a timer"
    );
    settle(&mut m, 2000);
    assert_eq!(m.popups().len(), 1);
    let fx = m.update(Msg::PopupDismiss(1), at(3000));
    assert!(runs(&fx).contains(&Action::NotifRemove(1)), "a dismissed popup closes as dismissed by the user, not as expired");
}

#[test]
fn hovering_a_popup_holds_it_open_until_the_pointer_leaves() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    let Some(Msg::PopupExpire(id, gen)) = fx.iter().find_map(|e| match e {
        Effect::Timer { msg: msg @ Msg::PopupExpire(..), .. } => Some(msg.clone()),
        _ => None,
    }) else {
        panic!("expiry")
    };
    m.update(Msg::PopupHover(1, true), at(20));
    let fx = m.update(Msg::PopupExpire(id, gen), at(30));
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::PopupExpire(..), .. })), "the timer is re-armed");
    assert_eq!(m.popups().len(), 1, "a hovered popup does not leave");
    m.update(Msg::PopupHover(1, false), at(40));
    m.update(Msg::PopupExpire(id, gen), at(50));
    settle(&mut m, 400);
    assert!(m.popups().is_empty());
}

#[test]
fn a_dragged_popup_flies_out_and_closes_the_notification() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(sample(vec![arrive(7, false)])), at(10));
    m.update(Msg::PopupDragStart(7, 100.0), at(20));
    m.update(Msg::PopupDragMove(120.0), at(30));
    let (_, _, dx) = m.popups()[0];
    assert_eq!(dx, 20.0, "a short drag follows the pointer");
    m.update(Msg::PopupDragEnd, at(40));
    settle(&mut m, 400);
    assert_eq!(m.popups().len(), 1, "a short drag springs back");
    m.update(Msg::PopupDragStart(7, 100.0), at(50));
    m.update(Msg::PopupDragMove(100.0 + NOTIF_DRAG_PX), at(60));
    let fx = m.update(Msg::PopupDragEnd, at(70));
    assert!(runs(&fx).contains(&Action::NotifRemove(7)), "a swipe closes as dismissed by the user");
    settle(&mut m, 400);
    assert!(m.popups().is_empty());
}

#[test]
fn clicking_a_popup_runs_the_default_action_and_forgets_the_notification() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let with_action = notify::Notif { default_action: true, ..arrive(3, false) };
    m.update(Msg::Notif(sample(vec![with_action])), at(10));
    let fx = m.update(Msg::PopupActivate(3), at(20));
    assert!(runs(&fx).contains(&Action::NotifActivate(3, "default".into())));
    assert!(m.notif.items.is_empty(), "an activated notification leaves the list too");
    settle(&mut m, 400);
    assert!(m.popups().is_empty());
}

#[test]
fn nothing_pops_up_while_notifications_are_paused() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let mut snap = sample(vec![arrive(1, false)]);
    snap.paused = true;
    m.update(Msg::Notif(snap), at(10));
    assert!(m.popups().is_empty());
    assert_eq!(m.popups_more(), 0, "silenced notifications do not queue up for later");
}

#[test]
fn should_pop_is_the_one_predicate_dnd_and_mute_both_go_through() {
    assert!(should_pop(false, &[], "app"));
    assert!(!should_pop(true, &[], "app"), "dnd silences every app");
    assert!(!should_pop(false, &["app".to_string()], "app"), "muting silences only the named app");
    assert!(should_pop(false, &["other".to_string()], "app"), "muting another app leaves this one alone");
    assert!(!should_pop(true, &["app".to_string()], "app"), "dnd and mute agree: either one is enough to silence");
}

#[test]
fn a_muted_app_never_pops_up_but_keeps_its_history() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::ToggleMuted("app".into()), at(5));
    assert!(m.app_muted("app"));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    assert!(m.popups().is_empty(), "a muted app's notification never pops up");
    assert_eq!(m.popups_more(), 0, "it does not queue either");
    assert!(m.notif.items.iter().any(|n| n.id == 1), "but it still lands in the notification history");
}

#[test]
fn unmuting_an_app_lets_the_next_notification_pop_but_not_a_missed_one() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::ToggleMuted("app".into()), at(5));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    assert!(m.popups().is_empty());
    m.update(Msg::ToggleMuted("app".into()), at(20));
    assert!(!m.app_muted("app"));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(30));
    assert!(m.popups().is_empty(), "the one that already arrived while muted is not retroactively popped, the same as dnd");
    m.update(Msg::Notif(sample(vec![arrive(1, false), arrive(2, false)])), at(40));
    let shown: Vec<u32> = m.popups().iter().map(|(n, _, _)| n.id).collect();
    assert_eq!(shown, vec![2], "the next one to arrive pops");
}

#[test]
fn muting_an_app_retracts_its_live_popup_through_the_same_mechanism_dnd_uses() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    assert_eq!(m.popups().len(), 1);
    m.update(Msg::ToggleMuted("app".into()), at(20));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(20));
    settle(&mut m, 400);
    assert!(m.popups().is_empty(), "muting an app retracts its own live popup on the next sample, exactly as dnd retracts every popup");
}

#[test]
fn the_muted_list_survives_a_save_load_round_trip_through_the_toggle() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::ToggleMuted("Mail".into()), at(10));
    assert!(runs(&fx).contains(&Action::SaveMuted(vec!["Mail".to_string()])), "muting saves the whole list");
    let fx = m.update(Msg::ToggleMuted("Calendar".into()), at(20));
    assert!(runs(&fx).contains(&Action::SaveMuted(vec!["Mail".to_string(), "Calendar".to_string()])));
    let fx = m.update(Msg::ToggleMuted("Mail".into()), at(30));
    assert!(runs(&fx).contains(&Action::SaveMuted(vec!["Calendar".to_string()])), "unmuting saves the list without it");
    assert!(!m.app_muted("Mail"));
    assert!(m.app_muted("Calendar"));
}

#[test]
fn a_notification_closed_elsewhere_takes_its_popup_with_it() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    assert_eq!(m.popups().len(), 1);
    m.update(Msg::Notif(sample(vec![])), at(20));
    settle(&mut m, 400);
    assert!(m.popups().is_empty());
}

#[test]
fn a_pointer_over_a_popup_counts_as_off_the_bar_so_the_seal_lifts() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    m.island.hide_until_leave(at(20));
    m.update(Msg::Pointer(10.0), at(30));
    m.update(Msg::DwellDone(at(30)), at(200));
    assert!(!m.island.shown(), "a sealed bar ignores the strip until the pointer goes elsewhere");
    m.update(Msg::Pointer(200.0), at(300));
    m.update(Msg::Pointer(10.0), at(320));
    m.update(Msg::DwellDone(at(320)), at(500));
    assert!(m.island.shown(), "moving down to a popup and back up reveals the bar again");
}

#[test]
fn the_reveal_strip_follows_the_surface_as_it_slides_up_and_down() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    assert!(!m.island.visible(), "the bar starts hidden");
    let hidden = m.strip_h();
    assert!(hidden > BAR as f32, "while hidden the surface is shifted up, so the strip sits lower in its own coordinates");
    m.update(Msg::Pointer(hidden - 1.0), at(10));
    m.update(Msg::DwellDone(at(10)), at(200));
    assert!(m.island.shown(), "hovering the screen edge still reveals the bar");
    settle(&mut m, 400);
    assert!((m.strip_h() - BAR as f32).abs() < 0.01, "once revealed the strip is just the bar");
    m.update(Msg::Pointer(BAR as f32 + 40.0), at(500));
    assert!(m.island.shown(), "moving down into the card does not hide it");
}

#[test]
fn the_pointer_inside_the_surface_keeps_the_bar_up_even_below_the_strip() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Pointer(10.0), at(10));
    m.update(Msg::DwellDone(at(10)), at(200));
    settle(&mut m, 400);
    assert!(m.island.shown());
    m.update(Msg::Leave, at(500));
    m.update(Msg::Pointer(200.0), at(520));
    m.update(Msg::HideNow(1), at(900));
    assert!(m.island.hovered(), "a pointer over the card still counts as hovering the shell");
    assert!(m.island.shown(), "so the bar does not slide away under the pointer");
}

#[test]
fn a_toast_with_no_popups_stays_shown_across_ticks() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Toast("Path copied".into()), at(10));
    assert!(m.island.shown());
    for i in 0..10 {
        m.update(Msg::Tick, at(20 + i * 16));
        assert!(m.island.shown(), "tick {i} hid the island even though only the toast, not a popup, is holding it up");
    }
}

fn expiry_of(fx: &[Effect]) -> Msg {
    fx.iter()
        .find_map(|e| match e {
            Effect::Timer { msg: msg @ Msg::PopupExpire(..), .. } => Some(msg.clone()),
            _ => None,
        })
        .expect("a fresh popup arms its own expiry timer")
}

fn hide_of(fx: &[Effect]) -> Option<Msg> {
    fx.iter().find_map(|e| match e {
        Effect::Timer { msg: msg @ Msg::HideNow(_), .. } => Some(msg.clone()),
        _ => None,
    })
}

#[test]
fn the_island_hides_only_once_hide_now_lands_not_on_the_next_tick() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    assert!(m.island.visible(), "the popup reveals the island on arrival");
    let Msg::PopupExpire(id, gen) = expiry_of(&fx) else { unreachable!() };

    let fx = m.update(Msg::PopupExpire(id, gen), at(20));
    let hide = hide_of(&fx).expect("the last popup leaving arms a HideNow timer, not an immediate hide");

    settle(&mut m, 400);
    assert!(m.island.visible(), "the popup's own fade-out finished, but HideNow has not been delivered yet");

    let Msg::HideNow(g) = hide else { unreachable!() };
    m.update(Msg::HideNow(g), at(500));
    assert!(!m.island.reveal.target(), "HideNow arms the island's own retreat");
    settle(&mut m, 900);
    assert!(!m.island.visible(), "the retreat settles once nothing else needs the island");
}

#[test]
fn a_password_prompt_defers_the_hide_that_a_cleared_popup_armed() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    let fx = m.update(Msg::Notif(sample(vec![arrive(2, false)])), at(10));
    let Msg::PopupExpire(id, gen) = expiry_of(&fx) else { unreachable!() };

    let fx = m.update(Msg::PopupExpire(id, gen), at(20));
    let Msg::HideNow(g) = hide_of(&fx).expect("hide timer") else { unreachable!() };

    m.prompt.pw = Some(PwPrompt::default());
    m.update(Msg::HideNow(g), at(30));
    assert!(m.island.visible(), "a live password prompt must keep the island up, same as it does for the panel-close path");
}

#[test]
fn the_reveal_strip_sits_at_whichever_edge_the_bar_is_docked_to() {
    let mut m = Model::new(tuned(|c| c.position = "bottom".into()), at(0));
    m.update(Msg::Start, at(0));
    let h = m.strip_h();
    assert!(m.in_strip(SURFACE_H as f32 - 1.0), "the bottom bar is revealed from the bottom edge");
    assert!(!m.in_strip(1.0), "the far edge is not the strip");
    m.update(Msg::Pointer(SURFACE_H as f32 - h + 1.0), at(10));
    m.update(Msg::DwellDone(at(10)), at(200));
    assert!(m.island.shown());
    let mut top = model();
    top.update(Msg::Start, at(0));
    assert!(top.in_strip(1.0), "the top bar is revealed from the top edge");
    assert!(!top.in_strip(SURFACE_H as f32 - 1.0));
}

#[test]
fn a_muted_app_stays_listed_after_its_notifications_are_gone_so_it_can_be_unmuted() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Notif(sample(vec![arrive(1, false)])), at(10));
    m.update(Msg::ToggleMuted("app".into()), at(20));
    m.update(Msg::Notif(sample(Vec::new())), at(30));
    assert!(m.notif.items.is_empty());
    assert_eq!(m.notified_apps(), vec!["app".to_string()], "the only way back to an app's popups is its row, so a muted app keeps it");
    m.update(Msg::ToggleMuted("app".into()), at(40));
    assert!(!m.app_muted("app"));
    assert!(m.notified_apps().is_empty(), "unmuted and with nothing to say, it leaves the list");
}
