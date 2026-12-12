use super::support::*;
use super::super::*;

fn track(bus: &str, title: &str, playing: bool) -> media::Player {
    media::Player {
        bus: bus.into(),
        identity: bus.into(),
        title: title.into(),
        playing,
        can_seek: true,
        track: format!("/track/{title}"),
        length: Duration::from_secs(200),
        ..Default::default()
    }
}

fn sample(players: &[media::Player]) -> Msg {
    Msg::Media(media::Media { players: players.to_vec() })
}

fn playing_one() -> Model {
    let mut m = model();
    m.update(sample(&[track("a", "One", true)]), at(0));
    m
}

#[test]
fn the_bar_is_offered_only_by_a_seekable_player_with_a_length() {
    let mut m = model();
    assert!(!m.media_seekable());
    m.update(sample(&[track("a", "One", true)]), at(0));
    assert!(m.media_seekable());
    let mut short = track("a", "One", true);
    short.length = Duration::ZERO;
    m.update(sample(&[short.clone()]), at(10));
    assert!(!m.media_seekable(), "a player that reports no length has nothing to seek along");
    let mut fixed = short;
    fixed.length = Duration::from_secs(30);
    fixed.can_seek = false;
    m.update(sample(&[fixed]), at(20));
    assert!(!m.media_seekable());
}

#[test]
fn a_playing_position_grows_between_samples_and_a_paused_one_holds() {
    let mut m = playing_one();
    assert_eq!(m.media_played(), Duration::ZERO);
    m.update(Msg::Tick, at(4000));
    assert_eq!(m.media_played(), Duration::from_secs(4), "the bar moves between the service's samples");
    let mut paused = track("a", "One", false);
    paused.position = Duration::from_secs(4);
    m.update(sample(&[paused]), at(4000));
    m.update(Msg::Tick, at(9000));
    assert_eq!(m.media_played(), Duration::from_secs(4), "a paused player stands still");
    assert_eq!(m.media_fraction(), 0.02);
}

#[test]
fn a_press_shows_the_times_and_the_release_seeks_and_lets_them_fade() {
    let mut m = playing_one();
    m.update(Msg::MediaPress(0.5), at(100));
    assert!(m.playback.times);
    m.update(Msg::Tick, at(4000));
    assert_eq!(m.media_played(), Duration::from_secs(100), "while pressed the bar follows the pointer, not the clock");
    assert_eq!(m.media_times(), ("1:40".to_string(), "3:20".to_string()));
    m.update(Msg::MediaDrag(0.25), at(4100));
    assert_eq!(m.media_fraction(), 0.25);
    let fx = m.update(Msg::MediaRelease(0.25), at(4200));
    assert_eq!(runs(&fx), vec![Action::MediaSeek("a".into(), "/track/One".into(), Duration::from_secs(50))]);
    let g = fx
        .iter()
        .find_map(|e| if let Effect::Timer { msg: Msg::MediaTimesEnd(g), .. } = e { Some(*g) } else { None })
        .expect("the times are held for a moment after the release");
    m.update(Msg::MediaTimesEnd(g.wrapping_sub(1)), at(4300));
    assert!(m.playback.times, "a stale hold never puts the times away");
    m.update(Msg::MediaTimesEnd(g), at(5300));
    assert!(!m.playback.times);
    m.update(Msg::Tick, at(6200));
    assert_eq!(m.media_played(), Duration::from_secs(52), "the clock runs on from where the seek landed");
}

fn at_position(bus: &str, title: &str, playing: bool, secs: u64) -> media::Player {
    media::Player { position: Duration::from_secs(secs), ..track(bus, title, playing) }
}

#[test]
fn a_probe_still_in_flight_when_a_seek_lands_never_snaps_the_bar_back() {
    let mut m = playing_one();
    m.update(Msg::MediaPress(0.05), at(10_000));
    m.update(Msg::MediaRelease(0.5), at(10_100));
    assert_eq!(m.media_played(), Duration::from_secs(100), "the bar sits where the release asked");
    m.update(sample(&[at_position("a", "One", true, 10)]), at(10_200));
    m.update(Msg::Tick, at(10_300));
    assert_eq!(m.media_played(), Duration::from_millis(100_200), "a probe from before the seek is not the truth yet");
    m.update(sample(&[at_position("a", "One", true, 10)]), at(11_100));
    m.update(Msg::Tick, at(11_100));
    assert_eq!(m.media_played(), Duration::from_secs(101), "past the deaf window the old position is still the old position");
}

#[test]
fn the_first_sample_that_agrees_with_the_seek_takes_the_bar_back_over() {
    let mut m = playing_one();
    m.update(Msg::MediaPress(0.05), at(10_000));
    m.update(Msg::MediaRelease(0.5), at(10_100));
    m.update(sample(&[at_position("a", "One", true, 10)]), at(10_200));
    assert!(m.playback.seek.is_some(), "the seek is still waiting to be confirmed");
    m.update(sample(&[at_position("a", "One", true, 102)]), at(12_000));
    assert!(m.playback.seek.is_none(), "a sample near the target ends the wait");
    m.update(Msg::Tick, at(13_000));
    assert_eq!(m.media_played(), Duration::from_secs(103), "the clock runs on from the confirmed position");
}

#[test]
fn a_paused_player_holds_the_seek_against_a_stale_probe_too() {
    let mut m = model();
    m.update(sample(&[at_position("a", "One", false, 10)]), at(0));
    m.update(Msg::MediaPress(0.05), at(1000));
    m.update(Msg::MediaRelease(0.5), at(1100));
    assert_eq!(m.media_played(), Duration::from_secs(100));
    m.update(sample(&[at_position("a", "One", false, 10)]), at(1200));
    m.update(Msg::Tick, at(1300));
    assert_eq!(m.media_played(), Duration::from_secs(100), "a paused bar does not fall back to the pre-seek probe");
    m.update(sample(&[at_position("a", "One", false, 100)]), at(2000));
    m.update(Msg::Tick, at(3000));
    assert_eq!(m.media_played(), Duration::from_secs(100), "the agreeing sample re-syncs and a paused player stays put");
}

#[test]
fn a_position_that_is_genuinely_somewhere_else_is_taken_once_the_guard_runs_out() {
    let mut m = playing_one();
    m.update(Msg::MediaPress(0.05), at(10_000));
    m.update(Msg::MediaRelease(0.5), at(10_100));
    m.update(sample(&[at_position("a", "One", true, 3)]), at(12_200));
    m.update(Msg::Tick, at(12_200));
    assert_eq!(m.media_played(), Duration::from_secs(3), "after the guard the player is believed again");
    assert!(m.playback.seek.is_none());
}

#[test]
fn a_new_track_drops_a_pending_seek_at_once() {
    let mut m = playing_one();
    m.update(Msg::MediaPress(0.05), at(10_000));
    m.update(Msg::MediaRelease(0.5), at(10_100));
    m.update(sample(&[at_position("a", "Two", true, 0)]), at(10_200));
    assert!(m.playback.seek.is_none(), "the seek belonged to the track that just left");
    m.update(Msg::Tick, at(10_300));
    assert_eq!(m.media_played(), Duration::from_millis(100), "the new track starts from its own position");
}

#[test]
fn a_press_on_an_unseekable_player_does_nothing() {
    let mut m = model();
    let mut plain = track("a", "One", true);
    plain.can_seek = false;
    m.update(sample(&[plain]), at(0));
    let fx = m.update(Msg::MediaPress(0.5), at(10));
    assert!(!m.playback.times);
    let fx2 = m.update(Msg::MediaRelease(0.5), at(20));
    assert!(runs(&fx).is_empty() && runs(&fx2).is_empty());
}

#[test]
fn the_socket_seeks_to_an_absolute_second_and_never_past_the_end() {
    let mut m = playing_one();
    let fx = m.update(Msg::Ipc(Command::MediaSeek(20)), at(100));
    assert_eq!(runs(&fx), vec![Action::MediaSeek("a".into(), "/track/One".into(), Duration::from_secs(20))]);
    let fx = m.update(Msg::Ipc(Command::MediaSeek(9999)), at(200));
    assert_eq!(runs(&fx), vec![Action::MediaSeek("a".into(), "/track/One".into(), Duration::from_secs(200))]);
    assert_eq!(m.media_played(), Duration::from_secs(200));
    let mut lengthless = track("a", "One", true);
    lengthless.length = Duration::ZERO;
    m.update(sample(&[lengthless.clone()]), at(300));
    let fx = m.update(Msg::Ipc(Command::MediaSeek(20)), at(400));
    assert_eq!(
        runs(&fx),
        vec![Action::MediaSeek("a".into(), "/track/One".into(), Duration::from_secs(20))],
        "a player that reports no length still seeks from the socket, it only loses the bar"
    );
    let mut stuck = lengthless;
    stuck.can_seek = false;
    m.update(sample(&[stuck]), at(500));
    assert!(runs(&m.update(Msg::Ipc(Command::MediaSeek(20)), at(600))).is_empty());
}

#[test]
fn the_chosen_player_cycles_and_falls_back_when_it_leaves() {
    let mut m = model();
    m.update(sample(&[track("a", "One", false), track("b", "Two", true)]), at(0));
    assert_eq!(m.player().map(|p| p.bus.clone()), Some("b".into()), "with nothing chosen the playing one leads");
    m.update(Msg::Ipc(Command::MediaNextPlayer), at(10));
    assert_eq!(m.player().map(|p| p.bus.clone()), Some("a".into()));
    m.update(Msg::Ipc(Command::MediaNextPlayer), at(20));
    assert_eq!(m.player().map(|p| p.bus.clone()), Some("b".into()), "the cycle wraps");
    let fx = m.update(Msg::MediaNext, at(30));
    assert_eq!(runs(&fx), vec![Action::MediaNext("b".into())], "the controls follow the chosen player");
    m.update(sample(&[track("a", "One", false)]), at(40));
    assert_eq!(m.player().map(|p| p.bus.clone()), Some("a".into()), "a player that quit hands the block back to the one left");
    assert_eq!(m.playback.preferred, None);
}

#[test]
fn tapping_the_icon_cycles_players_or_raises_the_only_one_regardless_of_mpris_raise_support() {
    let mut m = model();
    let lone = track("a", "One", true);
    m.update(sample(std::slice::from_ref(&lone)), at(0));
    let fx = m.update(Msg::MediaIcon, at(10));
    assert_eq!(runs(&fx), vec![Action::MediaRaise("a".into())]);
    m.update(sample(&[lone, track("b", "Two", false)]), at(20));
    let fx = m.update(Msg::MediaIcon, at(30));
    assert!(runs(&fx).is_empty(), "with two players the tap switches instead of raising");
    assert_eq!(m.player().map(|p| p.bus.clone()), Some("b".into()));
}

#[test]
fn switching_players_and_tracks_cross_fades_instead_of_cutting() {
    let mut m = model();
    m.update(sample(&[track("a", "One", true), track("b", "Two", false)]), at(0));
    settle(&mut m, 400);
    m.update(Msg::Ipc(Command::MediaNextPlayer), at(400));
    assert!(m.playback.who.active(), "the title hands over through a switch");
    assert!(m.animating());
    settle(&mut m, 900);
    assert!(!m.playback.who.active());
    m.update(sample(&[track("a", "One", true), track("b", "Three", false)]), at(1000));
    assert!(m.playback.art.active(), "a new track cross-fades the artwork");
    settle(&mut m, 1600);
    assert!(!m.playback.art.active());
}
