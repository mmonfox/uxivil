use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

pub const PREFIX: &str = "script:";

pub fn intern(name: &str) -> &'static str {
    static POOL: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let pool = POOL.get_or_init(|| Mutex::new(HashSet::new()));
    let mut pool = uxivil_core::lock::held(pool);
    if let Some(found) = pool.get(name) {
        return found;
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    pool.insert(leaked);
    leaked
}

pub fn saved(id: &str) -> &'static str {
    intern(&format!("{PREFIX}{id}"))
}

pub fn id_of(name: &str) -> Option<&str> {
    name.strip_prefix(PREFIX).filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_named_once_and_answers_to_the_same_name_ever_after() {
        let a = saved("api-usage");
        let b = saved("api-usage");
        assert_eq!(a, b);
        assert!(std::ptr::eq(a, b), "the same name is the same string, so it can be compared and copied for free");
        assert_eq!(a, "script:api-usage", "and it is written in the state file exactly as it reads");
        assert_eq!(id_of(a), Some("api-usage"));
        assert_ne!(saved("other"), a);
    }

    #[test]
    fn only_a_prefixed_name_with_something_after_it_is_a_script() {
        assert_eq!(id_of("wifi"), None);
        assert_eq!(id_of("script:"), None);
        assert_eq!(id_of("script:x"), Some("x"));
    }
}
