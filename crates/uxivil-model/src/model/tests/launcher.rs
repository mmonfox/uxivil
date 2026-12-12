use super::support::*;
use super::super::*;

#[test]
fn search_field_appears_with_the_first_character() {
    let mut m = model();
    m.update(Msg::OpenApps, at(0));
    assert!(!m.launcher.search.target());
    m.update(Msg::AppsQuery("f".into()), at(0));
    assert!(m.launcher.search.target());
    m.update(Msg::AppsQuery(String::new()), at(0));
    assert!(!m.launcher.search.target());
}

#[test]
fn ticks_do_not_recompute_the_launcher_hits() {
    let mut m = model();
    m.update(Msg::AppsLoaded((0..5).map(|i| apps::App { id: format!("a{i}"), name: format!("a{i}"), ..Default::default() }).collect()), at(0));
    m.update(Msg::OpenApps, at(0));
    let before = m.launcher.hits.clone();
    assert_eq!(before.len(), 5);
    m.update(Msg::Tick, at(16));
    assert_eq!(m.launcher.hits, before);
    m.update(Msg::AppsQuery("a1".into()), at(20));
    assert_eq!(m.launcher.hits.len(), 1);
}

#[test]
fn the_first_typed_character_focuses_the_search_field_once_it_exists() {
    let mut m = model();
    m.update(Msg::AppsLoaded(vec![apps::App { id: "a".into(), name: "htop".into(), ..Default::default() }]), at(0));
    m.update(Msg::OpenApps, at(0));
    settle(&mut m, 1000);
    let fx = m.update(Msg::Typed("h".into()), at(1000));
    assert!(!fx.contains(&Effect::Focus(Field::Search)));
    let fx = m.update(Msg::Tick, at(1016));
    assert!(fx.contains(&Effect::Focus(Field::Search)));
    let fx = m.update(Msg::Tick, at(1032));
    assert!(!fx.contains(&Effect::Focus(Field::Search)));
}

fn loaded(names: &[&str]) -> Model {
    let mut m = model();
    m.update(Msg::AppsLoaded(names.iter().map(|n| apps::App { id: n.to_lowercase(), name: (*n).into(), ..Default::default() }).collect()), at(0));
    m.update(Msg::OpenApps, at(0));
    m
}

fn entry(name: &str) -> uxivil_core::files::Entry {
    uxivil_core::files::Entry { name: name.into(), path: format!("/home/user/{name}").into(), kind: uxivil_core::files::kind_of(name, false), ..Default::default() }
}

fn with_files(names: &[&str], files: &[&str]) -> Model {
    let mut m = loaded(names);
    let recent: Vec<_> = files.iter().map(|f| entry(f)).collect();
    let gen = m.files.gen;
    m.update(Msg::Files(uxivil_core::files::Files { gen, recent, ..Default::default() }), at(0));
    m
}

#[test]
fn a_table_of_queries_decides_which_extra_rows_appear() {
    let cases: [(&str, bool, bool, bool); 12] = [
        ("2*(3+4)^2", true, false, false),
        ("1/0", false, false, false),
        ("2+2", true, false, false),
        (">htop", false, true, false),
        (">", false, false, false),
        (":settings", false, true, false),
        (":nowhere", false, false, false),
        ("/definitely/not/here", false, false, false),
        ("main.rs", false, false, true),
        ("rs", false, false, false),
        ("", false, false, false),
        ("firefox", false, false, false),
    ];
    for (query, answer, quick, files) in cases {
        let mut m = with_files(&["Firefox"], &["main.rs", "notes.md"]);
        m.update(Msg::AppsQuery(query.into()), at(0));
        assert_eq!(m.launcher.answer.is_some(), answer, "answer for {query:?}");
        assert_eq!(m.launcher.quick.is_some(), quick, "quick for {query:?}");
        assert_eq!(!m.launcher.files.is_empty(), files, "files for {query:?}");
        assert!(m.invariants().is_ok(), "{query:?}");
    }
}

#[test]
fn a_calculation_or_a_prefix_takes_the_grid_off_the_page() {
    let mut m = with_files(&["Files", "Firefox"], &["main.rs"]);
    m.update(Msg::AppsQuery("fi".into()), at(0));
    assert_eq!(m.hit_count(), 2);
    m.update(Msg::AppsQuery("2+2".into()), at(0));
    assert_eq!(m.hit_count(), 0, "an answer replaces the grid rather than sitting over an empty one");
    assert!(!m.presences.entering(Key::AppsEmpty), "the no-match line stays away while the answer is up");
    m.update(Msg::AppsQuery(">fi".into()), at(0));
    assert_eq!(m.hit_count(), 0);
    assert!(!m.presences.entering(Key::AppsEmpty));
    m.update(Msg::AppsQuery("zzz".into()), at(0));
    assert!(m.presences.entering(Key::AppsEmpty), "a plain query with no hits still says so");
}

#[test]
fn file_hits_need_three_characters_and_stop_at_three_rows() {
    let mut m = with_files(&["Firefox"], &["main.rs", "mainline.rs", "maintenance.rs", "maine.rs"]);
    m.update(Msg::AppsQuery("ma".into()), at(0));
    assert!(m.launcher.files.is_empty(), "two characters is not enough to list files");
    m.update(Msg::AppsQuery("mai".into()), at(0));
    assert_eq!(m.launcher.files.len(), FILE_HITS);
    assert_eq!(m.launcher.files[0].name, "main.rs", "the shortest prefix match leads");
}

#[test]
fn the_selection_walks_from_the_last_app_row_into_the_file_rows_and_back() {
    let mut m = with_files(&["Main", "Mainline"], &["main.rs", "mainline.rs"]);
    m.update(Msg::AppsQuery("main".into()), at(0));
    assert_eq!(m.hit_count(), 2);
    assert_eq!(m.launcher.files.len(), 2);
    assert_eq!(m.launcher_rows(), 4);
    assert_eq!(m.launcher.sel, 0);
    m.update(Msg::Move(Step::Down), at(0));
    assert_eq!(m.launcher_file_sel(), Some(0), "down from the only app row lands on the first file row");
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher_file_sel(), Some(1));
    m.update(Msg::Move(Step::Up), at(0));
    assert_eq!(m.launcher_file_sel(), Some(0), "up from a file row is the row drawn over it: \"when u click up it does not go up but to \"steam\"? bug.\" (2026-10-04)");
    m.update(Msg::Move(Step::Up), at(0));
    assert_eq!(m.launcher_file_sel(), None);
    assert_eq!(m.launcher.sel, 1, "and up from the first file row lands on the last app row");
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher_file_sel(), Some(0), "tab carries on into the file rows");
    assert!(m.invariants().is_ok());
}

#[test]
fn enter_hits_the_target_of_whichever_row_kind_is_up() {
    let mut m = with_files(&["Htop"], &["main.rs"]);

    m.update(Msg::AppsQuery("2*(3+4)^2".into()), at(0));
    let fx = m.update(Msg::Submit, at(0));
    assert_eq!(runs(&fx), vec![Action::Copy("98".into())], "enter copies the answer");
    assert!(!m.nav.is_open(), "and closes");

    let mut m = with_files(&["Htop"], &["main.rs"]);
    m.update(Msg::AppsQuery(">htop -d 5".into()), at(0));
    let fx = m.update(Msg::Submit, at(0));
    assert_eq!(runs(&fx), vec![Action::RunTerminal("htop -d 5".into())]);
    assert!(!m.nav.is_open());

    let mut m = with_files(&["Htop"], &["main.rs"]);
    m.update(Msg::AppsQuery(":settings".into()), at(0));
    m.update(Msg::Submit, at(0));
    assert!(m.nav.showing(Page::Settings), "a page prefix goes to that page");

    let mut m = with_files(&["Htop"], &["main.rs"]);
    m.update(Msg::AppsQuery("main".into()), at(0));
    m.update(Msg::Move(Step::Down), at(0));
    let fx = m.update(Msg::Submit, at(0));
    assert_eq!(runs(&fx), vec![Action::Open("/home/user/main.rs".into())], "a selected file row opens");

    let mut m = with_files(&["Htop"], &["main.rs"]);
    m.update(Msg::AppsQuery("htop".into()), at(0));
    let fx = m.update(Msg::Submit, at(0));
    assert!(matches!(runs(&fx).first(), Some(Action::Launch(app)) if app.id == "htop"), "an app row still launches");
}

#[test]
fn a_prefix_row_only_answers_its_own_prefix() {
    assert_eq!(quick_of(">htop", |_| true), Some(Quick::Run("htop".into())));
    assert_eq!(quick_of(":wifi", |_| true), Some(Quick::Open(Page::Wifi)));
    assert_eq!(quick_of(":settings", |_| true), Some(Quick::Open(Page::Settings)));
    assert_eq!(quick_of("/tmp", |_| true), Some(Quick::Dir("/tmp".into())));
    assert_eq!(quick_of("/tmp", |_| false), None, "a path that is not there is not offered");
    assert_eq!(quick_of(">", |_| true), None);
    assert_eq!(quick_of(":", |_| true), None);
    assert_eq!(quick_of("/", |_| true), None);
    assert_eq!(quick_of(":nowhere", |_| true), None);
    assert_eq!(quick_of("htop", |_| true), None);
    assert_eq!(quick_of("", |_| true), None);
}

#[test]
fn opening_the_launcher_asks_the_files_service_for_its_root_once() {
    let mut m = model();
    let fx = m.update(Msg::OpenApps, at(0));
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::FilesCd(_, None))), "the launcher needs recent files to search");
    let gen = m.files.gen;
    m.update(Msg::Files(uxivil_core::files::Files { gen, recent: vec![entry("main.rs")], ..Default::default() }), at(0));
    m.update(Msg::Escape, at(0));
    let fx = m.update(Msg::OpenApps, at(100));
    assert!(!runs(&fx).iter().any(|a| matches!(a, Action::FilesCd(_, None))), "and never scans again once it has them");
}

fn win(address: &str, class: &str, title: &str, workspace_id: i32, focused: bool) -> hyprland::Window {
    hyprland::Window { address: address.into(), class: class.into(), title: title.into(), workspace_id, focused, pid: 0 }
}

fn with_windows(names: &[&str], files: &[&str], windows: Vec<hyprland::Window>, active: i32) -> Model {
    let mut m = with_files(names, files);
    let workspaces = (1..=3).map(|id| hyprland::Workspace { id, name: id.to_string(), windows: 1 }).collect();
    m.update(Msg::Ws(hyprland::State { workspaces, active, title: String::new(), windows }), at(0));
    m
}

fn sample() -> Vec<hyprland::Window> {
    vec![
        win("0x1", "firefox", "Bugzilla - Mozilla Firefox", 2, false),
        win("0x2", "firefox", "uxivil - Mozilla Firefox", 1, false),
        win("0x3", "foot", "firewall notes", 3, false),
        win("0x4", "foot", "fire drill", 1, false),
        win("0x5", "steam", "Firestorm", 2, true),
    ]
}

#[test]
fn window_rows_need_two_characters_stop_at_three_and_stay_away_from_prefixes() {
    let cases: [(&str, usize); 6] = [("", 0), ("f", 0), ("fire", WINDOW_HITS), ("2+2", 0), (">fire", 0), (":settings", 0)];
    for (query, rows) in cases {
        let mut m = with_windows(&["Firefox"], &["main.rs"], sample(), 1);
        m.update(Msg::AppsQuery(query.into()), at(0));
        assert_eq!(m.launcher.windows.len(), rows, "window rows for {query:?}");
        assert!(m.invariants().is_ok(), "{query:?}");
    }
}

#[test]
fn the_focused_window_is_offered_too_and_the_current_workspace_wins_a_tie() {
    let mut m = with_windows(&["Firefox"], &[], sample(), 1);
    m.update(Msg::AppsQuery("firestorm".into()), at(0));
    assert!(m.launcher.windows.iter().any(|w| w.address == "0x5"), "the window in focus is found like any open window");

    let tied = vec![win("0xa", "foot", "fire", 3, false), win("0xb", "foot", "fire", 1, false)];
    let mut m = with_windows(&["Firefox"], &[], tied, 1);
    m.update(Msg::AppsQuery("fire".into()), at(0));
    assert_eq!(m.launcher.windows[0].address, "0xb", "of two equal scores the one on this workspace is listed first");
    assert_eq!(m.launcher.windows[0].workspace_id, 1);
}

#[test]
fn the_selection_starts_on_the_window_rows_and_walks_through_the_apps_into_the_file_rows() {
    let windows = vec![win("0xa", "foot", "main window", 2, false), win("0xb", "foot", "main log", 1, false)];
    let mut m = with_windows(&["Main"], &["main.rs", "mainline.rs"], windows, 1);
    m.update(Msg::AppsQuery("main".into()), at(0));
    assert_eq!(m.hit_count(), 1);
    assert_eq!(m.launcher.windows.len(), 2);
    assert_eq!(m.launcher.files.len(), 2);
    assert_eq!(m.launcher_rows(), 5);

    assert_eq!(m.launcher_window_sel(), Some(0), "the open windows are the top of the search");
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher_window_sel(), Some(1));
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher_app_sel(), Some(0), "past the last window row the apps begin");
    m.update(Msg::Move(Step::Down), at(0));
    assert_eq!(m.launcher_app_sel(), None, "down from the app row lands on the first file row");
    assert_eq!(m.launcher_file_sel(), Some(0));
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher_file_sel(), Some(1));
    m.update(Msg::Move(Step::Next), at(0));
    assert_eq!(m.launcher_window_sel(), Some(0), "and the walk wraps back to the windows");
    m.update(Msg::Move(Step::Prev), at(0));
    assert_eq!(m.launcher_file_sel(), Some(1), "back up from the top lands on the last file row");
    assert!(m.invariants().is_ok());
}

#[test]
fn enter_on_a_window_row_focuses_that_window_and_closes_the_launcher() {
    let windows = vec![win("0xa", "foot", "main log", 1, false)];
    let mut m = with_windows(&["Main"], &["main.rs"], windows, 1);
    m.update(Msg::AppsQuery("main".into()), at(0));
    assert_eq!(m.launcher_window_sel(), Some(0), "the window is the top row");
    let fx = m.update(Msg::Submit, at(0));
    assert_eq!(runs(&fx), vec![Action::FocusWindow("0xa".into())]);
    assert!(!m.nav.is_open(), "switching to a window closes the launcher");

    let mut m = with_windows(&["Main"], &["main.rs"], vec![win("0xa", "foot", "main log", 1, false)], 1);
    m.update(Msg::AppsQuery("main".into()), at(0));
    let fx = m.update(Msg::WindowFocus("0xa".into()), at(0));
    assert_eq!(runs(&fx), vec![Action::FocusWindow("0xa".into())], "a tap on the row does the same");
    assert!(!m.nav.is_open());
}

#[test]
fn opening_the_launcher_asks_hyprland_for_its_windows() {
    let mut m = model();
    let fx = m.update(Msg::OpenApps, at(0));
    assert!(runs(&fx).contains(&Action::ScanWindows), "the launcher kicks a client scan when it opens");
}

#[test]
fn an_empty_query_keeps_the_recent_strip_and_offers_no_windows() {
    let mut m = with_windows(&["Firefox"], &["main.rs"], sample(), 1);
    m.update(Msg::AppsQuery("fire".into()), at(0));
    assert!(!m.launcher.windows.is_empty());
    m.update(Msg::AppsQuery(String::new()), at(0));
    assert!(m.launcher.windows.is_empty(), "with nothing typed the strip stands alone");
    assert_eq!(m.launcher_rows(), m.hit_count());
    assert!(!m.presences.entering(Key::AppsWindows));
    assert!(m.invariants().is_ok());
}

#[test]
fn a_window_that_stops_matching_leaves_over_ticks_and_is_forgotten_at_k_zero() {
    let windows = vec![win("0x1", "foot", "Quokka Terminal", 1, false), win("0x2", "foot", "Wombat Terminal", 1, false)];
    let mut m = with_windows(&["Zzz"], &[], windows, 1);
    m.update(Msg::AppsQuery("terminal".into()), at(0));
    settle(&mut m, 1000);
    assert_eq!(m.launcher.windows.len(), 2);
    let key = window_key("0x2");
    assert_eq!(m.presences.k(key), 1.0);

    m.update(Msg::AppsQuery("quokka".into()), at(1000));
    assert_eq!(m.launcher.windows.len(), 1, "only Quokka Terminal still matches");
    assert!(m.presences.k(key) > 0.0, "the dropped window row is still drawn while it leaves");
    assert!(!m.presences.entering(key), "it is leaving, not arriving");
    assert!(m.launcher.windows_seen.iter().any(|w| w.address == "0x2"), "the seen list still holds the leaving row's data");

    settle(&mut m, 2000);
    assert_eq!(m.presences.k(key), 0.0);
    assert!(!m.presences.shown(key), "the leaving row is forgotten once it settles");
    assert!(m.launcher.windows_seen.iter().all(|w| w.address != "0x2"), "the seen list drops it once it is gone");
    assert!(m.invariants().is_ok());
}

#[test]
fn a_window_that_starts_matching_arrives() {
    let windows = vec![win("0x1", "foot", "Quokka Terminal", 1, false), win("0x2", "foot", "Wombat Terminal", 1, false)];
    let mut m = with_windows(&["Zzz"], &[], windows, 1);
    m.update(Msg::Start, at(0));
    m.update(Msg::AppsQuery("quokka".into()), at(0));
    settle(&mut m, 1000);
    assert_eq!(m.launcher.windows.len(), 1);
    let key = window_key("0x2");
    assert_eq!(m.presences.k(key), 0.0, "the not-yet-matching window has no presence at all");

    m.update(Msg::AppsQuery("terminal".into()), at(1000));
    assert_eq!(m.launcher.windows.len(), 2, "widening the query brings the second window back");
    assert!(m.presences.entering(key), "the newly matching row is arriving");
    assert!(m.presences.k(key) < 1.0, "it fades in rather than snapping straight to shown");

    settle(&mut m, 2000);
    assert_eq!(m.presences.k(key), 1.0);
    assert!(m.invariants().is_ok());
}

#[test]
fn a_query_change_mid_leave_reverses_the_window_row_without_restarting() {
    let windows = vec![win("0x1", "foot", "Quokka Terminal", 1, false), win("0x2", "foot", "Wombat Terminal", 1, false)];
    let mut m = with_windows(&["Zzz"], &[], windows, 1);
    m.update(Msg::Start, at(0));
    m.update(Msg::AppsQuery("terminal".into()), at(0));
    settle(&mut m, 1000);
    let key = window_key("0x2");
    assert_eq!(m.presences.k(key), 1.0);

    m.update(Msg::AppsQuery("quokka".into()), at(1000));
    for i in 1..=3 {
        m.update(Msg::Tick, at(1000 + i * 16));
    }
    let mid = m.presences.k(key);
    assert!(mid > 0.0 && mid < 1.0, "a few frames into the leave the row sits mid-fade: {mid}");

    m.update(Msg::AppsQuery("terminal".into()), at(1048));
    assert_eq!(m.presences.k(key), mid, "the row does not restart when the query brings it back");
    assert!(m.presences.entering(key));

    settle(&mut m, 2000);
    assert_eq!(m.presences.k(key), 1.0);
    assert!(m.invariants().is_ok());
}

#[test]
fn pressing_down_while_a_window_row_is_leaving_still_selects_only_the_current_rows() {
    let windows = vec![win("0x1", "foot", "Quokka Terminal", 1, false), win("0x2", "foot", "Wombat Terminal", 1, false)];
    let mut m = with_windows(&["Zzz"], &[], windows, 1);
    m.update(Msg::AppsQuery("terminal".into()), at(0));
    settle(&mut m, 1000);
    assert_eq!(m.hit_count(), 0);
    assert_eq!(m.launcher.windows.len(), 2);

    m.update(Msg::AppsQuery("quokka".into()), at(1000));
    assert_eq!(m.launcher.windows.len(), 1, "only Quokka Terminal still matches");
    assert!(m.presences.k(window_key("0x2")) > 0.0, "Wombat's row is still drawn while it leaves");
    assert_eq!(m.launcher.windows_seen.len(), 2, "the leaving row is still in the seen list");

    assert_eq!(m.launcher_rows(), 1, "only the current row counts, not the one still fading out");
    assert_eq!(m.launcher_window_sel(), Some(0), "the reset selection points at the one current window");

    m.update(Msg::Move(Step::Next), at(1000));
    assert_eq!(m.launcher_window_sel(), Some(0), "with a single current row, moving down wraps back onto it, never onto the leaving one");
    assert_eq!(m.launcher.sel, 0);
    assert!(m.invariants().is_ok());
}

#[test]
fn the_grid_holds_its_last_cells_while_it_fades_and_empties_once_it_is_gone() {
    let mut m = loaded(&["Firefox", "Files", "Foot"]);
    settle(&mut m, 1000);
    let before: Vec<String> = m.app_cells().iter().map(|a| a.name.clone()).collect();
    assert_eq!(before.len(), 3);

    m.update(Msg::AppsQuery("zzzz".into()), at(1000));
    assert_eq!(m.hit_count(), 0, "the query matches nothing");
    assert!(m.presences.k(Key::AppsGrid) > 0.0, "the grid is still leaving");
    let during: Vec<String> = m.app_cells().iter().map(|a| a.name.clone()).collect();
    assert_eq!(during, before, "the grid keeps drawing the last hits while it fades");

    m.update(Msg::Tick, at(1070));
    assert!(m.presences.k(Key::AppsGrid) > 0.0 && m.presences.k(Key::AppsGrid) < 1.0);
    assert_eq!(m.cell_count(), 3, "half way out the cells are still there");

    settle(&mut m, 1500);
    assert_eq!(m.presences.k(Key::AppsGrid), 0.0);
    assert_eq!(m.cell_count(), 0, "once the grid is gone it forgets the cells");
    assert!(m.invariants().is_ok());
}

#[test]
fn a_query_that_finds_apps_again_refills_the_grid() {
    let mut m = loaded(&["Firefox", "Files", "Foot"]);
    settle(&mut m, 1000);
    m.update(Msg::AppsQuery("zzzz".into()), at(1000));
    settle(&mut m, 1500);
    assert_eq!(m.cell_count(), 0);
    m.update(Msg::AppsQuery("fire".into()), at(2000));
    assert_eq!(m.cell_count(), 1);
    assert_eq!(m.app_cells()[0].name, "Firefox");
}

#[test]
fn an_answer_leaves_the_grid_fading_under_it_rather_than_cutting() {
    let mut m = loaded(&["Firefox", "Files", "Foot"]);
    settle(&mut m, 1000);
    m.update(Msg::AppsQuery("2+2".into()), at(1000));
    assert_eq!(m.hit_count(), 0);
    assert_eq!(m.cell_count(), 3, "the calculator answer does not cut the grid away");
    settle(&mut m, 1500);
    assert_eq!(m.cell_count(), 0);
}

#[test]
fn a_query_that_drops_one_app_fades_it_out_while_the_rest_chase_their_new_slots() {
    let mut m = loaded(&["Alpha", "Mango", "Nginx"]);
    settle(&mut m, 1000);
    let names: Vec<String> = m.animated_cells().iter().map(|c| c.app.name.clone()).collect();
    assert_eq!(names, ["Alpha", "Mango", "Nginx"]);

    m.update(Msg::AppsQuery("n".into()), at(1000));
    let cells = m.animated_cells();
    let gone = cells.iter().find(|c| c.app.name == "Alpha").expect("the dropped app is still drawn");
    assert_eq!(gone.slot, None, "the dropped app holds its old place while it goes");
    assert!(!m.presences.entering(cell_key(&gone.app.id)) && m.presences.k(cell_key(&gone.app.id)) > 0.0, "the dropped app is leaving, not cut");
    assert_eq!((gone.x, gone.y), (0.0, 0.0), "it keeps the slot it was in");

    for (name, slot, was) in [("Nginx", 0, 2.0), ("Mango", 1, 1.0)] {
        let c = cells.iter().find(|c| c.app.name == name).unwrap();
        assert_eq!(c.slot, Some(slot), "{name} is packed into its new slot");
        assert_eq!((c.x, c.y), (was, 0.0), "{name} starts the frame where it was drawn");
        assert!(m.presences.entering(cell_key(&c.app.id)), "a kept cell never leaves");
    }
    assert!(m.launcher.cells.moving(), "the kept cells chase their new slots");

    m.update(Msg::Tick, at(1040));
    let half = m.animated_cells();
    let nginx = half.iter().find(|c| c.app.name == "Nginx").unwrap();
    assert!(nginx.x > 0.0 && nginx.x < 2.0, "half way over it is between the two slots: {}", nginx.x);

    settle(&mut m, 2000);
    let at_rest = m.animated_cells();
    assert_eq!(at_rest.len(), 2, "the leaver is forgotten once it has gone");
    assert_eq!(at_rest.iter().map(|c| (c.x, c.y)).collect::<Vec<_>>(), [(0.0, 0.0), (1.0, 0.0)]);
    assert!(!m.launcher.cells.moving());
    assert!(m.invariants().is_ok());
}

#[test]
fn the_recent_strip_comes_back_with_no_cell_stuck_leaving() {
    let mut m = loaded(&["Alpha", "Mango", "Nginx"]);
    settle(&mut m, 1000);
    m.update(Msg::AppsQuery("n".into()), at(1000));
    settle(&mut m, 1600);
    assert_eq!(m.animated_cells().len(), 2);

    m.update(Msg::AppsQuery(String::new()), at(2600));
    settle(&mut m, 3400);
    let cells = m.animated_cells();
    assert_eq!(cells.len(), 3, "the recent strip is whole again");
    assert!(cells.iter().all(|c| c.slot.is_some() && c.k == 1.0), "nothing is left fading behind the strip");
    assert_eq!(m.presences.count(|k| matches!(k, Key::AppCell(_))), 3);
    assert!(!m.launcher.cells.moving());
}

#[test]
fn the_animated_cells_never_outnumber_one_page_and_its_leavers() {
    let names: Vec<String> = (0..APPS_PER_PAGE * 3).map(|i| format!("app{i:02}")).collect();
    let mut m = loaded(&names.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    settle(&mut m, 1000);
    let counted = |m: &Model| m.presences.count(|k| matches!(k, Key::AppCell(_)));
    assert_eq!(m.animated_cells().len(), APPS_PER_PAGE, "only the visible page animates");
    assert_eq!(counted(&m), APPS_PER_PAGE);

    m.update(Msg::AppsQuery("app1".into()), at(1000));
    let leavers = m.animated_cells().iter().filter(|c| c.slot.is_none()).count();
    assert!(counted(&m) <= APPS_PER_PAGE + leavers, "{} presences for {leavers} leavers", counted(&m));

    m.update(Msg::AppsQuery(String::new()), at(2000));
    settle(&mut m, 3000);
    assert_eq!(counted(&m), APPS_PER_PAGE);

    m.update(Msg::AppsGoto(1), at(3000));
    settle(&mut m, 4000);
    let cells = m.animated_cells();
    assert_eq!(cells.len(), APPS_PER_PAGE, "the next page brings its own cells and no leftovers");
    assert!(cells.iter().all(|c| c.slot.is_some() && c.k == 1.0), "paging hands its own transition the fade");
    assert_eq!(counted(&m), APPS_PER_PAGE);
}

#[test]
fn the_grid_height_follows_a_shrinking_query_a_row_presence_at_a_time_and_lands_exactly_on_the_new_row_count() {
    let mut m = loaded(&["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]);
    settle(&mut m, 1000);
    assert_eq!(m.app_grid_h(), 2.0, "six apps in four columns rest at two rows");

    m.update(Msg::AppsQuery("alpha".into()), at(1000));
    assert_eq!(m.app_grid_rows(), 1, "one hit rests at one row");
    assert_eq!(m.app_grid_h(), 2.0, "the row does not snap on the tick the query changes");

    let mut prev = m.app_grid_h();
    for i in 1..=60 {
        m.update(Msg::Tick, at(1000 + i * 16));
        let now = m.app_grid_h();
        assert!(now <= prev + 1e-6, "grid_h must fall monotonically toward the new row count, was {prev} now {now}");
        prev = now;
    }
    assert_eq!(m.app_grid_h(), 1.0, "it lands exactly on the resting row count");
}

#[test]
fn a_second_keystroke_before_settling_reverses_the_row_from_where_it_is_instead_of_restarting() {
    let mut m = loaded(&["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]);
    settle(&mut m, 1000);

    m.update(Msg::AppsQuery("alpha".into()), at(1000));
    for i in 1..=3 {
        m.update(Msg::Tick, at(1000 + i * 16));
    }
    let mid = m.app_grid_h();
    assert!(mid < 2.0 && mid > 1.0, "a few frames into the shrink, grid_h sits between the two row counts: {mid}");

    m.update(Msg::AppsQuery(String::new()), at(1048));
    assert_eq!(m.app_grid_h(), mid, "the row does not restart when the target reverses");

    let mut prev = mid;
    for i in 1..=60 {
        m.update(Msg::Tick, at(1048 + i * 16));
        let now = m.app_grid_h();
        assert!(now >= prev - 1e-6, "grid_h must rise monotonically back toward six apps' rows, was {prev} now {now}");
        prev = now;
    }
    assert_eq!(m.app_grid_h(), 2.0, "it lands exactly back on the resting row count");
}

#[test]
fn clearing_a_settled_search_grows_the_grid_back_monotonically() {
    let mut m = loaded(&["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]);
    settle(&mut m, 1000);
    m.update(Msg::AppsQuery("alpha".into()), at(1000));
    settle(&mut m, 2000);
    assert_eq!(m.app_grid_h(), 1.0);

    m.update(Msg::AppsQuery(String::new()), at(2000));
    let mut prev = m.app_grid_h();
    for i in 1..=60 {
        m.update(Msg::Tick, at(2000 + i * 16));
        let now = m.app_grid_h();
        assert!(now >= prev - 1e-6, "grid_h must rise monotonically, was {prev} now {now}");
        prev = now;
    }
    assert_eq!(m.app_grid_h(), 2.0);
}

#[test]
fn the_search_row_arrives_on_the_same_curve_as_the_grid_row_it_replaces() {
    let mut m = loaded(&["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]);
    m.update(Msg::Start, at(0));
    settle(&mut m, 1000);
    m.update(Msg::AppsQuery("alpha".into()), at(1000));
    let mut moved = false;
    for i in 1..=20 {
        m.update(Msg::Tick, at(1000 + i * 16));
        let search = m.presences.k(Key::Search);
        let row = m.presences.k(Key::AppsRow(1));
        moved |= search > 0.0 && search < 1.0;
        assert!((search + row - 1.0).abs() < 1e-5, "at tick {i} the arriving search row and the leaving grid row fill one whole between them: {search} + {row}");
    }
    assert!(moved, "the hand-over must have been caught in flight");
}

#[test]
fn a_grid_that_comes_back_arrives_whole_under_its_own_presence() {
    let mut m = loaded(&["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]);
    settle(&mut m, 1000);
    m.update(Msg::AppsQuery("zzzz".into()), at(1000));
    settle(&mut m, 2000);
    assert_eq!(m.app_grid_h(), 0.0, "a gone grid has no rows");
    m.update(Msg::AppsQuery(String::new()), at(2000));
    assert_eq!(m.app_grid_h(), 2.0, "the rows are whole the moment the grid starts arriving, only the grid presence grows");
    assert!(m.presences.k(Key::AppsGrid) < 1.0);
}

#[test]
fn the_selection_stays_on_the_row_it_was_on_when_late_results_arrive_beside_it() {
    let mut m = with_files(&["Main", "Mainline"], &["main.rs", "mainline.rs"]);
    m.update(Msg::AppsQuery("main".into()), at(0));
    m.update(Msg::Move(Step::Down), at(0));
    let picked = m.launcher_file_sel().and_then(|i| m.launcher.files.get(i)).map(|e| e.path.clone()).expect("a file row is up");

    let mut st = m.ws.clone();
    st.windows.push(uxivil_core::hyprland::Window { address: "0x1".into(), title: "main.rs — editor".into(), class: "Editor".into(), workspace_id: m.ws.active, focused: false, pid: 1 });
    m.update(Msg::Ws(st), at(10));
    assert_eq!(m.launcher_window_sel(), None, "a window arriving late never steals the selection");
    assert_eq!(m.launcher_file_sel().and_then(|i| m.launcher.files.get(i)).map(|e| e.path.clone()), Some(picked.clone()), "the selection stays on the row it was on, wherever that row moved to");

    m.update(Msg::AppsLoaded(["Mainline", "Main", "Mainframe"].iter().map(|n| apps::App { id: n.to_lowercase(), name: (*n).into(), ..Default::default() }).collect()), at(20));
    assert_eq!(m.launcher_file_sel().and_then(|i| m.launcher.files.get(i)).map(|e| e.path.clone()), Some(picked), "and a reloaded app list does not move it either");

    m.update(Msg::Move(Step::Up), at(30));
    let app = m.launcher_app_sel().and_then(|i| m.app_hits().get(i).map(|a| a.id.clone())).expect("an app row is up");
    let mut st = m.ws.clone();
    st.windows.clear();
    m.update(Msg::Ws(st), at(40));
    assert_eq!(m.launcher_app_sel().and_then(|i| m.app_hits().get(i).map(|a| a.id.clone())), Some(app), "and the same holds when rows leave");
    assert!(m.invariants().is_ok());
}

#[test]
fn searching_an_open_app_puts_its_window_first_even_the_one_in_focus_and_enter_goes_there() {
    let windows = vec![
        win("0xc", "com.anthropic.Claude", "Claude", 1, true),
        win("0xd", "firefox", "• Discord | #gaming | Example Server — Mozilla Firefox", 1, false),
    ];
    let mut m = with_windows(&["Claude"], &[], windows, 1);
    m.update(Msg::AppsQuery("claude".into()), at(0));
    assert_eq!(m.launcher.windows.iter().map(|w| w.address.as_str()).collect::<Vec<_>>(), vec!["0xc"], "the open Claude window is found, and a title that only scatters the letters is not");
    assert_eq!(m.launcher_window_sel(), Some(0), "it is the top of the search");
    assert_eq!(m.hit_count(), 1, "the app is still there to start another");
    let fx = m.update(Msg::Submit, at(0));
    assert_eq!(runs(&fx), vec![Action::FocusWindow("0xc".into())], "enter goes to the open window");
    assert!(m.invariants().is_ok());
}

#[test]
fn up_and_down_move_one_row_in_the_window_and_file_rows_and_one_grid_row_among_the_apps() {
    let windows = vec![win("0xa", "foot", "main window", 2, false), win("0xb", "foot", "main log", 1, false)];
    let mut m = with_windows(&["Main"], &["main.rs", "mainline.rs"], windows, 1);
    m.update(Msg::AppsQuery("main".into()), at(0));
    let at_row = |m: &Model| (m.launcher_window_sel(), m.launcher_app_sel(), m.launcher_file_sel());
    let walk = [(Some(0), None, None), (Some(1), None, None), (None, Some(0), None), (None, None, Some(0)), (None, None, Some(1))];
    assert_eq!(at_row(&m), walk[0]);
    for want in &walk[1..] {
        m.update(Msg::Move(Step::Down), at(0));
        assert_eq!(at_row(&m), *want, "down goes to the row drawn under it");
    }
    for want in walk[..walk.len() - 1].iter().rev() {
        m.update(Msg::Move(Step::Up), at(0));
        assert_eq!(at_row(&m), *want, "up goes to the row drawn over it");
    }

    let names: Vec<String> = (0..APPS_COLS + 1).map(|i| format!("Main {i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut m = with_windows(&names, &["main.rs"], vec![], 1);
    m.update(Msg::AppsQuery("main".into()), at(0));
    assert_eq!(m.launcher_app_sel(), Some(0));
    m.update(Msg::Move(Step::Down), at(0));
    assert_eq!(m.launcher_app_sel(), Some(APPS_COLS), "among the apps down is a row of the grid");
    m.update(Msg::Move(Step::Down), at(0));
    assert_eq!(m.launcher_file_sel(), Some(0), "and past the last grid row the file rows begin");
    m.update(Msg::Move(Step::Up), at(0));
    assert_eq!(m.launcher_app_sel(), Some(APPS_COLS), "up from the first file row is the grid's last cell");
    assert!(m.invariants().is_ok());
}

#[test]
fn every_row_but_an_app_is_found_by_its_name_not_by_letters_scattered_through_it() {
    let windows = vec![win("0xe", "mpv", "last_petal.mp3 - mpv", 1, false), win("0xf", "steam", "Steam", 1, false)];
    let mut m = with_windows(&["Steam"], &["last_petal.mp3", "last_petal_v2.mp3", "steam_screenshot.png"], windows, 1);
    m.update(Msg::AppsQuery("steam".into()), at(0));
    let names: Vec<&str> = m.launcher.files.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["steam_screenshot.png"], "s-t-e-a-m picked out of last_petal.mp3 is not a file match");
    let windows: Vec<&str> = m.launcher.windows.iter().map(|w| w.address.as_str()).collect();
    assert_eq!(windows, vec!["0xf"], "nor a window match");
    m.update(Msg::AppsQuery("petal".into()), at(0));
    assert_eq!(m.launcher.files.len(), 2, "a word inside the name is");
    m.update(Msg::AppsQuery("last_pe".into()), at(0));
    assert_eq!(m.launcher.files.len(), 2, "and so is the start of it");
}
