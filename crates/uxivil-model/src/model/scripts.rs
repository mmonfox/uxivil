use super::*;

use crate::blocks::Block;
use crate::scripts::saved;
use uxivil_core::scripts::{Kind, Script};

impl Model {
    pub fn script_of(&self, name: &str) -> Option<&Script> {
        let id = crate::scripts::id_of(name)?;
        self.scripts.items.iter().find(|s| s.id == id)
    }

    pub fn script_tiles(&self) -> Vec<Tile> {
        self.scripts.items.iter().filter(|s| s.kind == Kind::Action).map(|s| Tile::Script(saved(&s.id))).collect()
    }

    pub fn script_blocks(&self) -> Vec<Block> {
        self.scripts.items.iter().filter(|s| s.kind == Kind::Widget).map(|s| Block::Script(saved(&s.id))).collect()
    }

    pub fn script_groups(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for s in &self.scripts.items {
            let group = s.group.trim();
            if group.is_empty() {
                continue;
            }
            let group = crate::scripts::intern(group);
            if !out.contains(&group) {
                out.push(group);
            }
        }
        out.sort_unstable();
        out
    }

    pub fn item_group(&self, item: Item) -> Option<&'static str> {
        let name = match item {
            Item::Tile(t) => t.script()?,
            Item::Block(b) => b.script()?,
            Item::Pill(_) => return None,
        };
        let group = self.script_of(name)?.group.trim();
        (!group.is_empty()).then(|| crate::scripts::intern(group))
    }

    pub fn item_label(&self, item: Item) -> String {
        let named = match item {
            Item::Tile(t) => t.script().and_then(|n| self.script_of(n)),
            Item::Block(b) => b.script().and_then(|n| self.script_of(n)),
            Item::Pill(_) => None,
        };
        match named {
            Some(s) => s.label.clone(),
            None => match item {
                Item::Tile(t) => t.label().to_string(),
                Item::Block(b) => b.label().to_string(),
                Item::Pill(i) if i.dash().is_some() && i.dash() == self.unmade_board() => "New dashboard".to_string(),
                Item::Pill(i) => i.label().to_string(),
            },
        }
    }

    pub(super) fn scripts_sample(&mut self, sample: uxivil_core::scripts::Scripts, now: Instant) {
        if self.scripts == sample {
            return;
        }
        self.scripts = sample;
        let tiles = self.script_tiles();
        let blocks = self.script_blocks();
        self.tiles.admit(&tiles);
        self.drag.boards.admit(&blocks);
        let a = self.run.anim_scale;
        let items: Vec<Item> = tiles.iter().copied().map(Item::Tile).chain(blocks.iter().copied().map(Item::Block)).collect();
        self.drag.admit(&items, a);
        self.edit.admit(&tiles, a);
        self.layout_admit(now);
        self.island.touch(now);
    }

    pub(super) fn script_run(&mut self, name: &'static str, now: Instant, fx: &mut Vec<Effect>) {
        let Some(path) = self.script_of(name).map(|s| s.path.clone()) else { return };
        fx.push(Effect::Run(Action::RunScript(path)));
        self.island.touch(now);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayCell {
    pub date: uxivil_core::calendar::Ymd,
    pub count: u32,
    pub level: u8,
}

impl DayCell {
    pub fn said(&self) -> String {
        let month = uxivil_core::calendar::MONTHS[(self.date.month.clamp(1, 12) - 1) as usize];
        format!("{} {month} · {}", self.date.day, self.count)
    }
}

pub fn day_weeks(days: &[u32], last: uxivil_core::calendar::Ymd, weeks: usize) -> Vec<[Option<DayCell>; 7]> {
    use uxivil_core::calendar::{add_days, weekday};
    let back = weekday(last.year, last.month, last.day) as i64 + 7 * weeks.saturating_sub(1) as i64;
    let count_at = |ago: i64| usize::try_from(days.len() as i64 - 1 - ago).ok().and_then(|i| days.get(i)).copied().unwrap_or(0);
    let shown: Vec<u32> = (0..=back).map(count_at).collect();
    let level = quartiles(&shown);
    (0..weeks as i64)
        .map(|week| {
            std::array::from_fn(|row| {
                let ago = back - 7 * week - row as i64;
                (ago >= 0).then(|| {
                    let count = count_at(ago);
                    DayCell { date: add_days(last, -ago as i32), count, level: level(count) }
                })
            })
        })
        .collect()
}

fn quartiles(counts: &[u32]) -> impl Fn(u32) -> u8 {
    let mut lit: Vec<u32> = counts.iter().copied().filter(|&c| c > 0).collect();
    lit.sort_unstable();
    let edges: [u32; 3] = std::array::from_fn(|k| lit.get((lit.len() * (k + 1) / 4).saturating_sub(1)).copied().unwrap_or(0));
    move |count| if count == 0 { 0 } else { 1 + edges.iter().filter(|&&edge| count > edge).count() as u8 }
}
