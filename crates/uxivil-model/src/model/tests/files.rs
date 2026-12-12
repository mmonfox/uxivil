use super::support::*;
use super::super::*;

use std::path::PathBuf;
use uxivil_core::files as fs;

fn entry(name: &str, dir: bool) -> fs::Entry {
    let path = PathBuf::from("/home/user").join(name);
    fs::Entry { hidden: name.starts_with('.'), kind: fs::kind_of(name, dir), size: 10, name: name.to_string(), path, dir, thumb: None, at: 0 }
}

fn opened() -> Model {
    let mut m = model();
    m.update(Msg::Go(Page::Files), at(0));
    m
}

fn sample(m: &mut Model, entries: Vec<fs::Entry>) {
    let gen = m.files.view.target();
    m.update(Msg::Files(fs::Files { gen, dir: m.files.here().cloned(), entries, ..Default::default() }), at(0));
}

fn root_sample(m: &mut Model) {
    let gen = m.files.view.target();
    m.update(
        Msg::Files(fs::Files {
            gen,
            dir: None,
            recent: vec![entry("paper.pdf", false)],
            downloads: vec![entry("shot.png", false)],
            places: vec![entry("Downloads", true), entry("Music", true)],
            ..Default::default()
        }),
        at(0),
    );
}

fn inside(entries: Vec<fs::Entry>) -> Model {
    let mut m = opened();
    m.update(Msg::FilesEnter(PathBuf::from("/home/user")), at(0));
    sample(&mut m, entries);
    settle(&mut m, 1000);
    m
}

#[test]
fn opening_the_page_asks_for_the_root_view_and_shows_its_three_sections() {
    let mut m = model();
    let fx = m.update(Msg::Go(Page::Files), at(0));
    assert_eq!(runs(&fx), vec![Action::FilesCd(m.files.view.target(), None)], "the page asks the file service for the root view");
    assert!(m.files.at_root());
    root_sample(&mut m);
    let labels: Vec<&str> = m.files_sections().iter().map(|(l, _)| *l).collect();
    assert_eq!(labels, vec!["Recent", "Downloads", "Places"]);
    assert_eq!(m.files_rows().len(), 4);
    assert_eq!(m.files_crumbs(), vec![("Files".to_string(), 0)]);
}

#[test]
fn entering_a_directory_stacks_it_and_back_returns_to_the_parent_before_leaving_the_page() {
    let mut m = opened();
    root_sample(&mut m);
    let fx = m.update(Msg::FilesEnter(PathBuf::from("/home/user/Downloads")), at(0));
    assert_eq!(m.files.here(), Some(&PathBuf::from("/home/user/Downloads")));
    assert_eq!(runs(&fx), vec![Action::FilesCd(m.files.view.target(), Some(PathBuf::from("/home/user/Downloads")))]);
    assert_eq!(m.files.direction(), 1.0, "going deeper travels forward");
    assert_eq!(m.files_crumbs(), vec![("Files".to_string(), 0), ("Downloads".to_string(), 1)]);

    m.update(Msg::FilesEnter(PathBuf::from("/home/user/Downloads/pics")), at(0));
    assert_eq!(m.files.stack.len(), 2);

    m.update(Msg::Back, at(0));
    assert_eq!(m.files.here(), Some(&PathBuf::from("/home/user/Downloads")), "back climbs to the parent, not to the previous page");
    assert_eq!(m.files.direction(), -1.0);
    assert!(m.nav.showing(Page::Files));

    m.update(Msg::Back, at(0));
    assert!(m.files.at_root());
    assert!(m.nav.showing(Page::Files), "the root of the page is still the page");

    m.update(Msg::Back, at(0));
    assert!(!m.nav.showing(Page::Files), "only at the root does back leave the page");
}

#[test]
fn a_breadcrumb_climbs_to_the_crumb_it_names() {
    let mut m = opened();
    let home = fs::home();
    for dir in [home.clone(), home.join("a"), home.join("a/b")] {
        m.update(Msg::FilesEnter(dir), at(0));
    }
    assert_eq!(m.files_crumbs().iter().map(|(l, _)| l.clone()).collect::<Vec<String>>(), vec!["Files", "~", "a", "b"], "the home directory reads as a tilde");
    m.update(Msg::FilesCrumb(1), at(0));
    assert_eq!(m.files.here(), Some(&home));
    m.update(Msg::FilesCrumb(1), at(0));
    assert_eq!(m.files.here(), Some(&home), "the crumb you are already on does nothing");
    m.update(Msg::FilesCrumb(0), at(0));
    assert!(m.files.at_root());
}

#[test]
fn the_query_filters_the_listing_and_only_a_dot_reveals_hidden_entries() {
    let mut m = opened();
    m.update(Msg::FilesEnter(PathBuf::from("/home/user")), at(0));
    sample(&mut m, vec![entry("Downloads", true), entry("notes.md", false), entry("photo.png", false), entry(".bashrc", false)]);
    let names = |m: &Model| m.files_rows().iter().map(|e| e.name.clone()).collect::<Vec<String>>();
    assert_eq!(names(&m), vec!["Downloads", "notes.md", "photo.png"], "hidden entries stay out of the way");

    m.update(Msg::FilesQuery("pho".into()), at(0));
    assert_eq!(names(&m), vec!["photo.png"]);

    m.update(Msg::FilesQuery("zzz".into()), at(0));
    assert!(m.files_rows().is_empty());
    assert!(m.files_empty());

    m.update(Msg::FilesQuery(".bash".into()), at(0));
    assert_eq!(names(&m), vec![".bashrc"], "a query that starts with a dot asks for hidden entries");

    m.update(Msg::FilesQuery(String::new()), at(0));
    assert_eq!(names(&m).len(), 3);
}

#[test]
fn opening_the_page_asks_to_focus_the_search_field() {
    let mut m = model();
    let fx = m.update(Msg::Go(Page::Files), at(0));
    assert!(fx.contains(&Effect::Focus(Field::Files)));
}

#[test]
fn typing_reveals_the_search_field_and_focuses_it_once_it_exists() {
    let mut m = opened();
    settle(&mut m, 1000);
    let fx = m.update(Msg::Typed("f".into()), at(1000));
    assert_eq!(m.files.query, "f", "the global typed-character catcher starts the query");
    assert!(!fx.contains(&Effect::Focus(Field::Files)), "the field is not drawn on the same frame yet");
    let fx = m.update(Msg::Tick, at(1016));
    assert!(fx.contains(&Effect::Focus(Field::Files)), "the field takes the keys once it is drawn");
}

#[test]
fn the_search_presence_follows_the_query() {
    let mut m = opened();
    assert_eq!(m.presences.k(Key::FilesSearch), 0.0, "no query, no field");
    m.update(Msg::FilesQuery("f".into()), at(0));
    settle(&mut m, 1000);
    assert!(m.presences.k(Key::FilesSearch) > 0.0, "a query shows the field");
    m.update(Msg::FilesQuery(String::new()), at(1000));
    settle(&mut m, 2000);
    assert_eq!(m.presences.k(Key::FilesSearch), 0.0, "clearing the query hides it again");
}

#[test]
fn navigating_clears_the_query() {
    let mut m = opened();
    m.update(Msg::FilesQuery("doc".into()), at(0));
    assert_eq!(m.files.query, "doc");
    m.update(Msg::FilesEnter(PathBuf::from("/home/user/a")), at(0));
    assert_eq!(m.files.query, "", "a new listing starts without a search");
}

#[test]
fn escape_clears_a_non_empty_query_before_leaving_the_folder() {
    let mut m = opened();
    m.update(Msg::FilesEnter(PathBuf::from("/home/user/a")), at(0));
    m.update(Msg::FilesQuery("doc".into()), at(0));
    m.update(Msg::Escape, at(0));
    assert_eq!(m.files.query, "", "escape clears the query first");
    assert_eq!(m.files.here(), Some(&PathBuf::from("/home/user/a")), "and does not yet leave the folder");
    m.update(Msg::Escape, at(0));
    assert!(m.files.at_root(), "a second escape leaves the folder");
}

#[test]
fn clicking_a_file_selects_it_and_clicking_it_again_clears_the_selection() {
    let mut m = opened();
    let path = PathBuf::from("/home/user/paper.pdf");
    m.update(Msg::FilesSelect(path.clone()), at(0));
    assert_eq!(m.files.selected, Some(path.clone()));
    m.update(Msg::FilesSelect(path.clone()), at(0));
    assert_eq!(m.files.selected, None, "selecting the same file again clears it");
}

#[test]
fn selecting_another_file_replaces_the_current_choices() {
    let mut m = opened();
    let a = PathBuf::from("/home/user/a.pdf");
    let b = PathBuf::from("/home/user/b.pdf");
    m.update(Msg::FilesSelect(a), at(0));
    m.update(Msg::FilesSelect(b.clone()), at(0));
    assert_eq!(m.files.selected, Some(b));
}

#[test]
fn escape_clears_the_choices_before_anything_else() {
    let mut m = opened();
    let path = PathBuf::from("/home/user/paper.pdf");
    m.update(Msg::FilesSelect(path), at(0));
    m.update(Msg::Escape, at(0));
    assert_eq!(m.files.selected, None);
    assert!(m.nav.showing(Page::Files), "escape only closed the choices, not the page");
}

#[test]
fn a_folder_change_clears_the_selection() {
    let mut m = opened();
    let path = PathBuf::from("/home/user/paper.pdf");
    m.update(Msg::FilesSelect(path), at(0));
    m.update(Msg::FilesEnter(PathBuf::from("/home/user/a")), at(0));
    assert_eq!(m.files.selected, None);
}

#[test]
fn leaving_the_page_clears_the_selection() {
    let mut m = opened();
    let path = PathBuf::from("/home/user/paper.pdf");
    m.update(Msg::FilesSelect(path), at(0));
    m.update(Msg::Back, at(0));
    assert_eq!(m.files.selected, None);
}

#[test]
fn every_choice_clears_the_selection_once_it_fires() {
    let path = PathBuf::from("/home/user/paper.pdf");

    let mut m = opened();
    m.update(Msg::FilesSelect(path.clone()), at(0));
    m.update(Msg::FilesOpen(path.clone()), at(0));
    assert_eq!(m.files.selected, None);

    let mut m = opened();
    m.update(Msg::FilesSelect(path.clone()), at(0));
    m.update(Msg::FilesReveal(path.clone()), at(0));
    assert_eq!(m.files.selected, None);

    let mut m = opened();
    m.update(Msg::FilesSelect(path.clone()), at(0));
    m.update(Msg::FilesCopy(path), at(0));
    assert_eq!(m.files.selected, None);
}

#[test]
fn the_open_choice_names_the_kind_with_no_default_as_a_plain_open() {
    let m = opened();
    assert_eq!(m.files_open_label(fs::Kind::Pdf), "Open", "nothing is registered as the pdf handler in a fresh model");
    assert_eq!(m.files_open_label(fs::Kind::Archive), "Open", "an archive has no role to look a default up by");
}

#[test]
fn a_file_opens_with_the_desktop_handler_and_a_path_copies() {
    let mut m = opened();
    let path = PathBuf::from("/home/user/paper.pdf");
    let fx = m.update(Msg::FilesOpen(path.clone()), at(0));
    assert!(runs(&fx).contains(&Action::Open(path.clone())));
    assert!(!m.nav.is_open(), "opening a file dismisses the panel");

    let mut m = opened();
    let fx = m.update(Msg::FilesReveal(path.clone()), at(0));
    assert!(runs(&fx).contains(&Action::Open(PathBuf::from("/home/user"))), "reveal opens the parent directory");

    let mut m = opened();
    let fx = m.update(Msg::FilesCopy(path.clone()), at(0));
    assert!(runs(&fx).contains(&Action::Copy("/home/user/paper.pdf".to_string())));
    assert!(m.nav.is_open(), "copying a path leaves the page where it was");
}

#[test]
fn a_stale_listing_from_an_earlier_directory_is_ignored() {
    let mut m = opened();
    m.update(Msg::FilesEnter(PathBuf::from("/home/user/a")), at(0));
    let stale = m.files.view.target().wrapping_sub(1);
    m.update(Msg::Files(fs::Files { gen: stale, dir: Some(PathBuf::from("/home/user")), entries: vec![entry("ghost.txt", false)], ..Default::default() }), at(0));
    assert!(m.files_rows().is_empty(), "a listing for a directory we have left never lands");
    sample(&mut m, vec![entry("here.txt", false)]);
    assert_eq!(m.files_rows().len(), 1);
}

#[test]
fn the_socket_cd_command_opens_the_page_at_that_directory() {
    let mut m = model();
    let fx = m.update(Msg::Ipc(Command::FilesCd(PathBuf::from("/home/user/Downloads"))), at(0));
    assert!(m.nav.showing(Page::Files));
    assert_eq!(m.files.here(), Some(&PathBuf::from("/home/user/Downloads")));
    assert!(runs(&fx).contains(&Action::FilesCd(m.files.view.target(), Some(PathBuf::from("/home/user/Downloads")))));
}

#[test]
fn arrows_walk_the_grid_and_a_press_enters_a_directory_or_offers_what_to_do_with_a_file() {
    let mut m = inside(vec![entry("a.txt", false), entry("b.txt", false), entry("pics", true)]);
    assert_eq!(m.files.hover, None, "nothing is picked out until a key says so");
    m.update(Msg::Move(Step::Next), at(1000));
    assert_eq!(m.files.hover, Some(0), "the first arrow lands on the first row");
    m.update(Msg::Move(Step::Next), at(1000));
    m.update(Msg::Move(Step::Next), at(1000));
    assert_eq!(m.files.hover, Some(2));
    m.update(Msg::Move(Step::Next), at(1000));
    assert_eq!(m.files.hover, Some(0), "and the walk wraps");
    m.update(Msg::Move(Step::Prev), at(1000));
    assert_eq!(m.files.hover, Some(2), "backwards from the first wraps to the last");
    let fx = m.update(Msg::Submit, at(1000));
    assert_eq!(m.files.here(), Some(&PathBuf::from("/home/user/pics")), "a press on a directory goes into it");
    assert!(runs(&fx).iter().any(|a| matches!(a, Action::FilesCd(_, Some(p)) if p == &PathBuf::from("/home/user/pics"))));
    sample(&mut m, vec![entry("shot.png", false)]);
    m.update(Msg::Move(Step::Next), at(1000));
    m.update(Msg::Submit, at(1000));
    assert_eq!(m.files.selected, Some(PathBuf::from("/home/user/shot.png")), "a press on a file offers what to do with it");
}

#[test]
fn a_press_from_the_pointer_does_the_same_thing_the_keyboard_does() {
    let mut m = inside(vec![entry("a.txt", false), entry("pics", true)]);
    m.update(Msg::FilesPress(PathBuf::from("/home/user/a.txt")), at(1000));
    assert_eq!(m.files.selected, Some(PathBuf::from("/home/user/a.txt")));
    m.update(Msg::FilesPress(PathBuf::from("/home/user/pics")), at(1000));
    assert_eq!(m.files.here(), Some(&PathBuf::from("/home/user/pics")), "one message decides between entering and choosing");
}

#[test]
fn arrows_on_an_empty_listing_have_nothing_to_walk() {
    let mut m = inside(vec![]);
    m.update(Msg::Move(Step::Next), at(1000));
    assert_eq!(m.files.hover, None);
    let fx = m.update(Msg::Submit, at(1000));
    assert!(runs(&fx).is_empty(), "and a press asks for nothing");
}

#[test]
fn a_new_listing_forgets_where_the_keyboard_was() {
    let mut m = inside(vec![entry("a.txt", false), entry("pics", true)]);
    m.update(Msg::Move(Step::Next), at(1000));
    assert_eq!(m.files.hover, Some(0));
    m.update(Msg::FilesEnter(PathBuf::from("/home/user/pics")), at(1000));
    assert_eq!(m.files.hover, None, "the row a directory ago is not a row here");
}

#[test]
fn walking_past_the_bottom_of_the_view_brings_the_grid_row_up_rather_than_the_entry() {
    let names: Vec<fs::Entry> = (0..12).map(|i| entry(&format!("f{i}.txt"), false)).collect();
    let mut m = inside(names);
    assert_eq!(m.files_rows().len(), 12, "three grid rows of four");
    m.paging.list.set_view(200.0);
    m.paging.list.set_content(900.0);
    for _ in 0..9 {
        m.update(Msg::Move(Step::Next), at(1000));
    }
    assert_eq!(m.files.hover, Some(8), "the ninth entry is the first of the third row");
    assert_eq!(m.paging.list.settling_at(), 600.0, "the list travels by rows of four, not by entries");
    for _ in 0..8 {
        m.update(Msg::Move(Step::Prev), at(1000));
    }
    assert_eq!(m.files.hover, Some(0));
    assert_eq!(m.paging.list.settling_at(), 0.0, "and comes back to the top with the first row");
}

#[test]
fn arrows_step_by_one_down_a_list_and_by_a_row_across_a_grid() {
    let mut m = inside((0..12).map(|i| entry(&format!("f{i}.txt"), false)).collect());
    assert_eq!(m.cols(Page::Files), APPS_COLS, "the page starts as a grid");
    m.update(Msg::Move(Step::Next), at(1000));
    m.update(Msg::Move(Step::Down), at(1000));
    assert_eq!(m.files.hover, Some(APPS_COLS), "down a grid is a whole row along");

    m.update(Msg::SetView(Page::Files, 1), at(1100));
    assert_eq!(m.cols(Page::Files), 1, "the page is a list now");
    m.files.hover = Some(0);
    m.update(Msg::Move(Step::Down), at(1100));
    assert_eq!(m.files.hover, Some(1), "and down a list is the next entry, not four of them");
    m.update(Msg::Move(Step::Up), at(1100));
    assert_eq!(m.files.hover, Some(0));
}
