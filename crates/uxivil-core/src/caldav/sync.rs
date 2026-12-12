use std::path::PathBuf;
use std::time::Duration;

use tokio::sync::watch;

use super::account::Account;
use super::dav::{self, href_of};
use crate::calendar::Ymd;
use crate::events::{self, Event};
use crate::xml::Node;

pub const REFRESH_EVERY: Duration = Duration::from_secs(600);
pub const RETRY_EVERY: Duration = Duration::from_secs(60);
pub const MONTHS_AHEAD: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    pub account: String,
    pub name: String,
    pub url: String,
    pub color: Option<String>,
    pub tag: Option<String>,
    pub events: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub account: String,
    pub list: Vec<Calendar>,
    pub error: Option<String>,
    pub writable: bool,
}

impl Status {
    pub fn names(&self) -> Vec<String> {
        self.list.iter().map(|c| c.name.clone()).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remote {
    pub accounts: Vec<Status>,
    pub syncing: bool,
}

impl Remote {
    pub fn calendars(&self) -> Vec<Calendar> {
        self.accounts.iter().flat_map(|a| a.list.iter().cloned()).collect()
    }

    pub fn writable(&self) -> Vec<Calendar> {
        self.accounts.iter().filter(|a| a.writable).flat_map(|a| a.list.iter().cloned()).collect()
    }
}

fn state_dir() -> PathBuf {
    crate::config::state_path("caldav")
}

pub use crate::config::cache_slug;

pub fn cache_path(url: &str, year: i32, month: u32) -> PathBuf {
    state_dir().join(format!("{}-{year}-{month:02}.ics", cache_slug(url)))
}

pub fn stamp(day: Ymd, end: bool) -> String {
    if end { crate::clock::stamp_utc(day, 23, 59, 59) } else { crate::clock::stamp_utc(day, 0, 0, 0) }
}

pub fn window(from: Ymd, to: Ymd) -> (String, String) {
    (stamp(crate::calendar::add_days(from, -1), false), stamp(crate::calendar::add_days(to, 1), true))
}

pub fn calendars_of(account: &str, home: &str, doc: &Node) -> Vec<Calendar> {
    let mut out = Vec::new();
    for response in doc.every("response") {
        let Some(href) = response.value("href") else { continue };
        let Some(kind) = response.find("resourcetype") else { continue };
        if !kind.has("calendar") {
            continue;
        }
        if let Some(set) = response.find("supported-calendar-component-set") {
            let comps = set.every("comp");
            if !comps.is_empty() && !comps.iter().any(|c| c.attr("name").is_some_and(|n| n.eq_ignore_ascii_case("VEVENT"))) {
                continue;
            }
        }
        let url = dav::join(home, href);
        let name = response.value("displayname").map(str::to_string).unwrap_or_else(|| {
            href.trim_end_matches('/').rsplit('/').next().unwrap_or("Calendar").to_string()
        });
        let color = response.value("calendar-color").map(|c| c.trim_start_matches('#').chars().take(6).collect()).map(|c: String| format!("#{c}"));
        let tag = response.value("getctag").or_else(|| response.value("sync-token")).map(str::to_string);
        out.push(Calendar { account: account.to_string(), name, url, color, tag, events: 0 });
    }
    out
}

pub fn ics_of(doc: &Node, cal: &Calendar) -> String {
    let mut out = String::new();
    for response in doc.every("response") {
        let Some(data) = response.value("calendar-data") else { continue };
        let href = response.value("href").map(|h| dav::join(&cal.url, h)).unwrap_or_default();
        out.push_str(&events::stamped_at(data, &cal.name, &href, response.value("getetag")));
    }
    out
}

pub async fn home_of(url: &str, user: &str, secret: &str) -> Result<String, String> {
    let root = dav::propfind(url, "0", "<d:current-user-principal/>");
    let doc = dav::talk(root, user.to_string(), secret.to_string()).await?;
    let principal = href_of(&doc, "current-user-principal").map(|h| dav::join(url, &h)).unwrap_or_else(|| url.to_string());
    let home_req = dav::propfind(&principal, "0", "<c:calendar-home-set/>");
    let doc = dav::talk(home_req, user.to_string(), secret.to_string()).await?;
    Ok(href_of(&doc, "calendar-home-set").map(|h| dav::join(&principal, &h)).unwrap_or(principal))
}

pub async fn list_calendars(account: &str, home: &str, user: &str, secret: &str) -> Result<Vec<Calendar>, String> {
    let list = dav::propfind(home, "1", "<d:resourcetype/><d:displayname/><ic:calendar-color/><cs:getctag/><c:supported-calendar-component-set/>");
    let doc = dav::talk(list, user.to_string(), secret.to_string()).await?;
    Ok(calendars_of(account, home, &doc))
}

async fn discover(account: &Account, secret: &str) -> Result<Vec<Calendar>, String> {
    let home = home_of(&account.url, &account.user, secret).await?;
    let found = list_calendars(&account.name, &home, &account.user, secret).await?;
    Ok(found.into_iter().filter(|c| account.wanted(&c.name)).collect())
}

async fn fetch(account: &Account, secret: &str, cal: &Calendar, year: i32, month: u32) -> Result<usize, String> {
    let (from, to) = events::month_range(year, month);
    let (since, until) = window(from, to);
    let req = dav::query(&cal.url, &since, &until);
    let doc = dav::talk(req, account.user.clone(), secret.to_string()).await?;
    let ics = ics_of(&doc, cal);
    let count = events::parse(&ics, from, to).len();
    crate::store::write(cache_path(&cal.url, year, month), ics).await;
    Ok(count)
}

pub fn months(year: i32, month: u32) -> Vec<(i32, u32)> {
    let mut out = vec![(year, month)];
    let mut cursor = (year, month);
    for _ in 0..MONTHS_AHEAD {
        cursor = if cursor.1 == 12 { (cursor.0 + 1, 1) } else { (cursor.0, cursor.1 + 1) };
        out.push(cursor);
    }
    let back = if month == 1 { (year - 1, 12) } else { (year, month - 1) };
    out.push(back);
    out
}

pub fn cached(year: i32, month: u32) -> Vec<Event> {
    let (from, to) = events::month_range(year, month);
    let Ok(entries) = std::fs::read_dir(state_dir()) else { return Vec::new() };
    let tail = format!("-{year}-{month:02}.ics");
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(&tail) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            out.extend(events::parse(&text, from, to));
        }
    }
    out
}

fn tags() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static TAGS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    TAGS.get_or_init(Default::default)
}

pub fn unchanged(url: &str, tag: Option<&str>, cached: bool) -> bool {
    let Some(tag) = tag else { return false };
    cached && crate::lock::held(tags()).get(url).is_some_and(|seen| seen == tag)
}

fn homes() -> &'static std::sync::Mutex<std::collections::HashMap<String, (String, String)>> {
    static HOMES: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, (String, String)>>> = std::sync::OnceLock::new();
    HOMES.get_or_init(Default::default)
}

fn note_targets(found: &[Calendar]) {
    let mut map = crate::lock::held(homes());
    for c in found {
        map.insert(c.name.clone(), (c.account.clone(), c.url.clone()));
    }
}

pub fn target_seen(calendar: &str) -> Option<(String, String)> {
    crate::lock::held(homes()).get(calendar).cloned()
}

pub async fn target_of(calendar: &str) -> Option<(Account, String)> {
    let accounts = super::account::load();
    if let Some((account, url)) = target_seen(calendar) {
        if let Some(a) = accounts.iter().find(|a| a.name == account && a.writable()) {
            return Some((a.clone(), url));
        }
    }
    for account in accounts.into_iter().filter(Account::writable) {
        let Some(secret) = account.secret() else { continue };
        let Ok(found) = discover(&account, &secret).await else { continue };
        note_targets(&found);
        if let Some(c) = found.iter().find(|c| c.name == calendar) {
            return Some((account.clone(), c.url.clone()));
        }
    }
    None
}

pub fn held_at(url: &str, href: &str) -> Option<(String, Option<String>)> {
    let head = cache_slug(url);
    std::fs::read_dir(state_dir())
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&head))
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .map(|text| (events::only(&text, href), events::tag_at(&text, href)))
        .find(|(found, _)| !found.is_empty())
}

pub async fn fresh_at(account: &super::account::Account, url: &str, href: &str) -> Option<(String, Option<String>)> {
    let secret = account.secret()?;
    let doc = dav::talk(dav::multiget(url, href), account.user.clone(), secret).await.ok()?;
    let response = doc.every("response").into_iter().find(|r| r.value("calendar-data").is_some())?;
    Some((events::unwrapped(response.value("calendar-data")?), response.value("getetag").map(str::to_string)))
}

pub async fn drop_cached(url: &str, href: &str) {
    let head = cache_slug(url);
    let Ok(entries) = std::fs::read_dir(state_dir()) else { return };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(&head) {
            continue;
        }
        let path = entry.path();
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let left = events::without(&text, href);
        if left != text {
            crate::store::write(path, left).await;
        }
    }
}

pub async fn put_cached(url: &str, name: &str, href: &str, vevent: &str, day: Ymd, tag: Option<&str>) {
    drop_cached(url, href).await;
    let path = cache_path(url, day.year, day.month);
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let block = events::stamped_at(&super::write::wrapped(vevent), name, href, tag);
    crate::store::write(path, format!("{text}{block}")).await;
}

pub fn forget(url: &str) {
    crate::lock::held(tags()).remove(url);
}

fn remember(url: &str, tag: Option<&str>) {
    if let Some(tag) = tag {
        crate::lock::held(tags()).insert(url.to_string(), tag.to_string());
    }
}

fn all_cached(url: &str, year: i32, month: u32) -> bool {
    months(year, month).into_iter().all(|(y, m)| cache_path(url, y, m).is_file())
}

fn one_calendar(account: &str, url: &str, events: usize, error: Option<String>) -> Status {
    Status {
        account: account.to_string(),
        list: vec![Calendar { account: account.to_string(), name: account.to_string(), url: url.to_string(), color: None, tag: None, events }],
        error,
        writable: false,
    }
}

async fn other_kind(account: &super::account::Account, year: i32, month: u32) -> Status {
    let (from, to) = events::month_range(year, month);
    if account.kind() == super::account::Kind::File {
        let text = std::fs::read_to_string(crate::calendars::expand_home(&account.file)).unwrap_or_default();
        let error = text.is_empty().then(|| "That file cannot be read".to_string());
        return one_calendar(&account.name, &account.file, events::parse(&text, from, to).len(), error);
    }
    match super::probe::fetch_ics(&account.ics).await {
        Ok(text) => {
            let count = events::parse(&text, from, to).len();
            crate::store::write(crate::calendars::ics_cache(&account.name), text).await;
            one_calendar(&account.name, &account.ics, count, None)
        }
        Err(e) => {
            let text = std::fs::read_to_string(crate::calendars::ics_cache(&account.name)).unwrap_or_default();
            one_calendar(&account.name, &account.ics, events::parse(&text, from, to).len(), Some(e))
        }
    }
}

pub async fn refresh(year: i32, month: u32) -> Remote {
    if !(1..=12).contains(&month) {
        return Remote::default();
    }
    let accounts = super::account::load();
    let networked = accounts.iter().any(|a| a.kind() != super::account::Kind::File);
    if accounts.is_empty() || (networked && !dav::available()) {
        return Remote::default();
    }
    let mut out = Remote { accounts: Vec::new(), syncing: false };
    for account in accounts {
        if account.kind() != super::account::Kind::CalDav {
            out.accounts.push(other_kind(&account, year, month).await);
            continue;
        }
        let Some(secret) = account.secret() else {
            out.accounts.push(Status { account: account.name.clone(), list: Vec::new(), error: Some(dav::NO_PASSWORD.into()), writable: true });
            continue;
        };
        let found = match discover(&account, &secret).await {
            Ok(list) => list,
            Err(e) => {
                out.accounts.push(Status { account: account.name.clone(), list: Vec::new(), error: Some(dav::friendly(&e)), writable: true });
                continue;
            }
        };
        note_targets(&found);
        let mut status = Status { account: account.name.clone(), list: found.clone(), error: None, writable: true };
        for (at, cal) in found.iter().enumerate() {
            if unchanged(&cal.url, cal.tag.as_deref(), all_cached(&cal.url, year, month)) {
                let (from, to) = events::month_range(year, month);
                status.list[at].events = events::parse(&std::fs::read_to_string(cache_path(&cal.url, year, month)).unwrap_or_default(), from, to).len();
                continue;
            }
            let mut ok = true;
            for (y, m) in months(year, month) {
                match fetch(&account, &secret, cal, y, m).await {
                    Ok(n) if (y, m) == (year, month) => status.list[at].events = n,
                    Ok(_) => {}
                    Err(e) => {
                        ok = false;
                        status.error = Some(dav::friendly(&e));
                    }
                }
            }
            if ok {
                remember(&cal.url, cal.tag.as_deref());
            }
        }
        out.accounts.push(status);
    }
    out
}

pub fn spawn(mut wanted: watch::Receiver<(i32, u32)>) -> watch::Receiver<Remote> {
    let (tx, rx) = watch::channel(Remote::default());
    tokio::spawn(async move {
        loop {
            let (year, month) = *wanted.borrow_and_update();
            if !(1..=12).contains(&month) {
                if wanted.changed().await.is_err() {
                    break;
                }
                continue;
            }
            tracing::debug!(year, month, "caldav sync");
            let out = refresh(year, month).await;
            tracing::debug!(accounts = out.accounts.len(), "caldav synced");
            for a in out.accounts.iter().filter(|a| a.error.is_some()) {
                tracing::warn!(account = %a.account, error = %a.error.as_deref().unwrap_or_default(), "a calendar account is not answering");
            }
            let again = out.accounts.iter().filter_map(|a| a.error.as_deref()).any(dav::may_pass);
            let quiet = out.accounts.is_empty();
            crate::poll::publish(&tx, out);
            if tx.is_closed() {
                break;
            }
            let wait = if !quiet && again { RETRY_EVERY } else { REFRESH_EVERY };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                changed = wanted.changed() => {
                    if changed.is_err() {
                        break;
                    }
                }
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml;

    #[test]
    fn a_calendar_listing_keeps_only_calendars_and_names_them() {
        let doc = xml::parse(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:ic="http://apple.com/ns/ical/">
                 <d:response><d:href>/dav/cal/user/</d:href><d:propstat><d:prop>
                   <d:resourcetype><d:collection/></d:resourcetype><d:displayname>home</d:displayname>
                 </d:prop></d:propstat></d:response>
                 <d:response><d:href>/dav/cal/user/work/</d:href><d:propstat><d:prop>
                   <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
                   <d:displayname>Work</d:displayname><ic:calendar-color>#FF5500FF</ic:calendar-color>
                 </d:prop></d:propstat></d:response>
                 <d:response><d:href>/dav/cal/user/private/</d:href><d:propstat><d:prop>
                   <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
                 </d:prop></d:propstat></d:response>
                 <d:response><d:href>/dav/cal/user/tasks/</d:href><d:propstat><d:prop>
                   <d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>Tasks</d:displayname>
                   <c:supported-calendar-component-set><c:comp name="VTODO"/></c:supported-calendar-component-set>
                 </d:prop></d:propstat></d:response>
               </d:multistatus>"#,
        )
        .expect("doc");
        let found = calendars_of("Fastmail", "https://dav.example/dav/cal/user/", &doc);
        assert_eq!(found.len(), 2, "the plain collection is not a calendar and a task list is not an event calendar");
        assert_eq!(found[0].name, "Work");
        assert_eq!(found[0].url, "https://dav.example/dav/cal/user/work/");
        assert_eq!(found[0].color.as_deref(), Some("#FF5500"), "the alpha suffix is trimmed");
        assert_eq!(found[1].name, "private", "an unnamed calendar falls back to its path");
        assert_eq!(found[1].account, "Fastmail");
    }

    #[test]
    fn a_radicale_home_listing_skips_the_principal_and_lists_its_calendars() {
        let doc = xml::parse(
            r#"<?xml version='1.0' encoding='utf-8'?><multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
                 <response><href>/user/</href><propstat><prop>
                   <resourcetype><collection/><principal/></resourcetype>
                 </prop><status>HTTP/1.1 200 OK</status></propstat></response>
                 <response><href>/user/private/</href><propstat><prop>
                   <resourcetype><collection/><C:calendar/></resourcetype><displayname>Private</displayname>
                 </prop><status>HTTP/1.1 200 OK</status></propstat></response>
                 <response><href>/user/shared/</href><propstat><prop>
                   <resourcetype><collection/><C:calendar/></resourcetype><displayname>Shared</displayname>
                 </prop><status>HTTP/1.1 200 OK</status></propstat></response>
                 <response><href>/user/partner/</href><propstat><prop>
                   <resourcetype><collection/><C:calendar/></resourcetype><displayname>Partner</displayname>
                 </prop><status>HTTP/1.1 200 OK</status></propstat></response>
               </multistatus>"#,
        )
        .expect("doc");
        let found = calendars_of("home", "https://cal.example.org/user/", &doc);
        assert_eq!(found.len(), 3, "the principal response is a collection but not a calendar and is skipped");
        assert_eq!(found[0].name, "Private");
        assert_eq!(found[0].url, "https://cal.example.org/user/private/");
        assert_eq!(found[1].name, "Shared");
        assert_eq!(found[1].url, "https://cal.example.org/user/shared/");
        assert_eq!(found[2].name, "Partner");
        assert_eq!(found[2].url, "https://cal.example.org/user/partner/");
    }

    #[test]
    fn every_calendar_data_block_of_a_report_lands_in_one_stream() {
        let doc = xml::parse(
            r#"<multistatus>
                 <response><href>/a.ics</href><propstat><prop><getetag>"1"</getetag>
                   <calendar-data>BEGIN:VEVENT
DTSTART:20260907T090000
SUMMARY:Stand up
END:VEVENT</calendar-data></prop></propstat></response>
                 <response><href>/b.ics</href><propstat><prop>
                   <calendar-data>BEGIN:VEVENT
DTSTART:20260908
SUMMARY:Ship it
END:VEVENT
</calendar-data></prop></propstat></response>
               </multistatus>"#,
        )
        .expect("doc");
        let cal = Calendar { account: "home".into(), name: "Work".into(), url: "https://cal.example.org/user/work/".into(), color: None, tag: None, events: 0 };
        let ics = ics_of(&doc, &cal);
        let (from, to) = events::month_range(2026, 9);
        let found = events::parse(&ics, from, to);
        assert_eq!(found.len(), 2, "{ics}");
        let up = found.iter().find(|e| e.summary == "Stand up").expect("stand up");
        assert_eq!(up.minute, Some(540));
        assert_eq!(up.calendar, "Work", "a cached event knows which calendar it came from");
        assert_eq!(up.href.as_deref(), Some("https://cal.example.org/a.ics"), "and its own address on the server");
        let ship = found.iter().find(|e| e.summary == "Ship it").expect("ship it");
        assert!(ship.minute.is_none());
        assert_eq!(ship.href.as_deref(), Some("https://cal.example.org/b.ics"));
        assert_eq!(events::tag_at(&ics, "https://cal.example.org/a.ics").as_deref(), Some("\"1\""), "what the server called that copy is kept: {ics}");
        assert_eq!(events::tag_at(&ics, "https://cal.example.org/b.ics"), None, "a server that sends no etag is not invented one");
    }

    #[test]
    fn a_time_range_covers_the_whole_shown_grid_with_a_day_of_slack_for_the_zone() {
        let (from, to) = events::month_range(2026, 9);
        assert_eq!(stamp(from, false), "20260831T000000Z");
        assert_eq!(stamp(to, true), "20261004T235959Z");
        assert_eq!(window(from, to), ("20260830T000000Z".to_string(), "20261005T235959Z".to_string()), "the range is asked for in UTC and the grid is a local one, so a day either side keeps the corner cells from falling outside it");
    }

    #[test]
    fn a_cache_file_is_named_per_calendar_and_month() {
        let a = cache_path("https://dav.example/cal/work/", 2026, 9);
        let b = cache_path("https://dav.example/cal/home/", 2026, 9);
        let c = cache_path("https://dav.example/cal/work/", 2026, 10);
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert!(a.to_string_lossy().ends_with("-2026-09.ics"));
        assert_eq!(a, cache_path("https://dav.example/cal/work/", 2026, 9), "the name is stable");
    }

    #[test]
    fn a_calendar_whose_tag_has_not_moved_is_not_fetched_again() {
        let url = "https://dav.example/cal/skip/";
        assert!(!unchanged(url, Some("tag-1"), true), "nothing is known yet");
        remember(url, Some("tag-1"));
        assert!(unchanged(url, Some("tag-1"), true), "the same tag with a full cache is a skip");
        assert!(!unchanged(url, Some("tag-2"), true), "a moved tag means refetch");
        assert!(!unchanged(url, Some("tag-1"), false), "a missing cache file means refetch");
        assert!(!unchanged(url, None, true), "a server without ctags is always refetched");
    }

    #[test]
    fn a_calendar_listing_carries_its_change_tag() {
        let doc = crate::xml::parse(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/">
                 <d:response><d:href>/cal/work/</d:href><d:propstat><d:prop>
                   <d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>Work</d:displayname>
                   <cs:getctag>"abc123"</cs:getctag>
                 </d:prop></d:propstat></d:response>
               </d:multistatus>"#,
        )
        .expect("doc");
        let found = calendars_of("a", "https://dav.example/", &doc);
        assert_eq!(found[0].tag.as_deref(), Some("\"abc123\""));
    }

    #[test]
    fn a_month_that_was_never_set_asks_the_server_for_nothing() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("rt");
        assert_eq!(rt.block_on(refresh(0, 0)), Remote::default());
        assert_eq!(rt.block_on(refresh(2026, 13)), Remote::default());
    }

    #[test]
    fn a_sync_covers_the_shown_month_with_a_neighbour_on_each_side() {
        assert_eq!(months(2026, 9), vec![(2026, 9), (2026, 10), (2026, 8)]);
        assert_eq!(months(2026, 12), vec![(2026, 12), (2027, 1), (2026, 11)]);
        assert_eq!(months(2026, 1), vec![(2026, 1), (2026, 2), (2025, 12)]);
    }
}
