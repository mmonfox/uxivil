use std::path::{Path, PathBuf};

pub fn promote(list: &mut Vec<String>, item: &str, max: usize) -> bool {
    if list.first().is_some_and(|f| f == item) {
        return false;
    }
    list.retain(|x| x != item);
    list.insert(0, item.to_string());
    list.truncate(max);
    true
}

pub fn promoted(list: &[String], item: &str, max: usize) -> Vec<String> {
    let mut out = list.to_vec();
    promote(&mut out, item, max);
    out
}

pub fn path(name: &str) -> PathBuf {
    crate::config::state_path(name)
}

pub fn load_at<F>(path: &Path, max: usize, keep: F) -> Vec<String>
where
    F: Fn(&str) -> Option<String>,
{
    std::fs::read_to_string(path).unwrap_or_default().lines().filter_map(&keep).take(max).collect()
}

pub async fn remember_at<F>(path: PathBuf, item: &str, max: usize, keep: F)
where
    F: Fn(&str) -> Option<String> + Send + 'static,
{
    let item = item.to_string();
    crate::store::update(path, move |text| {
        let mut list: Vec<String> = text.lines().filter_map(&keep).take(max).collect();
        promote(&mut list, &item, max);
        Some(list.join("\n"))
    })
    .await;
}

pub fn remember_soon_at<F>(path: PathBuf, item: &str, max: usize, keep: F)
where
    F: Fn(&str) -> Option<String> + Send + 'static,
{
    let item = item.to_string();
    crate::store::update_soon(path, move |text| {
        let mut list: Vec<String> = text.lines().filter_map(&keep).take(max).collect();
        promote(&mut list, &item, max);
        Some(list.join("\n"))
    });
}

pub fn remember_soon<F>(name: &str, item: &str, max: usize, keep: F)
where
    F: Fn(&str) -> Option<String> + Send + 'static,
{
    remember_soon_at(path(name), item, max, keep);
}

pub fn load_with<F>(name: &str, max: usize, keep: F) -> Vec<String>
where
    F: Fn(&str) -> Option<String>,
{
    load_at(&path(name), max, keep)
}

pub fn load(name: &str, max: usize) -> Vec<String> {
    load_with(name, max, |l| Some(l.to_string()))
}

pub async fn save(name: &str, list: &[String]) {
    crate::store::write(path(name), list.join("\n")).await;
}

pub async fn remember_with<F>(name: &str, item: &str, max: usize, keep: F)
where
    F: Fn(&str) -> Option<String> + Send + 'static,
{
    remember_at(path(name), item, max, keep).await;
}

pub async fn remember(name: &str, item: &str, max: usize) {
    remember_with(name, item, max, |l| Some(l.to_string())).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uxivil-mru-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("list")
    }

    fn clean(path: &Path) {
        let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    }

    #[test]
    fn promoting_moves_an_item_to_the_front_without_duplicating_it() {
        let mut list: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert!(promote(&mut list, "c", 10));
        assert_eq!(list, ["c", "a", "b"]);
        assert!(!promote(&mut list, "c", 10), "an item already at the front is not a change");
        assert_eq!(list, ["c", "a", "b"]);
    }

    #[test]
    fn a_list_never_grows_past_its_cap() {
        let mut list: Vec<String> = Vec::new();
        for i in 0..10 {
            promote(&mut list, &format!("{i}"), 3);
        }
        assert_eq!(list, ["9", "8", "7"]);
    }

    #[tokio::test]
    async fn two_items_remembered_at_once_both_survive() {
        let path = scratch("race");
        let keep = |l: &str| Some(l.to_string());
        tokio::join!(remember_at(path.clone(), "first", 8, keep), remember_at(path.clone(), "second", 8, keep));
        let mut got = load_at(&path, 8, keep);
        got.sort();
        assert_eq!(got, ["first", "second"], "a read-modify-write under the store gate never loses the other writer");
        clean(&path);
    }

    #[tokio::test]
    async fn a_remembered_list_keeps_only_what_the_filter_admits() {
        let path = scratch("filter");
        let keep = |l: &str| (l != "drop").then(|| l.to_string());
        crate::store::write(path.clone(), "keep\ndrop".into()).await;
        remember_at(path.clone(), "fresh", 8, keep).await;
        assert_eq!(load_at(&path, 8, keep), ["fresh", "keep"]);
        clean(&path);
    }

    #[tokio::test]
    async fn remembering_the_same_item_twice_leaves_one_copy_at_the_front() {
        let path = scratch("twice");
        let keep = |l: &str| Some(l.to_string());
        remember_at(path.clone(), "a", 8, keep).await;
        remember_at(path.clone(), "b", 8, keep).await;
        remember_at(path.clone(), "a", 8, keep).await;
        assert_eq!(load_at(&path, 8, keep), ["a", "b"]);
        clean(&path);
    }
}
