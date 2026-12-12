use std::sync::{Mutex, MutexGuard};

pub fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_poisoned_by_a_panic_elsewhere_still_hands_over_what_it_holds() {
        let m: Mutex<Vec<u32>> = Mutex::new(vec![1, 2, 3]);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut guard = held(&m);
            guard.push(4);
            panic!("something went wrong while it was held");
        }));
        assert!(caught.is_err());
        assert!(m.is_poisoned(), "the panic did poison it");
        assert_eq!(*held(&m), vec![1, 2, 3, 4], "and the next reader carries on with what is there rather than panicking too");
    }
}
