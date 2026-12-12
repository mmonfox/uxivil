use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;

use iced::widget::image::Handle;
use uxivil_core::apps::Icon;

pub struct Pictures<K>(RefCell<HashMap<K, (Icon, Handle)>>);

impl<K> Default for Pictures<K> {
    fn default() -> Self {
        Self(RefCell::new(HashMap::new()))
    }
}

impl<K: Hash + Eq + Clone> Pictures<K> {
    pub fn handle(&self, key: &K, icon: &Icon) -> Handle {
        if let Some((held, h)) = self.0.borrow().get(key) {
            if held == icon {
                return h.clone();
            }
        }
        let h = Handle::from_rgba(icon.w, icon.h, icon.rgba.clone());
        self.0.borrow_mut().insert(key.clone(), (icon.clone(), h.clone()));
        h
    }

    pub fn keep(&self, alive: impl Fn(&K) -> bool) {
        self.0.borrow_mut().retain(|k, _| alive(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(v: u8) -> Icon {
        Icon { w: 1, h: 1, rgba: vec![v, v, v, 255] }
    }

    #[test]
    fn one_key_hands_back_one_handle_until_its_picture_changes() {
        let p: Pictures<u32> = Pictures::default();
        let first = p.handle(&7, &icon(1));
        assert_eq!(p.handle(&7, &icon(1)).id(), first.id(), "the same picture is uploaded once");
        assert_ne!(p.handle(&7, &icon(2)).id(), first.id(), "a new picture under the same key replaces the old one");
        p.keep(|k| *k != 7);
        assert_ne!(p.handle(&7, &icon(2)).id(), first.id());
        assert!(p.0.borrow().len() == 1);
    }
}
