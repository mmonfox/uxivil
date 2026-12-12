use super::*;
use uxivil_core::calendar::Ymd;
use uxivil_core::events::Event as Ev;
use uxivil_model::model::Msg;

use diff::{diff, pixel};

fn agenda(list: Vec<Ev>) -> (Sim, Ymd) {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open cal\ntick 900\n", &out).expect("the calendar opens");
    let today = stubs::today();
    let day = Ymd { year: today.year, month: today.month, day: 20 };
    sim.dispatch(Msg::EventsLoaded(today.year, today.month, list));
    sim.dispatch(Msg::CalDay(day));
    sim.tick(900);
    (sim, day)
}

fn on_day(day: u32, calendar: &str, local: bool, href: Option<&str>) -> Ev {
    let today = stubs::today();
    Ev {
        day: Ymd { year: today.year, month: today.month, day },
        minute: Some(10 * 60),
        end: Some(11 * 60),
        summary: "Brunch".into(),
        uid: "one".into(),
        lead: None,
        calendar: calendar.into(),
        local,
        href: href.map(str::to_string),
        repeat: uxivil_core::events::Repeat::Never,
    }
}

fn changed(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> usize {
    (0..a.width()).flat_map(|x| (0..a.height()).map(move |y| (x, y))).filter(|(x, y)| diff(pixel(a, *x, *y), pixel(b, *x, *y)) > 12).count()
}

fn hover_paints(event: Ev) -> usize {
    let (mut sim, _) = agenda(vec![event]);
    let before = sim.shot();
    sim.dispatch(Msg::CalHover(0, true));
    sim.tick(600);
    changed(&before, &sim.shot())
}

#[test]
fn a_remote_event_offers_the_same_delete_as_a_local_one_and_a_read_only_one_offers_none() {
    let remote = hover_paints(on_day(20, "Home", false, Some("https://caldav.fastmail.com/dav/calendars/user/user/Home/one.ics")));
    let local = hover_paints(on_day(20, "Local", true, None));
    let subscribed = hover_paints(on_day(20, "Holidays", false, None));
    assert!(local > 0, "hovering a local row paints its delete");
    assert!(remote > 0, "an event that lives on a server can be deleted too, not only a local one");
    assert_eq!(subscribed, 0, "a subscription nobody can write to offers nothing to press");
}

#[test]
fn deleting_a_remote_event_says_where_it_lives_and_a_local_one_says_nothing_of_the_sort() {
    let href = "https://caldav.fastmail.com/dav/calendars/user/user/Home/one.ics";
    let (mut sim, _) = agenda(vec![on_day(20, "Home", false, Some(href))]);
    let fx = sim.model.update(Msg::CalDelete("one".into()), sim.now);
    let sent: Vec<_> = fx
        .into_iter()
        .filter_map(|e| match e {
            uxivil_model::model::Effect::Run(uxivil_model::model::Action::CalDelete(e)) => Some(e),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].href.as_deref(), Some(href), "the delete carries the event's own address on the server");
    assert_eq!(sent[0].calendar, "Home", "and the calendar that knows the password for it");
}

#[test]
fn the_calendar_chip_shows_it_can_be_moved_only_while_there_is_somewhere_to_move_it() {
    let mut sim = Sim::new(&Options::default());
    sim.dispatch(Msg::Ipc(uxivil_model::ipc::Command::OpenPage(uxivil_model::nav::Page::Cal)));
    sim.tick(700);
    sim.dispatch(Msg::CalAddOpen);
    sim.tick(700);
    assert!(sim.model.writable_calendars().len() > 1, "the stub account gives the chip somewhere to go");
    let chip_ink = |sim: &mut Sim| {
        let shot = sim.shot();
        let card = diff::pixel(&shot, 140, 300);
        (108u32..128).flat_map(|y| (360u32..420).map(move |x| (x, y))).filter(|&(x, y)| diff::diff(diff::pixel(&shot, x, y), card) > 18).count()
    };
    let with_choice = chip_ink(&mut sim);

    sim.dispatch(Msg::Caldav(uxivil_core::caldav::Remote::default()));
    sim.tick(700);
    assert_eq!(sim.model.writable_calendars().len(), 1, "now there is only the machine's own calendar");
    let alone = chip_ink(&mut sim);

    assert!(with_choice > alone, "the chip wears a mark saying it can be changed while another calendar exists, and drops it when none does: {with_choice}px against {alone}px");
}
