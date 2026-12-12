use super::support::*;
use super::super::*;

#[test]
fn a_closed_workspace_keeps_its_dot_until_it_has_faded() {
    let mut m = model();
    let ws = |ids: &[i32], active: i32| hyprland::State {
        workspaces: ids.iter().map(|id| hyprland::Workspace { id: *id, name: id.to_string(), windows: 1 }).collect(),
        active,
        ..Default::default()
    };
    m.update(Msg::Ws(ws(&[1, 2, 3], 1)), at(0));
    settle(&mut m, 1000);
    assert_eq!(m.ws_dots().len(), 3);
    m.update(Msg::Ws(ws(&[1, 3], 1)), at(1000));
    assert_eq!(m.ws_dots().len(), 3);
    settle(&mut m, 2000);
    assert_eq!(m.ws_dots().len(), 2);
    m.update(Msg::Ws(ws(&[1, 2, 3], 2)), at(2000));
    assert_eq!(m.ws_dots().len(), 3);
    assert_eq!(m.ws_index(), 1);
}

#[test]
fn swapping_workspaces_keeps_the_dot_row_the_same_width() {
    let (dot, wide, gap) = (6.0f32, 14.0f32, 6.0f32);
    let mut m = model();
    let ws = |ids: &[i32], active: i32| hyprland::State {
        workspaces: ids.iter().map(|id| hyprland::Workspace { id: *id, name: id.to_string(), windows: 0 }).collect(),
        active,
        ..Default::default()
    };
    let width = |m: &Model| -> f32 {
        m.ws_dots().iter().map(|w| m.presences.k(Key::Ws(w.id as u32)) * (gap + dot + (wide - dot) * m.ws_k(w.id))).sum()
    };
    m.update(Msg::Start, at(0));
    m.update(Msg::Ws(ws(&[1, 2], 2)), at(0));
    settle(&mut m, 1000);
    let before = width(&m);
    m.update(Msg::Ws(ws(&[1, 3], 3)), at(1000));
    for ms in 1001..1400 {
        m.update(Msg::Tick, at(ms));
        let now = width(&m);
        assert!((now - before).abs() < 1.0, "at {ms}: {now} vs {before}");
    }
}

#[test]
fn returning_from_a_new_workspace_never_dips_below_the_final_width() {
    let (dot, wide, gap) = (6.0f32, 14.0f32, 6.0f32);
    let ws = |ids: &[i32], active: i32| hyprland::State {
        workspaces: ids.iter().map(|id| hyprland::Workspace { id: *id, name: id.to_string(), windows: 0 }).collect(),
        active,
        ..Default::default()
    };
    let width = |m: &Model| -> f32 {
        m.ws_dots().iter().map(|w| m.presences.k(Key::Ws(w.id as u32)) * (gap + dot + (wide - dot) * m.ws_k(w.id))).sum()
    };
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ws(ws(&[1], 1)), at(0));
    settle(&mut m, 1000);
    let solo = width(&m);
    m.update(Msg::Ws(ws(&[1, 2], 2)), at(1000));
    settle(&mut m, 2000);
    m.update(Msg::Ws(ws(&[1], 1)), at(2000));
    let mut low = f32::MAX;
    for ms in 2001..2400 {
        m.update(Msg::Tick, at(ms));
        low = low.min(width(&m));
    }
    assert!((width(&m) - solo).abs() < 0.01, "settled {} vs {solo}", width(&m));
    assert!(low >= solo - 0.5, "dipped to {low} below {solo}");
}

#[test]
fn leaving_an_empty_workspace_narrows_the_row_without_overshooting() {
    let (dot, wide, gap) = (6.0f32, 14.0f32, 6.0f32);
    let ws = |ids: &[i32], active: i32| hyprland::State {
        workspaces: ids.iter().map(|id| hyprland::Workspace { id: *id, name: id.to_string(), windows: 0 }).collect(),
        active,
        ..Default::default()
    };
    let width = |m: &Model| -> f32 {
        m.ws_dots().iter().map(|w| m.presences.k(Key::Ws(w.id as u32)) * (gap + dot + (wide - dot) * m.ws_k(w.id))).sum()
    };
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ws(ws(&[1, 2], 2)), at(0));
    settle(&mut m, 1000);
    let start = width(&m);
    m.update(Msg::Ws(ws(&[1], 1)), at(1000));
    let mut last = start;
    for ms in 1001..1400 {
        m.update(Msg::Tick, at(ms));
        let now = width(&m);
        assert!(now <= last + 0.01, "grew at {ms}: {now} after {last}");
        last = now;
    }
    assert!((last - (gap + wide)).abs() < 0.01, "settled at {last}");
}

#[test]
fn switching_between_existing_workspaces_moves_the_wide_dot() {
    let ws = |active: i32| hyprland::State {
        workspaces: (1..=3).map(|id| hyprland::Workspace { id, name: id.to_string(), windows: 1 }).collect(),
        active,
        ..Default::default()
    };
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Ws(ws(1)), at(0));
    settle(&mut m, 1000);
    assert_eq!(m.ws_k(1), 1.0);
    assert_eq!(m.ws_k(2), 0.0);
    m.update(Msg::Ws(ws(2)), at(1000));
    assert!(m.animating());
    settle(&mut m, 2000);
    assert_eq!(m.ws_k(1), 0.0);
    assert_eq!(m.ws_k(2), 1.0);
}

