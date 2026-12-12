use super::{App, RECENT_MAX};

pub use crate::fuzzy::score;

pub fn search<'a>(apps: &'a [App], recent: &[String], query: &str, limit: usize) -> Vec<&'a App> {
    let mut scored: Vec<(u32, usize, &App)> = apps
        .iter()
        .filter_map(|a| {
            let s = score(&a.name, &a.comment, query, true)?;
            let r = recent.iter().position(|id| *id == a.id).map(|p| RECENT_MAX - p).unwrap_or(0);
            Some((s, r, a))
        })
        .collect();
    scored.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then_with(|| a.2.name.to_lowercase().cmp(&b.2.name.to_lowercase())));
    scored.into_iter().take(limit).map(|(_, _, a)| a).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, comment: &str) -> App {
        App { id: name.to_lowercase(), name: name.into(), comment: comment.into(), exec: name.to_lowercase(), terminal: false, icon: String::new(), wm_class: String::new(), icon_path: None, icon_rgba: None, mimes: Vec::new() }
    }

    #[test]
    fn prefix_beats_word_beats_substring_beats_subsequence() {
        let apps = vec![app("Firefox", ""), app("Text Editor", "fire"), app("Refire", ""), app("Fine Ruler", ""), app("Files", "")];
        let hits: Vec<&str> = search(&apps, &[], "fir", 10).iter().map(|a| a.name.as_str()).collect();
        assert_eq!(hits, ["Firefox", "Refire", "Fine Ruler", "Text Editor"]);
    }

    #[test]
    fn word_prefix_ranks_above_substring() {
        let apps = vec![app("Kate", ""), app("Skate", ""), app("Image Viewer", "")];
        let hits: Vec<&str> = search(&apps, &[], "ka", 10).iter().map(|a| a.name.as_str()).collect();
        assert_eq!(hits, ["Kate", "Skate"]);
    }

    #[test]
    fn empty_query_lists_recent_first_then_alphabetical() {
        let apps = vec![app("Zed", ""), app("Alpha", ""), app("Mid", "")];
        let hits: Vec<&str> = search(&apps, &["mid".into(), "zed".into()], "", 10).iter().map(|a| a.name.as_str()).collect();
        assert_eq!(hits, ["Mid", "Zed", "Alpha"]);
    }

    #[test]
    fn limit_and_case() {
        let apps = vec![app("A1", ""), app("A2", ""), app("A3", "")];
        assert_eq!(search(&apps, &[], "A", 2).len(), 2);
        assert_eq!(search(&apps, &[], "a", 5).len(), 3);
    }

}
