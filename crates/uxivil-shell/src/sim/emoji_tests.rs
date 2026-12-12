use super::*;

fn strip(shot: &tiny_skia::Pixmap, xr: std::ops::Range<u32>, yr: std::ops::Range<u32>) -> Vec<u8> {
    yr.flat_map(|y| xr.clone().map(move |x| (x, y))).flat_map(|(x, y)| diff::pixel(shot, x, y)).collect()
}

#[test]
fn the_emoji_rail_lights_where_the_list_is_going_and_holds_still_while_it_travels() {
    let mut sim = Sim::new(&Options::default());
    let out = std::env::temp_dir();
    script::run(&mut sim, "open emoji\ntick 1500\n", &out).expect("the emoji page opens");
    while sim.model.animating() {
        sim.tick(FRAME_MS);
    }
    let left = crate::layout::SOLO_X as u32;
    let rail_x = (left + crate::layout::PAD as u32)..(left + (crate::layout::PAD + crate::layout::EMOJI_RAIL_W) as u32);
    let list_x = (left + (crate::layout::PAD + crate::layout::EMOJI_RAIL_W + crate::layout::EMOJI_RAIL_GAP) as u32)..(left + crate::layout::PANEL_W as u32);
    let band = (crate::layout::CARD_TOP as u32 + 60)..(crate::layout::CARD_TOP as u32 + 220);

    sim.wheel(crate::layout::SOLO_X + crate::layout::PANEL_W / 2.0, crate::layout::CARD_TOP + 150.0, -120.0);
    sim.tick(FRAME_MS);
    while sim.model.animating() {
        sim.tick(FRAME_MS);
    }
    assert!(sim.model.paging.list.content() > sim.model.paging.list.view(), "the emoji list is longer than its viewport");
    let far = sim.model.paging.list.content() - sim.model.paging.list.view();
    sim.dispatch(Msg::EmojiJump(far));
    sim.tick(FRAME_MS);
    let rail = strip(&sim.shot(), rail_x.clone(), band.clone());
    let mut list = strip(&sim.shot(), list_x.clone(), band.clone());
    let mut travelled = 0;
    for n in 0..80 {
        sim.tick(FRAME_MS);
        let shot = sim.shot();
        assert_eq!(strip(&shot, rail_x.clone(), band.clone()), rail, "frame {n}: the rail changed while the list was still travelling, so it is walking the categories on the way");
        let now = strip(&shot, list_x.clone(), band.clone());
        if now != list {
            travelled += 1;
            list = now;
        }
        if !sim.model.animating() {
            break;
        }
    }
    assert!(travelled > 5, "the list only moved on {travelled} frames, so nothing was really travelling");
}
