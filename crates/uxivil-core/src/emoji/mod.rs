mod data;
mod raster;

pub use data::GROUPS;
pub use raster::{raster, Bitmap};

pub const RECENT_MAX: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emoji {
    pub glyph: &'static str,
    pub name: &'static str,
}

pub struct Group {
    pub label: &'static str,
    pub items: &'static [Emoji],
}

pub struct Shelf {
    pub label: &'static str,
    pub items: Vec<&'static Emoji>,
}

pub fn shelves() -> &'static [Shelf] {
    static SHELVES: std::sync::OnceLock<Vec<Shelf>> = std::sync::OnceLock::new();
    SHELVES.get_or_init(|| {
        GROUPS
            .iter()
            .map(|g| Shelf { label: g.label, items: g.items.iter().filter(|e| raster::renders(e.glyph)).collect() })
            .filter(|s| !s.items.is_empty())
            .collect()
    })
}

pub fn title(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn group_of(glyph: &str) -> Option<&'static str> {
    GROUPS.iter().find(|g| g.items.iter().any(|e| e.glyph == glyph)).map(|g| g.label)
}

pub fn search(query: &str, recents: &[String], limit: usize) -> Vec<&'static Emoji> {
    let mut scored: Vec<(u32, usize, &'static Emoji)> = shelves()
        .iter()
        .flat_map(|g| g.items.iter().map(move |e| (g.label, *e)))
        .filter_map(|(group, item)| {
            let s = crate::fuzzy::score(item.name, group, query, true)?;
            let r = recents.iter().position(|g| g == item.glyph).map(|p| RECENT_MAX - p).unwrap_or(0);
            Some((s, r, item))
        })
        .collect();
    scored.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then_with(|| a.2.name.cmp(b.2.name)));
    scored.into_iter().take(limit).map(|(_, _, e)| e).collect()
}

pub fn all() -> impl Iterator<Item = &'static Emoji> {
    shelves().iter().flat_map(|g| g.items.iter().copied())
}

pub fn find(glyph: &str) -> Option<&'static Emoji> {
    all().find(|e| e.glyph == glyph)
}

pub fn available() -> bool {
    let Ok(out) = std::process::Command::new("fc-match").args(["-f", "%{file}", "Noto Color Emoji"]).output() else {
        return false;
    };
    String::from_utf8_lossy(&out.stdout).contains("Emoji")
}

const RECENT: &str = "emoji";

fn known(line: &str) -> Option<String> {
    find(line).map(|_| line.to_string())
}

pub fn promote(list: &[String], glyph: &str) -> Vec<String> {
    crate::mru::promoted(list, glyph, RECENT_MAX)
}

pub fn recent() -> Vec<String> {
    crate::mru::load_with(RECENT, RECENT_MAX, known)
}

pub fn remember(glyph: &str) {
    crate::mru::remember_soon(RECENT, glyph, RECENT_MAX, known);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_appears_once_and_carries_a_name() {
        let mut seen: Vec<&str> = Vec::new();
        for item in all() {
            assert!(!item.name.is_empty(), "{} has no name", item.glyph);
            assert!(!seen.contains(&item.glyph), "{} twice", item.glyph);
            seen.push(item.glyph);
        }
        assert!(seen.len() > 1500, "{}", seen.len());
        assert!(GROUPS.iter().all(|g| !g.items.is_empty()));
    }

    #[test]
    fn a_pick_moves_to_the_front_of_the_recents_without_repeating() {
        let list: Vec<String> = ["🔥", "☕", "🎉"].iter().map(|s| s.to_string()).collect();
        assert_eq!(promote(&list, "☕"), vec!["☕", "🔥", "🎉"]);
        assert_eq!(promote(&list, "🐱"), vec!["🐱", "🔥", "☕", "🎉"]);
        let long: Vec<String> = all().take(RECENT_MAX).map(|e| e.glyph.to_string()).collect();
        let after = promote(&long, "🏆");
        assert_eq!(after.len(), RECENT_MAX);
        assert_eq!(after[0], "🏆");
    }

    #[test]
    fn a_name_reads_as_a_sentence_in_a_hint() {
        assert_eq!(title("grinning face"), "Grinning face");
        assert_eq!(title("flag: Lithuania"), "Flag: Lithuania");
        assert_eq!(title("ZZZ"), "ZZZ");
        assert_eq!(title(""), "");
    }

    #[test]
    fn a_stored_glyph_that_is_no_longer_listed_is_dropped() {
        assert!(find("🔥").is_some());
        assert!(find("no such glyph").is_none());
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn a_name_match_ranks_above_a_group_match() {
        let hits = search("fire", &[], 10);
        assert_eq!(hits.first().map(|e| e.glyph), Some("🔥"));
        let food = search("food", &[], 8);
        assert!(food.iter().any(|e| e.name.contains("food")), "a name match is missing");
        assert!(food.iter().any(|e| group_of(e.glyph) == Some("Food & Drink")), "the group is missing");
        let named = food.iter().position(|e| e.name.contains("food")).unwrap();
        let grouped = food.iter().position(|e| !e.name.contains("food")).unwrap_or(food.len());
        assert!(named < grouped, "a group match outranked a name match");
    }

    #[test]
    fn an_empty_query_lists_recents_first() {
        let recents = vec!["🏆".to_string(), "🐱".to_string()];
        let hits = search("", &recents, 4);
        assert_eq!(hits[0].glyph, "🏆");
        assert_eq!(hits[1].glyph, "🐱");
    }

    #[test]
    fn a_query_that_matches_nothing_returns_nothing() {
        assert!(search("zzzzqq", &[], 10).is_empty());
    }

    #[test]
    fn the_limit_caps_the_hits() {
        assert_eq!(search("", &[], 12).len(), 12);
    }
}

#[cfg(test)]
mod shelf_tests {
    use super::*;

    #[test]
    fn only_glyphs_the_font_can_draw_are_shelved() {
        if raster::font_path().is_none() {
            return;
        }
        let shown: usize = shelves().iter().map(|s| s.items.len()).sum();
        let listed: usize = GROUPS.iter().map(|g| g.items.len()).sum();
        assert!(shown > 1000, "{shown} of {listed}");
        assert!(shown <= listed);
        assert!(shelves().iter().all(|s| s.items.iter().all(|e| raster::renders(e.glyph))));
    }
}
