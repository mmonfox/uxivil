pub trait Named: Copy + PartialEq + 'static {
    const ALL: &'static [Self];

    fn name(self) -> &'static str;
    fn parse(s: &str) -> Option<Self>;

    fn default_on(self, _saved: bool) -> bool {
        true
    }

    fn keeps_one(self) -> bool {
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordered<T> {
    order: Vec<(T, bool)>,
}

impl<T: Named> Default for Ordered<T> {
    fn default() -> Self {
        Self::from_names(&[])
    }
}

impl<T: Named> Ordered<T> {
    pub fn from_names(names: &[String]) -> Self {
        let mut order: Vec<(T, bool)> = Vec::new();
        let saved = !names.is_empty();
        for n in names {
            let (raw, on) = match n.strip_prefix('-') {
                Some(x) => (x, false),
                None => (n.as_str(), true),
            };
            let Some(t) = T::parse(raw) else { continue };
            if !order.iter().any(|(x, _)| *x == t) {
                order.push((t, on));
            }
        }
        for t in T::ALL.iter().copied() {
            if !order.iter().any(|(x, _)| *x == t) {
                order.push((t, t.default_on(saved)));
            }
        }
        let mut out = Self { order };
        out.keep_one();
        out
    }

    fn keep_one(&mut self) {
        if self.order.iter().any(|(t, on)| *on && t.keeps_one()) {
            return;
        }
        if let Some((_, on)) = self.order.iter_mut().find(|(t, _)| t.keeps_one()) {
            *on = true;
        }
    }

    pub fn locked(&self, t: T) -> bool {
        t.keeps_one() && self.is_on(t) && self.order.iter().filter(|(x, on)| *on && x.keeps_one()).count() == 1
    }

    fn put(&mut self, t: T, to: impl FnOnce(&Self) -> usize) -> bool {
        let Some(at) = self.index(t) else { return false };
        let was = self.order.clone();
        let entry = self.order.remove(at);
        let to = to(self).min(self.order.len());
        self.order.insert(to, entry);
        self.order != was
    }

    pub fn none_on() -> Self {
        let names: Vec<String> = T::ALL.iter().map(|t| format!("-{}", t.name())).collect();
        Self::from_names(&names)
    }

    pub fn remove(&mut self, t: T) -> bool {
        let before = self.order.len();
        self.order.retain(|(x, _)| *x != t);
        self.keep_one();
        self.order.len() != before
    }

    pub fn admit(&mut self, members: &[T]) -> bool {
        let mut changed = false;
        for t in members {
            if !self.order.iter().any(|(x, _)| x == t) {
                self.order.push((*t, t.default_on(true)));
                changed = true;
            }
        }
        changed
    }

    pub fn names(&self) -> Vec<String> {
        self.order.iter().map(|(t, on)| if *on { t.name().to_string() } else { format!("-{}", t.name()) }).collect()
    }

    pub fn all(&self) -> impl Iterator<Item = (T, bool)> + '_ {
        self.order.iter().copied()
    }

    pub fn shown(&self) -> Vec<T> {
        self.order.iter().filter(|(_, on)| *on).map(|(t, _)| *t).collect()
    }

    pub fn hidden(&self) -> Vec<T> {
        self.order.iter().filter(|(_, on)| !*on).map(|(t, _)| *t).collect()
    }

    pub fn is_on(&self, t: T) -> bool {
        self.order.iter().any(|(x, on)| *x == t && *on)
    }

    pub fn index(&self, t: T) -> Option<usize> {
        self.order.iter().position(|(x, _)| *x == t)
    }

    pub fn shown_index(&self, t: T) -> Option<usize> {
        self.shown().iter().position(|x| *x == t)
    }

    pub fn toggle(&mut self, t: T) -> bool {
        self.set_on(t, !self.is_on(t))
    }

    pub fn set_on(&mut self, t: T, on: bool) -> bool {
        if !on && self.locked(t) {
            return false;
        }
        match self.order.iter_mut().find(|(x, _)| *x == t) {
            Some((_, cur)) if *cur != on => {
                *cur = on;
                true
            }
            _ => false,
        }
    }

    pub fn move_to(&mut self, t: T, to: usize) -> bool {
        self.put(t, |_| to)
    }

    pub fn move_before(&mut self, t: T, anchor: T) -> bool {
        if t == anchor || self.index(anchor).is_none() {
            return false;
        }
        self.put(t, |s| s.index(anchor).unwrap_or(s.order.len()))
    }

    pub fn move_to_end(&mut self, t: T) -> bool {
        self.put(t, |s| s.order.len())
    }
}

#[cfg(test)]
mod tests {
    use crate::blocks::{Block, Blocks};
    use crate::pill_items::{PillItem, PillItems};
    use crate::tiles::{Tile, Tiles};

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn tiles_blocks_and_pill_items_agree_on_the_shared_contract() {
        let mut t = Tiles::from_names(&s(&["power", "junk", "wifi"]));
        assert_eq!(Tiles::from_names(&t.names()), t);
        assert!(t.move_to(Tile::Wifi, 0));
        assert!(!t.move_to(Tile::Wifi, 0));
        assert!(t.move_to(Tile::Wifi, 9999));
        assert_eq!(t.index(Tile::Wifi), Some(Tile::NATIVE.len() - 1));
        assert!(t.set_on(Tile::Kb, true));
        assert!(!t.set_on(Tile::Kb, true));

        let mut b = Blocks::from_names(&s(&["media", "junk", "-tiles"]));
        assert_eq!(Blocks::from_names(&b.names()), b);
        assert!(!b.move_to(Block::Media, 0));
        assert!(b.move_to(Block::Media, 1));
        assert!(b.move_to(Block::Media, 9999));
        assert_eq!(b.index(Block::Media), Some(Block::NATIVE.len() - 1));
        assert!(b.set_on(Block::Tiles, true));
        assert!(!b.set_on(Block::Tiles, true));

        let mut p = PillItems::from_names(&s(&["battery", "junk", "-wifi"]));
        assert_eq!(PillItems::from_names(&p.names()), p);
        assert!(!p.move_to(PillItem::Battery, 0));
        assert!(p.move_to(PillItem::Battery, 1));
        assert!(p.move_before(PillItem::Apps, PillItem::Bell));
        assert_eq!(p.index(PillItem::Apps).map(|a| a + 1), p.index(PillItem::Bell), "move_before lands exactly in front of its anchor");
        assert!(!p.move_before(PillItem::Apps, PillItem::Apps));
        assert!(p.set_on(PillItem::Wifi, true));
        assert!(!p.set_on(PillItem::Wifi, true));
    }
}
