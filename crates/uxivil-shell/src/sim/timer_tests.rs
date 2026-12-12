use super::*;
use uxivil_model::model::Msg;
use uxivil_model::presence::Key;

fn timer_page() -> Sim {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open timer\ntick 900\n", &out).expect("the timer page opens");
    sim
}

#[test]
fn the_timer_page_says_so_with_nothing_running_and_hands_over_to_the_first_row_without_a_bare_frame() {
    let mut sim = timer_page();
    assert_eq!(sim.model.presences.k(Key::TimerEmpty), 1.0, "with nothing running the page says so");
    sim.dispatch(Msg::TimerPreset(25));
    let mut seen_empty = 1.0f32;
    let mut seen_row = 0.0f32;
    for _ in 0..60 {
        sim.tick(16);
        let e = sim.model.presences.k(Key::TimerEmpty);
        let r = sim.model.timer_rows().first().map(|x| sim.model.presences.k(Key::TimerRow(x.id))).unwrap_or(0.0);
        assert!(e <= seen_empty + 0.001, "the empty line only leaves: {e} after {seen_empty}");
        assert!(r >= seen_row - 0.001, "the arriving row only arrives: {r} after {seen_row}");
        assert!(e + r > 0.2, "the page is never blank between the two: empty {e}, row {r}");
        seen_empty = e;
        seen_row = r;
    }
    assert_eq!(seen_empty, 0.0);
    assert_eq!(seen_row, 1.0);
}

#[test]
fn every_running_timer_draws_its_own_row_and_the_page_grows_by_exactly_one_each_time() {
    let mut sim = timer_page();
    let bare = tests::card_height(&sim.shot());
    let mut heights = Vec::new();
    for n in 1..=4 {
        sim.dispatch(Msg::TimerPreset(5 * n));
        sim.tick(900);
        assert_eq!(sim.model.timer_rows().len(), n as usize, "{n} at once");
        heights.push(tests::card_height(&sim.shot()));
    }
    let step = heights[1] - heights[0];
    assert!(step > 0.0, "a second row grows the card: {heights:?}");
    for pair in heights.windows(2) {
        assert!((pair[1] - pair[0] - step).abs() <= 1.0, "every row costs the same room: {heights:?} against a step of {step}");
    }
    assert!(sim.model.presences.k(Key::TimerClear) > 0.0, "with more than one running the header offers to cancel them all");
    sim.dispatch(Msg::TimerCancelAll);
    sim.tick(900);
    assert_eq!(tests::card_height(&sim.shot()), bare, "and cancelling every one returns the card to exactly the height it had");
}

#[test]
fn a_timer_ending_takes_only_its_own_row_and_the_ones_beside_it_never_move_early() {
    let mut sim = timer_page();
    sim.dispatch(Msg::TimerDraft("tea 1".into()));
    sim.dispatch(Msg::TimerSubmit);
    sim.dispatch(Msg::TimerPreset(10));
    sim.tick(900);
    let two = tests::card_height(&sim.shot());
    assert_eq!(sim.model.timer_rows().len(), 2);
    sim.tick(60_000);
    sim.tick(900);
    assert_eq!(sim.model.timer_rows().len(), 1, "the one that ended is the one that left");
    assert_eq!(sim.model.timer_rows()[0].label(), "10min");
    let one = tests::card_height(&sim.shot());
    assert!(one < two, "and the card is one row shorter: {one} against {two}");
}
