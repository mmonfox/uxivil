use super::*;
use iced::keyboard::key::Named;
use uxivil_model::model::Msg;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn upto(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.upto(of.len() as u64) as usize]
    }

    fn at(&mut self) -> (f32, f32) {
        (self.upto(uxivil_model::model::SURFACE_W as u64 + 40) as f32 - 20.0, self.upto(uxivil_model::model::SURFACE_H as u64 + 40) as f32 - 20.0)
    }
}

const PAGES: [&str; 12] = ["wifi", "bluetooth", "notifications", "clipboard", "apps", "files", "calendar", "settings", "emoji", "colors", "power", "timer"];
const KEYS: [Named; 8] = [Named::Escape, Named::Enter, Named::ArrowDown, Named::ArrowUp, Named::ArrowLeft, Named::ArrowRight, Named::Tab, Named::Backspace];

fn sane(sim: &Sim, seed: u64, step: usize, did: &str) {
    for (key, k) in sim.model.presences.snapshot() {
        assert!(k.is_finite() && (0.0..=1.0).contains(&k), "seed {seed} step {step} after {did}: {key:?} stands at {k}");
    }
    let g = sim.model.geom();
    let rects = g.tiles.iter().map(|(_, r)| r).chain(g.blocks.iter().map(|(_, r)| r)).chain(g.pill.iter().map(|(_, r)| r)).chain(g.pal.iter().map(|(_, r)| r));
    for r in rects.chain([&g.card, &g.palette]) {
        assert!(r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite(), "seed {seed} step {step} after {did}: a rect went to {r:?}");
        assert!(r.w >= 0.0 && r.h >= 0.0, "seed {seed} step {step} after {did}: a rect measures {} by {}", r.w, r.h);
    }
}

#[test]
fn a_thousand_random_prods_never_bring_the_shell_down() {
    let dir = std::env::temp_dir();
    let mut sim = Sim::new(&Options { anim_scale: 0.25, ..Options::default() });
    for msg in stubs::samples(&dir) {
        sim.dispatch(msg);
    }
    let seed = std::env::var("SOAK_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5eed);
    let mut rng = Rng(seed);
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut lifted = 0;
    for step in 0..1000 {
        let did = match rng.upto(14) {
            0 => {
                let (x, y) = rng.at();
                sim.move_to(x, y);
                format!("move {x} {y}")
            }
            1..=3 => {
                let (x, y) = rng.at();
                sim.click(x, y);
                format!("click {x} {y}")
            }
            4 => {
                let (x, y) = rng.at();
                sim.hold(x, y, 400);
                format!("hold {x} {y}")
            }
            5 => {
                let g = sim.model.geom();
                let spots: Vec<(f32, f32)> = g
                    .tiles
                    .iter()
                    .map(|(_, r)| r)
                    .chain(g.blocks.iter().map(|(_, r)| r))
                    .chain(g.pill.iter().map(|(_, r)| r))
                    .chain(g.pal.iter().map(|(_, r)| r))
                    .map(|r| (r.x + r.w / 2.0, r.y + r.h / 2.0))
                    .collect();
                let from = if spots.is_empty() { rng.at() } else { *rng.pick(&spots) };
                let to = rng.at();
                sim.move_to(from.0, from.1);
                sim.press();
                sim.tick(240);
                lifted += usize::from(sim.model.held().is_some());
                for i in 1..=4 {
                    let f = i as f32 / 4.0;
                    sim.move_to(from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
                    sim.tick(30);
                }
                sim.release();
                format!("drag {from:?} to {to:?}")
            }
            6 => {
                let (x, y) = rng.at();
                let dy = rng.upto(7) as f32 - 3.0;
                sim.wheel(x, y, dy);
                format!("wheel {x} {y} {dy}")
            }
            7 => {
                let named = *rng.pick(&KEYS);
                sim.key(named);
                format!("key {named:?}")
            }
            8 => {
                let text = rng.pick(&["a", "1", " ", "\u{1f600}", "tomorrow 9", "/", "ä"]).to_string();
                sim.type_text(&text);
                format!("type {text:?}")
            }
            9 => {
                let (x, y) = rng.at();
                sim.right_click(x, y);
                format!("rclick {x} {y}")
            }
            10 => {
                let page = *rng.pick(&PAGES);
                let line = format!("open {page}");
                sim.dispatch(Msg::Ipc(uxivil_model::ipc::parse(&line).expect("a page the shell knows")));
                line
            }
            11 => {
                let on = rng.upto(2) == 0;
                sim.dispatch(Msg::Ipc(uxivil_model::ipc::parse(if on { "edit on" } else { "edit off" }).expect("the editor")));
                format!("edit {on}")
            }
            12 => {
                let msg = match rng.upto(4) {
                    0 => Msg::Notif(stubs::many_notifications(rng.upto(6) as u32)),
                    1 => Msg::Net(stubs::network()),
                    2 => Msg::Media(stubs::media()),
                    _ => Msg::Tray(stubs::tray()),
                };
                sim.dispatch(msg);
                "a feed arrives".to_string()
            }
            _ => {
                let ms = rng.upto(400);
                sim.tick(ms);
                format!("tick {ms}")
            }
        };
        sane(&sim, seed, step, &did);
        seen.insert(format!("{:?}/{}", sim.model.nav.view(), sim.model.drag.live));
        if step % 100 == 0 {
            sim.shot();
        }
    }
    sim.shot();
    assert!(seen.len() > 8, "the prodding really does get around the shell: {seen:?}");
    assert!(lifted > 0, "and picks something up along the way");
}
