pub fn score(name: &str, extra: &str, query: &str, scattered: bool) -> Option<u32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let n = name.to_lowercase();
    if n == q {
        return Some(1000);
    }
    if n.starts_with(&q) {
        return Some(900 - n.len().min(100) as u32);
    }
    if words(&n).any(|w| w.starts_with(&q)) {
        return Some(800 - n.len().min(100) as u32);
    }
    if n.contains(&q) {
        return Some(700 - n.len().min(100) as u32);
    }
    if scattered && is_subsequence(&q, &n) {
        return Some(500 - n.len().min(100) as u32);
    }
    let e = extra.to_lowercase();
    if words(&e).any(|w| w.starts_with(&q)) {
        return Some(300);
    }
    if e.contains(&q) {
        return Some(200);
    }
    None
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric())
}

fn is_subsequence(needle: &str, hay: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().all(|c| it.any(|h| h == c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_beats_a_word_beats_a_substring_beats_a_subsequence() {
        let q = "fir";
        let prefix = score("Firefox", "", q, true).unwrap();
        let word = score("Mozilla Firefox", "", q, true).unwrap();
        let substring = score("Refire", "", q, true).unwrap();
        let subsequence = score("Fine Ruler", "", q, true).unwrap();
        assert!(prefix > word && word > substring && substring > subsequence);
        assert!(score("Kate", "", q, true).is_none());
    }

    #[test]
    fn letters_scattered_across_a_title_match_only_where_scattered_matches_are_asked_for() {
        let title = "• Discord | #general | Late Night Club Den — Mozilla Firefox";
        assert!(score(title, "firefox", "claude", true).is_some(), "c-l-a-u-d-e can be picked out of it");
        assert_eq!(score(title, "firefox", "claude", false), None, "but nobody would call that a match for a window");
        assert!(score("Claude", "com.anthropic.Claude", "claude", false).is_some());
        assert!(score("~/proj", "foot", "foot", false).is_some(), "the class still finds a window whose title says nothing");
    }

    #[test]
    fn the_extra_field_matches_last() {
        let name = score("food", "", "food", true).unwrap();
        let extra = score("pizza", "food", "food", true).unwrap();
        assert!(name > extra);
        assert_eq!(score("anything", "", "", true), Some(0));
    }
}
