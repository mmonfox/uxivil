use super::account::Account;
use super::dav;
use super::sync;

pub fn event_url(calendar: &str, uid: &str) -> String {
    let base = calendar.trim_end_matches('/');
    let safe: String = uid.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.@".contains(c) { c } else { '-' }).collect();
    format!("{base}/{safe}.ics")
}

pub fn wrapped(vevent: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//uxivil//calendar//EN\r\nCALSCALE:GREGORIAN\r\n{vevent}END:VCALENDAR\r\n")
}

pub const CLASH: &str = "the server's copy moved on";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    pub body: String,
    pub tag: Option<String>,
}

pub async fn put_at(account: &Account, calendar: &str, url: &str, vevent: &str) -> Result<Option<String>, String> {
    put_matching(account, calendar, url, vevent, None).await
}

pub async fn put_matching(account: &Account, calendar: &str, url: &str, vevent: &str, tag: Option<&str>) -> Result<Option<String>, String> {
    let secret = account.secret().ok_or_else(|| "no password".to_string())?;
    let req = dav::put_matching(url, wrapped(vevent), tag.map(str::to_string));
    let answer = dav::answered(req, account.user.clone(), secret).await.map_err(|e| match dav::clashed(&e) {
        true => CLASH.to_string(),
        false => dav::friendly(&e),
    })?;
    sync::forget(calendar);
    Ok(answer.etag)
}

pub async fn rewrite(account: &Account, calendar: &str, href: &str, edit: impl Fn(&str) -> Option<String>) -> Result<Option<Written>, String> {
    let held = match sync::held_at(calendar, href) {
        Some(held) => Some(held),
        None => sync::fresh_at(account, calendar, href).await,
    };
    let (text, tag) = held.unwrap_or_default();
    let Some(body) = edit(&text) else { return Ok(None) };
    match put_matching(account, calendar, href, &body, tag.as_deref()).await {
        Err(said) if said == CLASH => (),
        other => return other.map(|tag| Some(Written { body, tag })),
    }
    let (text, tag) = sync::fresh_at(account, calendar, href).await.ok_or_else(|| CLASH.to_string())?;
    let body = edit(&text).ok_or_else(|| CLASH.to_string())?;
    put_matching(account, calendar, href, &body, tag.as_deref()).await.map(|tag| Some(Written { body, tag }))
}

pub async fn put_event(account: &Account, calendar: &str, uid: &str, vevent: &str) -> Result<Option<String>, String> {
    put_at(account, calendar, &event_url(calendar, uid), vevent).await
}

pub async fn delete_event(account: &Account, calendar: &str, href: &str) -> Result<(), String> {
    let secret = account.secret().ok_or_else(|| "no password".to_string())?;
    let req = dav::delete(href);
    dav::send(req, account.user.clone(), secret).await.map_err(|e| dav::friendly(&e))?;
    sync::forget(calendar);
    sync::drop_cached(calendar, href).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Ymd;

    #[tokio::test]
    async fn a_write_under_a_stale_etag_is_refused_and_then_lands_on_what_is_really_there() {
        let Some((account, url)) = against() else { return };
        let href = format!("{}/clash.ics", url.trim_end_matches('/'));
        let event = |summary: &str| format!("BEGIN:VEVENT\r\nUID:clash\r\nDTSTART:20260901T180000\r\nSUMMARY:{summary}\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\n");
        put_at(&account, &url, &href, &event("First")).await.expect("the first write lands");

        let held = sync::fresh_at(&account, &url, &href).await.expect("the server holds it");
        put_at(&account, &url, &href, &event("Theirs")).await.expect("their write lands");
        let stale = held.1.expect("the server named that copy");
        assert!(put_matching(&account, &url, &href, &event("Ours"), Some(&stale)).await.is_err(), "a stale etag is refused");

        let said = rewrite(&account, &url, &href, |ics| {
            assert!(!ics.is_empty(), "the edit is shown what is really there");
            Some(ics.replace("SUMMARY:Theirs", "SUMMARY:Ours"))
        })
        .await
        .expect("the retry reads again and lands");
        let said = said.expect("something was written");
        assert!(said.body.contains("SUMMARY:Ours"));
        assert!(said.tag.is_some(), "and the server named the copy it stored, so the next write can match it");
        let (now, _) = sync::fresh_at(&account, &url, &href).await.expect("the server holds it");
        assert!(now.contains("SUMMARY:Ours"), "and the server has our edit of their text: {now}");
    }

    fn against() -> Option<(Account, String)> {
        let url = std::env::var("UXIVIL_DAV").ok()?;
        let user = std::env::var("UXIVIL_DAV_USER").unwrap_or_else(|_| "user".into());
        let password = std::env::var("UXIVIL_DAV_PASS").unwrap_or_else(|_| "x".into());
        Some((Account { name: "test".into(), url: url.clone(), user, password, ..Default::default() }, url))
    }

    #[tokio::test]
    async fn a_server_that_refuses_the_account_says_what_it_wanted_instead() {
        let Some((account, url)) = against() else { return };
        let req = dav::propfind(&url, "0", "<d:current-user-principal/>");
        let Err(said) = dav::send(req, account.user, "not-the-password".into()).await else { return };
        assert_eq!(dav::status_of(&said), Some(401), "{said}");
        let offered = dav::offered(&said).expect("the server said how to authenticate: {said}");
        assert!(offered.to_ascii_lowercase().contains("basic"), "{offered}");
        assert!(!dav::friendly(&said).contains("uxivil-"), "none of our bookkeeping reaches the user: {}", dav::friendly(&said));
        assert_eq!(dav::friendly(&said), "Wrong user name or password");
    }

    #[tokio::test]
    async fn one_night_of_a_series_is_struck_out_on_a_real_server() {
        let Some((account, url)) = against() else { return };
        let href = format!("{}/gym-series.ics", url.trim_end_matches('/'));
        let gym = "BEGIN:VEVENT\r\nUID:gym-series\r\nDTSTART:20260901T180000\r\nSUMMARY:Gym\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\n";
        put_at(&account, &url, &href, gym).await.expect("the series lands");
        let off = Ymd { year: 2026, month: 9, day: 8 };
        let left = rewrite(&account, &url, &href, |ics| crate::events::without_day_east(ics, "gym-series", off, 0))
            .await
            .expect("the strike lands")
            .expect("there was a repeat to strike");
        assert!(left.body.contains("EXDATE"), "the night off is written as an EXDATE: {}", left.body);
        let (back, _) = sync::fresh_at(&account, &url, &href).await.expect("the server holds it");
        assert!(back.contains("RRULE:FREQ=WEEKLY"), "the term stays: {back}");
        assert!(back.contains("EXDATE") && back.contains("20260908"), "and the server kept the night off: {back}");
        let (from, to) = crate::events::month_range(2026, 9);
        let nights = crate::events::parse(&super::wrapped(&back), from, to);
        assert!(nights.iter().any(|e| e.day == Ymd { year: 2026, month: 9, day: 1 }), "the first night is still there");
        assert!(!nights.iter().any(|e| e.day == off), "and the eighth is not: {:?}", nights.iter().map(|e| e.day).collect::<Vec<Ymd>>());
    }

    #[test]
    fn an_event_is_deleted_at_its_own_address_and_carries_no_body() {
        let req = dav::delete("https://dav.example/cal/work/a.ics");
        assert_eq!(req.method, "DELETE");
        assert_eq!(req.url, "https://dav.example/cal/work/a.ics");
        assert!(req.body.is_empty());
    }

    #[test]
    fn an_event_is_put_at_its_own_address_inside_one_wrapper() {
        assert_eq!(event_url("https://dav.example/cal/work/", "uxivil-1-0@local"), "https://dav.example/cal/work/uxivil-1-0@local.ics");
        assert_eq!(event_url("https://dav.example/cal/work", "a/../b"), "https://dav.example/cal/work/a-..-b.ics", "a slash in a uid never climbs the path");
        let body = wrapped("BEGIN:VEVENT\r\nUID:x\r\nEND:VEVENT\r\n");
        assert_eq!(body.matches("BEGIN:VCALENDAR").count(), 1);
        assert!(body.starts_with("BEGIN:VCALENDAR") && body.ends_with("END:VCALENDAR\r\n"), "{body}");
        let req = dav::put_matching(&event_url("https://dav.example/cal/work/", "x"), body, None);
        assert_eq!(req.method, "PUT");
        assert_eq!(req.ctype, dav::CALENDAR);
        assert!(req.body.contains("UID:x"));
    }
}
