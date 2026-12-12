use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug, Clone)]
pub struct Bank<K, M> {
    items: Vec<(K, M)>,
    slots: HashMap<K, usize>,
}

impl<K: Copy + Eq + Hash, M> Bank<K, M> {
    pub fn new() -> Self {
        Self { items: Vec::new(), slots: HashMap::new() }
    }

    pub fn from_keys(keys: impl IntoIterator<Item = K>, mut make: impl FnMut(K) -> M) -> Self {
        let mut bank = Self::new();
        for k in keys {
            bank.set(k, make(k));
        }
        bank
    }

    pub fn get(&self, key: K) -> Option<&M> {
        self.slots.get(&key).map(|i| &self.items[*i].1)
    }

    pub fn get_mut(&mut self, key: K) -> Option<&mut M> {
        self.slots.get(&key).map(|i| &mut self.items[*i].1)
    }

    fn push(&mut self, key: K, value: M) {
        self.slots.insert(key, self.items.len());
        self.items.push((key, value));
    }

    pub fn set(&mut self, key: K, value: M) {
        match self.get_mut(key) {
            Some(slot) => *slot = value,
            None => self.push(key, value),
        }
    }

    pub fn entry(&mut self, key: K, make: impl FnOnce() -> M) -> &mut M {
        if self.get(key).is_none() {
            self.push(key, make());
        }
        self.get_mut(key).expect("just inserted")
    }

    fn keep(&mut self, keep: impl FnMut(&(K, M)) -> bool) {
        let before = self.items.len();
        self.items.retain(keep);
        if self.items.len() != before {
            self.slots = self.items.iter().enumerate().map(|(i, (k, _))| (*k, i)).collect();
        }
    }

    pub fn remove(&mut self, key: K) {
        self.keep(|(k, _)| *k != key);
    }

    pub fn iter(&self) -> impl Iterator<Item = &(K, M)> {
        self.items.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut (K, M)> {
        self.items.iter_mut()
    }

    pub fn keys(&self) -> impl Iterator<Item = K> + '_ {
        self.items.iter().map(|(k, _)| *k)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn step(&mut self, mut f: impl FnMut(K, &mut M)) {
        for (k, m) in &mut self.items {
            f(*k, m);
        }
    }

    pub fn rescale(&mut self, mut f: impl FnMut(&mut M)) {
        for (_, m) in &mut self.items {
            f(m);
        }
    }

    pub fn active(&self, mut pred: impl FnMut(&M) -> bool) -> bool {
        self.items.iter().any(|(_, m)| pred(m))
    }

    pub fn retire(&mut self, mut settled_off: impl FnMut(K, &M) -> bool) {
        self.keep(|(k, m)| !settled_off(*k, m));
    }
}

impl<K: Copy + Eq + Hash, M> Default for Bank<K, M> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Anim;
    use std::time::{Duration, Instant};

    fn at(ms: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
    }

    #[test]
    fn step_advances_every_entry() {
        let mut b: Bank<u8, Anim> = Bank::from_keys([1, 2], |_| Anim::new(100, 100));
        b.get_mut(1).unwrap().set(true, at(0));
        b.get_mut(2).unwrap().set(true, at(0));
        b.step(|_, a| { a.step(at(50)); });
        assert!(b.get(1).unwrap().k() > 0.0 && b.get(1).unwrap().k() < 1.0);
        assert!(b.get(2).unwrap().k() > 0.0 && b.get(2).unwrap().k() < 1.0);
    }

    #[test]
    fn active_reports_any_entry_still_travelling() {
        let mut b: Bank<u8, Anim> = Bank::from_keys([1, 2], |_| Anim::new(100, 100));
        assert!(!b.active(|a| a.active()));
        b.get_mut(1).unwrap().set(true, at(0));
        assert!(b.active(|a| a.active()));
    }

    #[test]
    fn rescale_mid_flight_keeps_progress_instead_of_resetting() {
        let mut b: Bank<u8, Anim> = Bank::from_keys([1], |_| Anim::new(100, 100));
        b.get_mut(1).unwrap().set(true, at(0));
        b.step(|_, a| { a.step(at(50)); });
        let mid = b.get(1).unwrap().k();
        assert!(mid > 0.0 && mid < 1.0);
        b.rescale(|a| a.rescale(200, 200));
        assert_eq!(b.get(1).unwrap().k(), mid, "rescaling must not restart the animation");
        assert!(b.active(|a| a.active()));
    }

    #[test]
    fn retire_removes_settled_off_keys_and_keeps_the_rest() {
        let mut b: Bank<u8, Anim> = Bank::from_keys([1, 2], |_| Anim::new(0, 0));
        b.get_mut(1).unwrap().set(false, at(0));
        b.get_mut(2).unwrap().set(true, at(0));
        b.retire(|_, a| !a.target() && !a.active());
        assert!(b.get(1).is_none());
        assert!(b.get(2).is_some());
    }

    #[test]
    fn every_key_still_finds_its_own_value_after_others_leave() {
        let mut b: Bank<u32, u32> = Bank::from_keys(0..6, |k| k * 10);
        b.remove(1);
        b.retire(|k, _| k == 3);
        b.set(7, 70);
        assert_eq!(b.keys().collect::<Vec<_>>(), vec![0, 2, 4, 5, 7], "order survives");
        for k in [0, 2, 4, 5, 7] {
            assert_eq!(b.get(k), Some(&(k * 10)));
        }
        assert_eq!(b.get(1), None);
        assert_eq!(b.get(3), None);
    }
}
