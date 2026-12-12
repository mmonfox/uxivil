use super::super::*;
use super::support::*;

use crate::blocks::Boards;
use crate::pill_items::{PillItem, PillItems};
use uxivil_core::config::{Config, ACCENTS, ACCENT_WALLPAPER, DATE_FORMATS, POSITIONS, THEMES, TIME_FORMATS};

fn saved(fx: &[Effect]) -> Vec<Config> {
    fx.iter().filter_map(|e| if let Effect::Run(Action::SaveConfig(c)) = e { Some(c.clone()) } else { None }).collect()
}

fn debounces(fx: &[Effect]) -> Vec<u32> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Timer { after, msg: Msg::SettingsSave(g) } if *after == Duration::from_millis(SAVE_DEBOUNCE_MS) => Some(*g),
            _ => None,
        })
        .collect()
}

fn open() -> Model {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Go(Page::Settings), at(0));
    settle(&mut m, 400);
    m
}

fn commit(m: &mut Model, msg: Msg, ms: u64) -> Vec<Config> {
    let fx = m.update(msg, at(ms));
    let gens = debounces(&fx);
    assert_eq!(gens.len(), 1, "a change asks for exactly one debounced save");
    assert!(saved(&fx).is_empty(), "nothing is written before the debounce elapses");
    let later = m.update(Msg::SettingsSave(gens[0]), at(ms + SAVE_DEBOUNCE_MS));
    saved(&later)
}

#[test]
fn the_settings_page_opens_from_the_socket_and_from_a_tile() {
    assert_eq!(crate::ipc::parse("open settings"), Some(Command::OpenPage(Page::Settings)));
    let mut m = model();
    m.update(Msg::Ipc(Command::OpenPage(Page::Settings)), at(0));
    assert!(m.nav.showing(Page::Settings));
    assert!(m.tile_available(Tile::Settings), "the settings tile is always offered");
    assert!(!m.tiles.is_on(Tile::Settings), "it starts in the palette, not on the dashboard");
}

#[test]
fn the_time_format_switches_between_the_offered_ones_and_saves_once() {
    let mut m = open();
    assert_eq!(m.settings.time_index(), Some(0));
    let wrote = commit(&mut m, Msg::SetTimeFormat(2), 10);
    assert_eq!(wrote.len(), 1);
    assert_eq!(wrote[0].time_format, TIME_FORMATS[2]);
    assert_eq!(m.settings.time_index(), Some(2));
    let again = m.update(Msg::SetTimeFormat(2), at(500));
    assert!(debounces(&again).is_empty(), "picking what is already picked writes nothing");
    assert!(m.update(Msg::SetTimeFormat(9), at(600)).is_empty(), "an index off the end changes nothing");
}

#[test]
fn the_date_format_switches_and_saves() {
    let mut m = open();
    let wrote = commit(&mut m, Msg::SetDateFormat(1), 10);
    assert_eq!(wrote[0].date_format, DATE_FORMATS[1]);
    assert_eq!(m.settings.date_index(), Some(1));
}

#[test]
fn the_position_toggles_between_top_and_bottom_and_saves() {
    let mut m = open();
    assert_eq!(m.settings.position_index(), Some(0));
    let wrote = commit(&mut m, Msg::SetPosition(1), 10);
    assert_eq!(wrote[0].position, POSITIONS[1]);
    assert!(wrote[0].at_bottom());
    assert_eq!(m.settings.position_index(), Some(1));
    let again = m.update(Msg::SetPosition(1), at(500));
    assert!(debounces(&again).is_empty(), "picking what is already picked writes nothing");
    assert!(m.update(Msg::SetPosition(4), at(600)).is_empty(), "an index off the end changes nothing");
    let back = commit(&mut m, Msg::SetPosition(0), 700);
    assert!(!back[0].at_bottom());
}

#[test]
fn a_chosen_format_picks_its_live_sample_and_falls_back_to_the_configured_one() {
    let mut m = open();
    m.update(
        Msg::Clock(clock::Clock {
            time: "custom".into(),
            date: "custom date".into(),
            today: None,
            minute: None,
            times: TIME_FORMATS.iter().map(|f| format!("t:{f}")).collect(),
            dates: DATE_FORMATS.iter().map(|f| format!("d:{f}")).collect(),
        }),
        at(10),
    );
    assert_eq!(m.clock_time(), format!("t:{}", TIME_FORMATS[0]));
    m.update(Msg::SetTimeFormat(2), at(20));
    assert_eq!(m.clock_time(), format!("t:{}", TIME_FORMATS[2]), "the pill follows the choice at once");
    m.update(Msg::SetDateFormat(2), at(20));
    assert_eq!(m.clock_date(), format!("d:{}", DATE_FORMATS[2]));
    assert_eq!(m.time_samples().len(), TIME_FORMATS.len());
    m.settings.cfg.time_format = "%s".into();
    assert_eq!(m.clock_time(), "custom", "a format of the user's own still shows what the clock probed");
}

#[test]
fn tile_columns_step_within_their_bounds_and_reflow_the_grid_at_once() {
    let mut m = open();
    assert_eq!(m.settings.cfg.tile_columns, tiles::DEFAULT_COLS);
    let before = m.shown_tiles().len();
    let wrote = commit(&mut m, Msg::SettingsStep(Knob::Columns, 1), 10);
    assert_eq!(m.settings.cfg.tile_columns, 5, "the model reflows without waiting for the save");
    assert_eq!(wrote[0].tile_columns, 5);
    assert_eq!(tiles::columns(before, m.settings.cfg.tile_columns), tiles::columns(before, 5), "grid_cells follow the new preference");
    for _ in 0..6 {
        m.update(Msg::SettingsStep(Knob::Columns, 1), at(100));
    }
    assert_eq!(m.settings.cfg.tile_columns, tiles::MAX_COLS, "stepping up stops at the top");
    assert!(m.update(Msg::SettingsStep(Knob::Columns, 1), at(200)).is_empty(), "a step at the bound is not a change");
    for _ in 0..9 {
        m.update(Msg::SettingsStep(Knob::Columns, -1), at(300));
    }
    assert_eq!(m.settings.cfg.tile_columns, tiles::MIN_COLS, "stepping down stops at the bottom");
}

#[test]
fn slow_motion_still_rescales_every_switch_when_the_speed_changes() {
    let mut m = open();
    m.update(Msg::SetAnimScale(ANIM_SCALES[4]), at(10));
    m.update(Msg::SetWifi(true), at(20));
    m.update(Msg::SetBt(true), at(20));
    m.update(Msg::SetDnd(true), at(20));
    settle(&mut m, 30);
    assert!(m.radios.sw_wifi.active(), "at twenty times the scale the wifi switch is still travelling");
    assert!(m.radios.sw_bt.active(), "at twenty times the scale the bt switch is still travelling");
    assert!(m.radios.sw_dnd.active(), "at twenty times the scale the dnd switch is still travelling");
    settle(&mut m, 4000);
    assert!(!m.radios.sw_wifi.active());
    assert!(!m.radios.sw_bt.active());
    assert!(!m.radios.sw_dnd.active());
}

#[test]
fn the_animation_speed_applies_to_the_running_model_and_saves() {
    let mut m = open();
    let wrote = commit(&mut m, Msg::SetAnimScale(ANIM_SCALES[4]), 10);
    assert_eq!(wrote[0].anim_scale, 20.0);
    assert_eq!(m.settings.anim_index(), Some(4));
    let slow = {
        m.update(Msg::Go(Page::Wifi), at(20));
        settle(&mut m, 100);
        m.nav.view.active()
    };
    assert!(slow, "at twenty times the scale a page change is still running a tenth of a second later");
    m.update(Msg::SetAnimScale(0.0), at(2000));
    settle(&mut m, 2400);
    m.update(Msg::Go(Page::Bt), at(2500));
    settle(&mut m, 2560);
    assert!(!m.animating(), "with motion off everything lands at once");
}

#[test]
fn the_peek_steppers_move_in_half_seconds_and_clamp_at_nought_and_ten() {
    let mut m = open();
    let wrote = commit(&mut m, Msg::SettingsStep(Knob::PeekVolume, 1), 10);
    assert_eq!(wrote[0].peek_volume_ms, 2700);
    assert_eq!(Knob::PeekVolume.shown(2700), "2.7s");
    for _ in 0..40 {
        m.update(Msg::SettingsStep(Knob::PeekVolume, 1), at(100));
    }
    assert_eq!(Knob::PeekVolume.get(&m.settings.cfg), 10_000);
    assert!(m.update(Msg::SettingsStep(Knob::PeekVolume, 1), at(200)).is_empty());
    for _ in 0..40 {
        m.update(Msg::SettingsStep(Knob::PeekMedia, -1), at(300));
    }
    assert_eq!(Knob::PeekMedia.get(&m.settings.cfg), 0);
    assert!(m.update(Msg::SettingsStep(Knob::PeekMedia, -1), at(400)).is_empty());
    m.update(Msg::SettingsStep(Knob::PeekLayout, 2), at(500));
    assert_eq!(Knob::PeekLayout.get(&m.settings.cfg), 2800);
}

#[test]
fn idle_close_steps_in_fives_and_reads_never_at_nought() {
    let mut m = open();
    let wrote = commit(&mut m, Msg::SettingsStep(Knob::IdleClose, 1), 10);
    assert_eq!(wrote[0].idle_close_s, 13);
    assert_eq!(Knob::IdleClose.shown(13), "13s");
    assert_eq!(Knob::IdleClose.shown(0), "Never");
    for _ in 0..40 {
        m.update(Msg::SettingsStep(Knob::IdleClose, -1), at(100));
    }
    assert_eq!(Knob::IdleClose.get(&m.settings.cfg), 0);
    for _ in 0..40 {
        m.update(Msg::SettingsStep(Knob::IdleClose, 1), at(200));
    }
    assert_eq!(Knob::IdleClose.get(&m.settings.cfg), 120);
}

#[test]
fn a_peek_change_reaches_the_island_without_a_restart() {
    let mut m = open();
    m.update(Msg::SettingsStep(Knob::PeekVolume, 4), at(10));
    assert_eq!(m.island.timings.peek_volume_ms, 4200);
    assert_eq!(Peek::Volume.hold(&m.island.timings, 1.0), Duration::from_millis(4200));
}

#[test]
fn the_edit_row_leaves_for_the_root_and_opens_the_palette_in_one_update() {
    let mut m = open();
    let fx = m.update(Msg::EditLayout, at(10));
    assert!(m.drag.live, "the palette is open");
    assert!(m.nav.at_root(), "and the card is on its way back to the root");
    assert!(m.nav.view.active(), "the page change is still travelling, so the two motions overlap");
    assert!(m.drag.palette.active(), "the palette is arriving at the same time");
    assert!(runs(&fx).is_empty(), "entering edit mode saves nothing");
    assert!(!m.nav.showing(Page::Settings));
}

#[test]
fn the_reset_row_arms_itself_and_only_a_second_tap_inside_the_hold_restores_the_defaults() {
    let mut m = open();
    m.update(Msg::LayoutToggle(LayoutRow::Tile(Tile::Settings)), at(10));
    m.update(Msg::GridEdit(true), at(20));
    assert!(m.drag.boards.get_mut(0).set_on(Block::Media, false));
    assert!(m.drag.pills.set_on(PillItem::Battery, false));
    assert_ne!(m.tiles, Tiles::default());
    let armed = m.update(Msg::ResetLayout, at(100));
    assert!(m.settings.confirm.armed(), "the first tap only asks");
    assert!(runs(&armed).is_empty(), "and restores nothing yet");
    assert_ne!(m.tiles, Tiles::default());
    assert!(
        armed.iter().any(|e| matches!(e, Effect::Timer { after, msg: Msg::ResetLayoutIdle(_) } if *after == Duration::from_millis(CONFIRM_MS))),
        "the question disarms itself after the hold"
    );
    let fired = m.update(Msg::ResetLayout, at(100 + CONFIRM_MS - 1));
    assert!(!m.settings.confirm.armed(), "answering puts the button back");
    assert!(matches!(runs(&fired).as_slice(), [Action::ResetLayout(names)] if [LayoutSection::Tiles.state_name(), LayoutSection::Island.state_name(), LayoutSection::board_file(0)].iter().all(|f| names.iter().any(|n| n == f))), "every state file, each dashboard's included, goes in one action");
    assert_eq!(m.tiles, Tiles::default());
    assert_eq!(m.drag.boards, Boards::default());
    assert_eq!(m.drag.pills, PillItems::default());
    settle(&mut m, 400);
    assert!(!m.animating(), "the presences settle on the new layout without a restart");
}

#[test]
fn an_unanswered_reset_forgets_itself_after_the_hold() {
    let mut m = open();
    let armed = m.update(Msg::ResetLayout, at(10));
    let Some(Effect::Timer { msg: Msg::ResetLayoutIdle(g), .. }) = armed.iter().find(|e| matches!(e, Effect::Timer { msg: Msg::ResetLayoutIdle(_), .. })).cloned() else {
        panic!("no disarm timer");
    };
    m.update(Msg::ResetLayoutIdle(g.wrapping_sub(1)), at(20));
    assert!(m.settings.confirm.armed(), "a stale timer leaves a fresh question standing");
    m.update(Msg::ResetLayoutIdle(g), at(10 + CONFIRM_MS));
    assert!(!m.settings.confirm.armed());
    let again = m.update(Msg::ResetLayout, at(4000));
    assert!(m.settings.confirm.armed(), "the next tap asks again instead of firing");
    assert!(runs(&again).is_empty());
}

#[test]
fn leaving_the_settings_page_for_the_editor_puts_the_reset_question_away() {
    let mut m = open();
    m.update(Msg::ResetLayout, at(10));
    assert!(m.settings.confirm.armed());
    m.update(Msg::EditLayout, at(20));
    assert!(!m.settings.confirm.armed(), "an armed question never survives the page it was asked on");
}

#[test]
fn the_tiles_row_opens_the_tiles_page() {
    let mut m = open();
    m.update(Msg::Go(Page::Tiles), at(10));
    assert!(m.nav.showing(Page::Tiles));
}

#[test]
fn a_burst_of_changes_writes_the_config_once() {
    let mut m = open();
    let mut gens = Vec::new();
    for d in 0..4 {
        gens.extend(debounces(&m.update(Msg::SettingsStep(Knob::IdleClose, 1), at(10 + d * 10))));
    }
    assert_eq!(gens.len(), 4, "every change arms a fresh timer");
    let mut writes = 0;
    for g in &gens {
        writes += saved(&m.update(Msg::SettingsSave(*g), at(500))).len();
    }
    assert_eq!(writes, 1, "only the last timer of the burst writes");
    assert_eq!(m.settings.cfg.idle_close_s, 8 + 4 * 5);
}

#[test]
fn a_chosen_wallpaper_folder_is_not_undone_by_the_next_settings_change() {
    let mut m = open();
    let dir = std::path::PathBuf::from("/home/user/pics/wall");
    let fx = m.update(Msg::WallDirPicked(Some(dir.clone())), at(10));
    assert!(runs(&fx).contains(&Action::SetWallDir(dir.clone())));
    assert_eq!(m.settings.cfg.wallpaper_dir, dir.to_string_lossy(), "the picked folder is what a later save writes");
    let wrote = commit(&mut m, Msg::SettingsStep(Knob::IdleClose, 1), 100);
    assert_eq!(wrote.len(), 1);
    assert_eq!(wrote[0].wallpaper_dir, dir.to_string_lossy(), "a knob nudge never writes the folder the user left behind");
}

#[test]
fn each_page_remembers_whether_it_is_shown_as_a_grid_or_a_list_on_its_own() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    assert!(!m.listed(Page::Apps) && !m.listed(Page::Files), "both pages start as grids");
    assert_eq!(m.view_index(Page::Apps), Some(0));

    let fx = m.update(Msg::SetView(Page::Files, 1), at(10));
    assert!(m.listed(Page::Files), "the files page is a list now");
    assert!(!m.listed(Page::Apps), "and the launcher is untouched");
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::SettingsSave(_), .. })), "the choice is written down");

    m.update(Msg::SetView(Page::Files, 1), at(20));
    assert_eq!(m.view_index(Page::Files), Some(1), "asking for the shape it already has changes nothing");
    m.update(Msg::SetView(Page::Files, 9), at(30));
    assert_eq!(m.view_index(Page::Files), Some(1), "and a shape that does not exist is ignored");

    m.update(Msg::SetView(Page::Files, 0), at(40));
    assert!(!m.listed(Page::Files), "asking for the grid brings it back");
    assert_eq!(m.view_index(Page::Wifi), None, "a page with no two shapes has no answer to give");
}

#[test]
fn the_name_a_view_is_offered_under_is_the_one_it_is_saved_under() {
    assert_eq!(VIEW_LABELS.len(), uxivil_core::config::VIEWS.len(), "Settings offers a shape the config cannot hold");
    for (label, key) in VIEW_LABELS.iter().zip(uxivil_core::config::VIEWS) {
        assert_eq!(label.to_lowercase(), key, "the Settings row reading {label} saves {key}, so the two lists have drifted apart");
    }
}

#[test]
fn the_name_a_theme_or_accent_is_offered_under_is_the_one_it_is_saved_under() {
    assert_eq!(THEME_LABELS.len(), THEMES.len());
    for (label, key) in THEME_LABELS.iter().zip(THEMES) {
        assert_eq!(label.to_lowercase(), key, "the Settings row reading {label} saves {key}, so the two lists have drifted apart");
    }
    assert_eq!(ACCENT_LABELS.len(), ACCENTS.len());
    for (label, key) in ACCENT_LABELS.iter().zip(ACCENTS) {
        assert_eq!(label.to_lowercase(), key, "the Settings row reading {label} saves {key}, so the two lists have drifted apart");
    }
}

#[test]
fn choosing_a_theme_or_accent_saves_and_blends_toward_the_exact_target_without_snapping() {
    let mut m = open();
    assert_eq!(m.settings.theme_index(), Some(0));
    assert_eq!(m.settings.accent_index(), Some(0));
    assert!(!m.settings.blend.active(), "the default look starts settled");

    let wrote = commit(&mut m, Msg::SetTheme(1), 10);
    assert_eq!(wrote[0].theme, "light");
    assert_eq!(m.settings.theme_index(), Some(1));
    assert!(m.settings.blend.active(), "the new look blends in rather than snapping");

    let mut last_k = -1.0f32;
    for ms in (20..300).step_by(16) {
        m.update(Msg::Tick, at(ms));
        let (_, _, k) = m.settings.theme_blend();
        assert!(k >= last_k - 1e-6, "progress at {ms}ms ({k}) runs behind the last sample ({last_k})");
        last_k = k;
    }
    assert!(last_k > 0.0, "some real progress was made across those ticks");

    settle(&mut m, 2000);
    assert!(!m.settings.blend.active(), "the blend settles");
    assert_eq!(m.settings.blend.get(), ThemeKey { light: true, accent: 0 }, "it settles on exactly the chosen look, never a hair short");
    let (cur, prev, k) = m.settings.theme_blend();
    assert_eq!((cur, prev, k), (ThemeKey { light: true, accent: 0 }, None, 1.0), "a settled blend draws only the target, at full strength");

    let wrote = commit(&mut m, Msg::SetAccent(1), 2100);
    assert_eq!(wrote[0].accent, "blue");
    m.update(Msg::Tick, at(2160));
    let (mid_cur, mid_prev, mid_k) = m.settings.theme_blend();
    assert_eq!(mid_cur, ThemeKey { light: true, accent: 1 });
    assert_eq!(mid_prev, Some(ThemeKey { light: true, accent: 0 }), "the old accent is still fading, not gone at once");
    assert!(mid_k > 0.0 && mid_k < 1.0, "caught mid-flight, not before it started or after it settled");

    commit(&mut m, Msg::SetAccent(0), 2170);
    let (back_cur, back_prev, _) = m.settings.theme_blend();
    assert_eq!(back_cur, ThemeKey { light: true, accent: 0 }, "switching back makes the original the live value again");
    assert_eq!(back_prev, Some(ThemeKey { light: true, accent: 1 }), "the interrupted choice is what now fades, not a restart from nothing");
    assert!(m.settings.blend.active(), "reversing mid-flight is still a blend, not an instant snap back");

    settle(&mut m, 2000);
    assert!(!m.settings.blend.active());
    assert_eq!(m.settings.blend.get(), ThemeKey { light: true, accent: 0 }, "reversing mid-flight still lands back on the original exactly");
}

#[test]
fn choosing_wallpaper_as_the_accent_blends_to_whichever_of_the_six_the_wallpaper_samples_to() {
    let mut m = open();
    assert_eq!(m.settings.wallpaper_accent, 0, "nothing sampled yet reads as the same violet the low-saturation fallback would give");

    let wrote = commit(&mut m, Msg::SetAccent(ACCENTS.len()), 10);
    assert_eq!(wrote[0].accent, ACCENT_WALLPAPER);
    assert_eq!(m.settings.accent_index(), Some(ACCENTS.len()));
    assert!(!m.settings.blend.active(), "picking wallpaper mode while it still reads violet changes nothing to blend toward");

    m.update(Msg::WallpaperAccent(2), at(500));
    assert_eq!(m.settings.wallpaper_accent, 2);
    assert!(m.settings.blend.active(), "a sampled wallpaper colour that actually differs blends in");

    let mut last_k = -1.0f32;
    for ms in (510..800).step_by(16) {
        m.update(Msg::Tick, at(ms));
        let (_, _, k) = m.settings.theme_blend();
        assert!(k >= last_k - 1e-6, "progress at {ms}ms ({k}) runs behind the last sample ({last_k})");
        last_k = k;
    }
    assert!(last_k > 0.0 && last_k < 1.0, "caught mid-flight");
    let (mid_cur, mid_prev, _) = m.settings.theme_blend();
    assert_eq!(mid_cur, ThemeKey { light: false, accent: 2 });
    assert_eq!(mid_prev, Some(ThemeKey { light: false, accent: 0 }));

    settle(&mut m, 2000);
    assert!(!m.settings.blend.active(), "the blend settles");
    assert_eq!(m.settings.blend.get(), ThemeKey { light: false, accent: 2 }, "it settles on exactly the sampled accent, never a hair short");
    assert_eq!(m.settings.theme_blend(), (ThemeKey { light: false, accent: 2 }, None, 1.0), "a settled blend draws only the target, at full strength");

    m.update(Msg::WallpaperAccent(5), at(3000));
    assert!(m.settings.blend.active(), "a second wallpaper changes through the same switch, not a second motion path");
    let mut last_k = -1.0f32;
    for ms in (3010..3300).step_by(16) {
        m.update(Msg::Tick, at(ms));
        let (_, _, k) = m.settings.theme_blend();
        assert!(k >= last_k - 1e-6, "progress at {ms}ms ({k}) runs behind the last sample ({last_k})");
        last_k = k;
    }
    settle(&mut m, 2000);
    assert_eq!(m.settings.blend.get(), ThemeKey { light: false, accent: 5 });

    commit(&mut m, Msg::SetAccent(1), 6000);
    settle(&mut m, 2000);
    assert_eq!(m.settings.blend.get(), ThemeKey { light: false, accent: 1 }, "a named accent overrides the sample immediately");
    let before = m.settings.wallpaper_accent;
    m.update(Msg::WallpaperAccent(3), at(6100));
    assert_eq!(m.settings.wallpaper_accent, 3, "the sample keeps arriving even while a named accent is shown");
    assert_ne!(before, m.settings.wallpaper_accent);
    assert!(!m.settings.blend.active(), "it is stored quietly rather than disturbing the accent actually shown");
    assert_eq!(m.settings.blend.get(), ThemeKey { light: false, accent: 1 });
}

#[test]
fn every_page_that_draws_rows_is_one_column_wide() {
    let m = model();
    for p in [Page::Clipboard, Page::Notif, Page::Tray, Page::Wifi, Page::Bt] {
        assert_eq!(m.cols(p), 1, "{p:?} draws one row at a time, so an arrow moves by one");
    }
    assert!(m.cols(Page::Apps) > 1, "a grid is wider than that");
}

#[test]
fn the_screen_row_shows_only_when_there_is_a_choice_and_a_pick_moves_the_shell() {
    let mut m = model();
    m.update(Msg::Screens(vec!["DP-1".into()]), at(0));
    assert!(!m.settings.picks_screens(), "one screen and nothing chosen is no choice");
    m.update(Msg::Screens(vec!["DP-1".into(), "HDMI-A-1".into()]), at(0));
    assert!(m.settings.picks_screens());
    assert_eq!(m.settings.screen_choices(), ["Auto", "DP-1", "HDMI-A-1"]);
    assert_eq!(m.settings.screen_index(), Some(0), "nothing chosen is the screen the compositor gives");
    let fx = m.update(Msg::SetScreen(2), at(10));
    assert_eq!(m.settings.cfg.output, "HDMI-A-1");
    assert_eq!(saved(&fx).last().map(|c| c.output.as_str()), Some("HDMI-A-1"), "written before the shell goes");
    assert!(fx.iter().any(|e| matches!(e, Effect::Timer { msg: Msg::Restart, .. })), "and then it restarts onto that screen");
    assert_eq!(runs(&m.update(Msg::Restart, at(1010))), vec![Action::Restart]);
    assert!(m.update(Msg::SetScreen(2), at(20)).is_empty(), "choosing it again does nothing");
}

#[test]
fn a_chosen_screen_that_is_gone_can_still_be_unchosen() {
    let mut m = Model::new(tuned(|c| c.output = "DP-3".into()), at(0));
    m.update(Msg::Screens(vec!["DP-1".into()]), at(0));
    assert!(m.settings.picks_screens(), "a screen chosen in the file is shown even when it is unplugged");
    assert_eq!(m.settings.screen_choices(), ["Auto", "DP-1", "DP-3"]);
    assert_eq!(m.settings.screen_index(), Some(2));
    m.update(Msg::SetScreen(0), at(10));
    assert_eq!(m.settings.cfg.output, "", "Auto clears it");
}

const REMEMBERED: [&str; 1] = ["last_calendar"];

#[test]
fn every_key_in_the_config_file_is_changed_by_a_control_in_the_shell() {
    use uxivil_core::config::{written, KEYS};
    for key in KEYS {
        if REMEMBERED.contains(&key) {
            continue;
        }
        let mut m = super::calendars::synced(30);
        m.update(Msg::Screens(vec!["DP-1".into(), "HDMI-A-1".into()]), at(31));
        let before = written(&m.settings.cfg, key);
        let msgs = match key {
            "time_format" => vec![Msg::SetTimeFormat(1)],
            "date_format" => vec![Msg::SetDateFormat(1)],
            "peek_volume_ms" => vec![Msg::SettingsStep(Knob::PeekVolume, 1)],
            "peek_layout_ms" => vec![Msg::SettingsStep(Knob::PeekLayout, 1)],
            "peek_media_ms" => vec![Msg::SettingsStep(Knob::PeekMedia, 1)],
            "idle_close_s" => vec![Msg::SettingsStep(Knob::IdleClose, 1)],
            "lock_after_min" => vec![Msg::SettingsStep(Knob::LockAfter, 1)],
            "suspend_after_min" => vec![Msg::SettingsStep(Knob::SuspendAfter, 1)],
            "night_from" => vec![Msg::SettingsStep(Knob::NightFrom, 1)],
            "night_until" => vec![Msg::SettingsStep(Knob::NightUntil, 1)],
            "quiet_from" => vec![Msg::SettingsStep(Knob::QuietFrom, 1)],
            "quiet_until" => vec![Msg::SettingsStep(Knob::QuietUntil, 1)],
            "output" => vec![Msg::SetScreen(1)],
            "tile_columns" => vec![Msg::SettingsStep(Knob::Columns, 1)],
            "wallpaper_dir" => vec![Msg::WallDirPicked(Some("/srv/walls".into()))],
            "anim_scale" => vec![Msg::SetAnimScale(0.0)],
            "calendar_order" => vec![Msg::CalGrab(1.5), Msg::CalCursor(0.5), Msg::CalDrop],
            "hidden_calendars" => vec![Msg::CalShown("Work".into())],
            "position" => vec![Msg::SetPosition(1)],
            "apps_view" => vec![Msg::SetView(Page::Apps, 1)],
            "files_view" => vec![Msg::SetView(Page::Files, 1)],
            "theme" => vec![Msg::SetTheme(1)],
            "accent" => vec![Msg::SetAccent(1)],
            other => panic!("`{other}` can only be changed by editing the config file; give it a control in the shell, or name it in REMEMBERED if the shell writes it on its own"),
        };
        for (i, msg) in msgs.into_iter().enumerate() {
            m.update(msg, at(40 + i as u64));
        }
        assert_ne!(written(&m.settings.cfg, key), before, "the control for `{key}` changed nothing");
    }
}

fn away(lock: u64, suspend: u64) -> Model {
    let mut m = Model::new(tuned(|c| {
        c.lock_after_min = lock;
        c.suspend_after_min = suspend;
    }), at(0));
    m.update(Msg::Idle(uxivil_core::idle::Idle { available: true, idle: vec![] }), at(0));
    m
}

fn idle_for(secs: &[u32]) -> Msg {
    Msg::Idle(uxivil_core::idle::Idle { available: true, idle: secs.to_vec() })
}

#[test]
fn nothing_locks_or_sleeps_on_its_own_until_the_user_says_after_how_long() {
    let m = away(0, 0);
    assert!(m.idle_timeouts().is_empty(), "both start at never: nothing is watched");
    let mut m = away(5, 30);
    assert_eq!(m.idle_timeouts(), [300, 1800]);
    assert_eq!(runs(&m.update(idle_for(&[300]), at(10))), vec![Action::Lock]);
    assert!(runs(&m.update(idle_for(&[300]), at(20))).is_empty(), "idle the same as before is not a new reason to lock");
    assert_eq!(runs(&m.update(idle_for(&[300, 1800]), at(30))), vec![Action::Lock, Action::Suspend], "a sleeping machine is locked when it wakes");
}

#[test]
fn caffeine_keeps_the_machine_awake_and_unlocked() {
    let mut m = away(5, 10);
    m.update(Msg::Caffeine(uxivil_core::caffeine::Caffeine { available: true, on: true }), at(5));
    assert!(runs(&m.update(idle_for(&[300, 600]), at(10))).is_empty());
}

#[test]
fn the_same_minutes_for_both_lock_and_sleep_once() {
    let mut m = away(10, 10);
    assert_eq!(m.idle_timeouts(), [600], "one watch, not two");
    assert_eq!(runs(&m.update(idle_for(&[600]), at(10))), vec![Action::Lock, Action::Suspend]);
}
