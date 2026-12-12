use super::tests::{assert_monotonic, card_height, card_left, frames_during};
use super::*;
use crate::layout as l;

fn small_dashboard(anim_scale: f32) -> Sim {
    let mut sim = Sim::new(&Options { blocks: vec!["mic".into()], anim_scale, ..Options::default() });
    sim.dispatch(Msg::Media(uxivil_core::media::Media::default()));
    sim
}

fn out(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("uxivil-auth-{name}-{}", std::process::id()))
}

fn run_of_same(shot: &tiny_skia::Pixmap, x: u32, mid: u32) -> f32 {
    let w = shot.width() as usize;
    let px = |y: u32| shot.pixels()[y as usize * w + x as usize];
    let base = px(mid);
    let same = |y: u32| {
        let p = px(y);
        (p.red() as i32 - base.red() as i32).abs() <= 3 && (p.green() as i32 - base.green() as i32).abs() <= 3 && (p.blue() as i32 - base.blue() as i32).abs() <= 3
    };
    let (mut top, mut bottom) = (mid, mid);
    while top > 0 && same(top - 1) {
        top -= 1;
    }
    while bottom + 1 < shot.height() && same(bottom + 1) {
        bottom += 1;
    }
    (bottom - top + 1) as f32
}

#[test]
fn the_card_is_tall_enough_for_the_whole_question_on_the_smallest_dashboard() {
    let dir = out("fits");
    let mut sim = small_dashboard(1.0);
    script::run(&mut sim, "open panel\ntick 600\n", &dir).expect("open");
    let bare = card_height(&sim.shot());
    script::run(&mut sim, "auth all\ntick 800\n", &dir).expect("auth");
    sim.settle();
    let p = sim.model.prompt.auth().cloned().expect("the dialog is up");
    let billed = crate::views::auth_dialog_h(&sim.model, &p);
    let shot = sim.shot();
    let card = card_height(&shot);
    assert!(bare < billed, "the test needs a dashboard shorter than the question: {bare} vs {billed}");
    assert!(card + 1.0 >= billed + 2.0 * l::PAD, "the card grows to hold the dialog with its edge gap: card {card}, dialog {billed}");
    let inside = 12.0;
    let x = (card_left(&shot) + l::PAD + l::CONTENT_W - inside) as u32;
    let mid = (l::CARD_TOP + card / 2.0) as u32;
    let r = l::CARD_RADIUS;
    let corners = 2.0 * (r - (r * r - (r - inside).powi(2)).sqrt());
    let drawn = run_of_same(&shot, x, mid) + corners;
    assert!((drawn - billed).abs() <= 2.0, "the dialog is drawn at the height it bills: drawn {drawn}, billed {billed}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_card_grows_for_the_question_and_gives_the_room_back_without_a_dip() {
    let dir = out("grow");
    let mut sim = small_dashboard(1.0);
    script::run(&mut sim, "open panel\ntick 600\n", &dir).expect("open");
    let mut steps = vec!["auth all\ntick 16\n"];
    steps.extend(std::iter::repeat("tick 16\n").take(24));
    let up = frames_during(&mut sim, &steps, &dir, |s| card_height(&s.shot()));
    assert_monotonic(&up, "growing for the dialog");
    assert!(up.last() > up.first(), "{up:?}");
    let mut steps = vec!["key Escape\ntick 16\n"];
    steps.extend(std::iter::repeat("tick 16\n").take(24));
    let down = frames_during(&mut sim, &steps, &dir, |s| card_height(&s.shot()));
    assert_monotonic(&down, "shrinking after it");
    let _ = std::fs::remove_dir_all(&dir);
}

