use super::*;
use uxivil_model::model::Msg;

const LONG: &str = "Unerhortlichkeitsbescheinigungsvorgangsverwaltungsabteilungsleiterstellvertreterposten";
const SPACED: &str = "a quick brown fox jumps over the lazy dog and keeps on jumping until the row gives up on it entirely";
const CJK: &str = "一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十";

fn loaded() -> Sim {
    let mut sim = Sim::new(&Options::default());
    for msg in stubs::samples(&std::env::temp_dir()) {
        sim.dispatch(msg);
    }
    sim
}

fn run(sim: &mut Sim, line: &str) {
    script::run(sim, line, &std::env::temp_dir()).expect("the script runs");
}

fn card(sim: &mut Sim) -> (f32, f32) {
    let shot = sim.shot();
    let y = (crate::layout::CARD_TOP + crate::layout::CARD_RADIUS + 5.0) as u32;
    let (left, right) = diff::card_edges(&shot, y);
    (right - left + 1.0, diff::card_bottom(&shot, left))
}

fn device(path: &str, name: &str, paired: bool) -> uxivil_core::bluetooth::Device {
    uxivil_core::bluetooth::Device { path: path.into(), name: name.into(), icon: "audio-headset".into(), connected: paired, paired, trusted: paired, battery: paired.then_some(55) }
}

fn clipboard(entries: &[&str]) -> Msg {
    Msg::Clip(uxivil_core::clipboard::Clipboard { available: true, entries: entries.iter().map(|s| s.to_string()).collect(), ..Default::default() })
}

fn same_card(sim: &mut Sim, page: &str, was: (f32, f32), long: Vec<Msg>) {
    for msg in long {
        sim.dispatch(msg);
    }
    run(sim, "tick 900\n");
    let now = card(sim);
    assert_eq!(now.0, crate::layout::PANEL_W, "{page}: a name too long for its row widened the card");
    assert_eq!(now, was, "{page}: the same rows carrying longer names changed the shape of the card");
}

#[test]
fn a_name_too_long_for_its_row_is_cut_to_fit_rather_than_growing_the_card() {
    let mut sim = loaded();

    run(&mut sim, "open wifi\ntick 900\n");
    let was = card(&mut sim);
    let mut net = stubs::network();
    net.aps[0].ssid = LONG.into();
    net.aps[1].ssid = CJK.into();
    same_card(&mut sim, "wi-fi", was, vec![Msg::Net(net)]);

    let mut bt = stubs::bluetooth();
    bt.devices = vec![device("/d/1", "Headset", true), device("/d/2", "Mouse", false)];
    sim.dispatch(Msg::Bt(bt.clone()));
    run(&mut sim, "close\ntick 900\nopen bluetooth\ntick 900\n");
    let was = card(&mut sim);
    bt.devices = vec![device("/d/1", LONG, true), device("/d/2", CJK, false)];
    same_card(&mut sim, "bluetooth", was, vec![Msg::Bt(bt)]);

    run(&mut sim, "close\ntick 900\nopen notifications\ntick 900\n");
    let was = card(&mut sim);
    let mut notes = stubs::notifications();
    notes.items[0].summary = LONG.into();
    notes.items[0].body = SPACED.into();
    notes.items[1].summary = CJK.into();
    notes.items[1].body = LONG.into();
    same_card(&mut sim, "notifications", was, vec![Msg::Notif(notes)]);

    sim.dispatch(clipboard(&["one", "two", "three"]));
    run(&mut sim, "close\ntick 900\nopen clipboard\ntick 900\n");
    let was = card(&mut sim);
    same_card(&mut sim, "clipboard", was, vec![clipboard(&[LONG, SPACED, CJK])]);

    run(&mut sim, "close\ntick 900\nopen apps\ntick 900\n");
    let was = card(&mut sim);
    let mut apps = stubs::apps();
    apps[0].name = LONG.into();
    apps[0].comment = SPACED.into();
    apps[1].name = CJK.into();
    apps[2].name = SPACED.into();
    same_card(&mut sim, "apps", was, vec![Msg::AppsLoaded(apps)]);

    run(&mut sim, "close\ntick 900\nopen calendar\ntick 900\n");
    let was = card(&mut sim);
    let (y, mo, mut evs) = stubs::calendar_events(stubs::today());
    evs[0].summary = LONG.into();
    evs[1].summary = CJK.into();
    same_card(&mut sim, "calendar", was, vec![Msg::EventsLoaded(y, mo, evs)]);

    run(&mut sim, "close\ntick 900\nopen panel\ntick 900\n");
    let was = card(&mut sim);
    let mut media = stubs::media();
    media.players[0].title = LONG.into();
    media.players[0].artist = SPACED.into();
    same_card(&mut sim, "the dashboard", was, vec![Msg::Media(media)]);
}
