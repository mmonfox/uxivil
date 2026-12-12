use super::super::*;
use super::support::*;
use crate::blocks::Block;
use crate::scripts::saved;
use uxivil_core::scripts::{Kind, Script, Scripts};

fn one(id: &str, kind: Kind, group: &str) -> Script {
    Script {
        id: id.to_string(),
        path: std::path::PathBuf::from(format!("/tmp/{id}")),
        kind,
        label: format!("{id} label"),
        group: group.to_string(),
        every: 60,
        ..Script::default()
    }
}

fn feed(items: Vec<Script>) -> Scripts {
    Scripts { available: true, items }
}

#[test]
fn a_script_joins_its_kind_switched_off_and_waits_in_the_palette() {
    let mut m = model();
    m.update(Msg::Scripts(feed(vec![one("api-usage", Kind::Widget, "API"), one("lock-now", Kind::Action, "")])), at(0));
    let widget = Block::Script(saved("api-usage"));
    let action = Tile::Script(saved("lock-now"));
    assert!(m.drag.boards.get(0).index(widget).is_some(), "a widget joins the dashboard's list");
    assert!(m.tiles.index(action).is_some(), "an action joins the quick actions list");
    assert!(!m.drag.boards.get(0).is_on(widget), "and neither arrives switched on, so nothing appears uninvited");
    assert!(!m.tiles.is_on(action));
    assert!(m.block_available(widget) && m.tile_available(action), "both are available, because their script is there");
}

#[test]
fn a_script_that_goes_away_keeps_its_slot_and_comes_back_to_it() {
    let mut m = model();
    m.update(Msg::Scripts(feed(vec![one("a", Kind::Action, ""), one("b", Kind::Action, "")])), at(0));
    let (a, b) = (Tile::Script(saved("a")), Tile::Script(saved("b")));
    m.tiles.set_on(a, true);
    m.tiles.move_to(a, 0);
    let slot = m.tiles.index(a);
    assert_eq!(slot, Some(0));
    m.update(Msg::Scripts(feed(vec![one("b", Kind::Action, "")])), at(1));
    assert_eq!(m.tiles.index(a), slot, "a script whose file went away keeps the place the user gave it");
    assert!(!m.tile_available(a), "it is simply not available, the way a tile whose service is missing is not");
    assert!(m.tile_available(b));
    m.update(Msg::Scripts(feed(vec![one("a", Kind::Action, ""), one("b", Kind::Action, "")])), at(2));
    assert_eq!(m.tiles.index(a), slot, "and coming back it is exactly where it was");
    assert!(m.tile_available(a));
}

#[test]
fn a_saved_file_names_a_script_the_way_it_reads() {
    let names: Vec<String> = vec!["script:api-usage".to_string(), "wifi".to_string()];
    let t = Tiles::from_names(&names);
    assert!(t.index(Tile::Script(saved("api-usage"))).is_some(), "a script named in the file is loaded even before its script is found");
    assert_eq!(t.names()[0], "script:api-usage", "and saves as itself");
    assert_eq!(Tile::parse("script:api-usage"), Some(Tile::Script(saved("api-usage"))));
    assert_eq!(Tile::parse("script:"), None, "a prefix with no name is not a script");
}

#[test]
fn a_named_group_is_its_own_palette_section_and_an_unnamed_one_joins_the_native_list() {
    let mut m = model();
    m.update(Msg::Start, at(0));
    m.update(Msg::Scripts(feed(vec![one("usage", Kind::Widget, "API"), one("credits", Kind::Action, "API"), one("lock-now", Kind::Action, "")])), at(0));
    settle(&mut m, 900);
    let sections = m.palette_sections();
    let names: Vec<&str> = sections.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, vec!["Island", "Widgets", "Quick actions", "API"], "a named group is a section of its own, after the native ones");
    let api: &Vec<Item> = &sections.iter().find(|(n, _)| *n == "API").expect("the group section").1;
    assert!(api.contains(&Item::Block(Block::Script(saved("usage")))), "a group holds both kinds of thing");
    assert!(api.contains(&Item::Tile(Tile::Script(saved("credits")))));
    let quick: &Vec<Item> = &sections.iter().find(|(n, _)| *n == "Quick actions").expect("the native section").1;
    assert!(quick.contains(&Item::Tile(Tile::Script(saved("lock-now")))), "an ungrouped script joins the native list");
    assert!(!quick.contains(&Item::Tile(Tile::Script(saved("credits")))), "and a grouped one leaves it");
    assert_eq!(m.item_group(Item::Tile(Tile::Script(saved("credits")))), Some("API"));
    assert_eq!(m.item_group(Item::Tile(Tile::Script(saved("lock-now")))), None);
    assert_eq!(m.item_group(Item::Tile(Tile::Wifi)), None, "a native thing belongs to no group");
}

#[test]
fn a_script_is_named_and_lit_by_what_it_last_said() {
    let mut m = model();
    let mut said = one("caffeine-plus", Kind::Action, "");
    said.label = "Stay awake".into();
    said.state = true;
    said.text = "2 h".into();
    m.update(Msg::Scripts(feed(vec![said])), at(0));
    let t = Tile::Script(saved("caffeine-plus"));
    assert_eq!(m.item_label(Item::Tile(t)), "Stay awake", "the label is whatever the script says, never the file name");
    assert!(m.tile_state(t), "and a script that says it is on lights its tile");
    assert_eq!(m.row_label(LayoutRow::Tile(t)), "Stay awake", "the layout page says the same");
}

#[test]
fn pressing_a_script_runs_the_file_it_came_from() {
    let mut m = model();
    m.update(Msg::Scripts(feed(vec![one("lock-now", Kind::Action, "")])), at(0));
    let name = saved("lock-now");
    let fx = m.update(Msg::ScriptRun(name), at(1));
    assert_eq!(runs(&fx), vec![Action::RunScript(std::path::PathBuf::from("/tmp/lock-now"))]);
    let fx = m.update(Msg::ScriptRun(saved("never-existed")), at(2));
    assert!(runs(&fx).is_empty(), "a script that is not there runs nothing");
}

fn oct(day: u32) -> uxivil_core::calendar::Ymd {
    uxivil_core::calendar::Ymd { year: 2026, month: 10, day }
}

#[test]
fn a_day_series_lays_out_as_weeks_ending_on_the_day_it_was_said() {
    let sunday = day_weeks(&[1, 2, 3], oct(4), 2);
    assert_eq!(sunday.len(), 2, "one column per week");
    assert_eq!(sunday[1][6].map(|d| (d.date, d.count)), Some((oct(4), 3)), "the last value is the last day, at its weekday's row");
    assert_eq!(sunday[1][5].map(|d| (d.date, d.count)), Some((oct(3), 2)));
    assert_eq!(sunday[1][4].map(|d| (d.date, d.count)), Some((oct(2), 1)));
    assert_eq!(sunday[1][3].map(|d| d.count), Some(0), "a day older than the series is a day with nothing");
    assert_eq!(sunday[0][0].map(|d| d.date), Some(uxivil_core::calendar::Ymd { year: 2026, month: 9, day: 21 }), "a week starts on Monday");
    let thursday = day_weeks(&[5], oct(1), 2);
    assert!(thursday[1][3].is_some_and(|d| d.date == oct(1) && d.count == 5));
    assert!(thursday[1][4..].iter().all(Option::is_none), "the days after the last are not drawn at all");
    assert!(day_weeks(&[5], oct(1), 0).is_empty());
    assert!(day_weeks(&[], oct(1), 1)[0].iter().flatten().all(|d| d.count == 0 && d.level == 0), "an empty series is a quiet week");
}

#[test]
fn a_day_is_shaded_by_where_it_falls_among_the_days_shown_that_had_anything() {
    let level = |days: &[u32]| -> Vec<u8> { day_weeks(days, oct(4), 2).iter().flatten().flatten().map(|d| d.level).collect() };
    let eight = level(&[0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(eight, vec![0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4], "the busy days split evenly into four shades, and a quiet day has none");
    let one = level(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7]);
    assert_eq!(one.last(), Some(&1), "a single busy day is the lightest shade, the way a first contribution is");
    let tail = level(&[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 900]);
    assert_eq!(tail.last(), Some(&4), "one huge day is the darkest");
    assert_eq!(tail[0], 1, "and does not wash every other busy day out to nothing");
}

#[test]
fn a_day_says_its_date_and_its_count() {
    let d = day_weeks(&[312], oct(4), 1)[0][6].expect("Sunday the 4th");
    assert_eq!(d.said(), "4 October · 312");
}
