use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop {
    pub item: Item,
    row: usize,
    col: usize,
    span: usize,
}

impl Stop {
    fn centre(&self) -> f32 {
        self.col as f32 + self.span as f32 / 2.0
    }
}

fn level_of(b: Block) -> Option<Which> {
    match b {
        Block::Volume => Some(Which::Vol),
        Block::Mic => Some(Which::Mic),
        Block::Brightness => Some(Which::Bright),
        _ => None,
    }
}

impl Model {
    pub fn tile_press(&self, t: Tile) -> Option<Msg> {
        Some(match t {
            Tile::Wifi => Msg::SetWifi(!self.net.wifi_enabled),
            Tile::Bt => Msg::SetBt(!self.bt.powered),
            Tile::Air => Msg::SetAir(!self.air.on),
            Tile::Dnd => Msg::SetDnd(!self.notif.paused),
            Tile::Kb => {
                self.kb.layouts.get(self.kb.index)?;
                Msg::KbCycle
            }
            Tile::Night => Msg::SetNight(!self.radios.night),
            Tile::Shot => Msg::Screenshot,
            Tile::Record => Msg::Record(!self.rec.on),
            Tile::Pick => Msg::PickColor,
            Tile::Vpn => {
                let v = self.net.vpns.iter().find(|v| v.active).or_else(|| self.net.vpns.first())?;
                Msg::SetVpn(v.name.clone(), !v.active)
            }
            Tile::Power => Msg::Go(Page::Power),
            Tile::Wall => Msg::Go(Page::Wall),
            Tile::Emoji => Msg::Go(Page::Emoji),
            Tile::Settings => Msg::Go(Page::Settings),
            Tile::Files => Msg::Go(Page::Files),
            Tile::Caffeine => Msg::SetCaffeine(!self.caffeine.on),
            Tile::Clipboard => Msg::Go(Page::Clipboard),
            Tile::Timer => Msg::Go(Page::Timer),
            Tile::Profile => Msg::ProfileCycle,
            Tile::Script(name) => Msg::ScriptRun(name),
        })
    }

    pub fn tile_page(&self, t: Tile) -> Option<Msg> {
        match t {
            Tile::Wifi => Some(Msg::Go(Page::Wifi)),
            Tile::Bt => Some(Msg::Go(Page::Bt)),
            Tile::Dnd => Some(Msg::Go(Page::Notif)),
            Tile::Kb => Some(Msg::Go(Page::Kb)),
            Tile::Pick => Some(Msg::Go(Page::Color)),
            _ => None,
        }
    }

    pub fn dash_stops(&self) -> Vec<Stop> {
        let cols = self.tile_columns();
        let mut out = Vec::new();
        let mut row = 0;
        for b in self.shown_blocks() {
            match b {
                Block::Tiles => {
                    let shown: Vec<Tile> = self.shown_tiles().into_iter().filter(|t| self.tile_press(*t).is_some()).collect();
                    let mut it = shown.iter();
                    for spans in tiles::spans(shown.len(), cols) {
                        let mut col = 0;
                        for span in spans {
                            let Some(t) = it.next() else { break };
                            out.push(Stop { item: Item::Tile(*t), row, col, span });
                            col += span;
                        }
                        row += 1;
                    }
                }
                Block::Script(_) | Block::System => {}
                Block::Media if self.player().is_none() => {}
                b => {
                    out.push(Stop { item: Item::Block(b), row, col: 0, span: cols });
                    row += 1;
                }
            }
        }
        out
    }

    pub fn dash_focus(&self) -> Option<Item> {
        self.hover.stop.filter(|_| self.nav.at_root())
    }

    pub(super) fn dash_move(&mut self, step: Step, now: Instant, fx: &mut Vec<Effect>) {
        let stops = self.dash_stops();
        if stops.is_empty() {
            return;
        }
        self.island.touch(now);
        let at = self.dash_focus().and_then(|f| stops.iter().position(|s| s.item == f));
        let Some(i) = at else {
            self.hover.stop = Some(if matches!(step, Step::Up | Step::Prev) { stops[stops.len() - 1].item } else { stops[0].item });
            return;
        };
        let here = stops[i];
        if let (Item::Block(b), Step::Next | Step::Prev) = (here.item, step) {
            if self.dash_nudge(b, step == Step::Next, now, fx) {
                return;
            }
        }
        let next = match step {
            Step::Tab if self.run.mods.shift => (i + stops.len() - 1) % stops.len(),
            Step::Tab => (i + 1) % stops.len(),
            Step::Next => (i + 1).min(stops.len() - 1),
            Step::Prev => i.saturating_sub(1),
            Step::Down | Step::Up => {
                let rows = stops.last().map(|s| s.row + 1).unwrap_or(0);
                let row = match step {
                    Step::Down => (here.row + 1).min(rows - 1),
                    _ => here.row.saturating_sub(1),
                };
                stops
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.row == row)
                    .min_by(|(_, a), (_, b)| (a.centre() - here.centre()).abs().total_cmp(&(b.centre() - here.centre()).abs()))
                    .map(|(j, _)| j)
                    .unwrap_or(i)
            }
        };
        self.hover.stop = Some(stops[next].item);
    }

    fn dash_nudge(&mut self, b: Block, up: bool, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if b == Block::Media {
            let msg = if up { Msg::MediaNext } else { Msg::MediaPrev };
            self.handle(msg, now, fx);
            return true;
        }
        let Some(which) = level_of(b) else { return false };
        let was = match which {
            Which::Vol => self.audio.volume,
            Which::Mic => self.audio.mic.as_ref().map(|m| m.volume).unwrap_or(0),
            _ => self.backlight.percent,
        };
        let step = if up { VOL_STEP } else { -VOL_STEP };
        let pct = (was as i16 + step).clamp(0, 100) as u8;
        self.set_level(which, 0, pct);
        self.push(which, pct, now, fx);
        true
    }

    pub(super) fn dash_press(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let msg = match self.dash_focus() {
            Some(Item::Tile(t)) => self.tile_press(t),
            Some(Item::Block(Block::Volume)) => Some(Msg::ToggleMute),
            Some(Item::Block(Block::Mic)) => Some(Msg::ToggleMicMute),
            Some(Item::Block(Block::Media)) => Some(Msg::MediaPlayPause),
            _ => None,
        };
        if let Some(msg) = msg {
            self.handle(msg, now, fx);
        }
    }
}
