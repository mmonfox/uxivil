#[derive(Debug, Clone)]
pub struct Leaving<K, T> {
    items: Vec<(K, T)>,
}

impl<K, T> Default for Leaving<K, T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<K: PartialEq, T> Leaving<K, T> {
    pub fn enter(&mut self, key: K, value: T) {
        if !self.items.iter().any(|(k, _)| *k == key) {
            self.items.push((key, value));
        }
    }

    pub fn sweep(&mut self, mut alive: impl FnMut(&K) -> bool) {
        self.items.retain(|(k, _)| alive(k));
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.items.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.items.iter().map(|(_, v)| v)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.items.iter_mut().map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = &(K, T)> {
        self.items.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entering_the_same_key_twice_keeps_the_first_value() {
        let mut l: Leaving<u32, &str> = Leaving::default();
        l.enter(1, "a");
        l.enter(1, "b");
        assert_eq!(l.values().collect::<Vec<_>>(), vec![&"a"]);
    }

    #[test]
    fn sweeping_drops_what_is_no_longer_alive_and_keeps_the_rest() {
        let mut l: Leaving<u32, &str> = Leaving::default();
        l.enter(1, "a");
        l.enter(2, "b");
        l.sweep(|k| *k != 1);
        assert_eq!(l.keys().collect::<Vec<_>>(), vec![&2]);
    }

    #[test]
    fn values_mut_lets_every_entry_be_corrected_in_place() {
        let mut l: Leaving<u32, usize> = Leaving::default();
        l.enter(1, 5);
        l.enter(2, 9);
        for v in l.values_mut() {
            *v += 1;
        }
        assert_eq!(l.values().copied().collect::<Vec<_>>(), vec![6, 10]);
    }

    #[test]
    fn an_empty_bank_is_empty_and_sweeping_it_is_a_no_op() {
        let mut l: Leaving<u32, &str> = Leaving::default();
        assert!(l.is_empty());
        l.sweep(|_| false);
        assert!(l.is_empty());
    }
}
