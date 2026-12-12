use super::dav;
use super::provider::Provider;
use super::sync;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub calendars: Vec<String>,
    pub events: usize,
}

pub fn https_of(raw: &str) -> String {
    let text = raw.trim();
    match text.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("webcal") => format!("https://{rest}"),
        Some(_) => text.to_string(),
        None if text.is_empty() => String::new(),
        None => format!("https://{text}"),
    }
}

pub fn said(found: &Found, provider: Provider) -> String {
    if provider == Provider::Ics || provider == Provider::File {
        return match found.events {
            0 => "No events in that calendar".to_string(),
            n => crate::calendar::counted(n, "event found", "events found"),
        };
    }
    match found.calendars.len() {
        0 => "No calendars found".to_string(),
        n => crate::calendar::counted(n, "calendar found", "calendars found"),
    }
}

pub async fn probe_caldav(url: &str, user: &str, secret: &str) -> Result<Found, String> {
    let home = sync::home_of(url, user, secret).await.map_err(|e| dav::friendly(&e))?;
    let found = sync::list_calendars("", &home, user, secret).await.map_err(|e| dav::friendly(&e))?;
    Ok(Found { calendars: found.into_iter().map(|c| c.name).collect(), events: 0 })
}

pub async fn fetch_ics(url: &str) -> Result<String, String> {
    let text = dav::send(dav::get(&https_of(url)), String::new(), String::new()).await.map_err(|e| dav::friendly(&e))?;
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("That address is not a calendar".to_string());
    }
    Ok(text)
}

pub fn counted(text: &str) -> Found {
    Found { calendars: Vec::new(), events: text.matches("BEGIN:VEVENT").count() }
}

pub async fn probe_ics(url: &str) -> Result<Found, String> {
    fetch_ics(url).await.map(|t| counted(&t))
}

pub fn probe_file(path: &str) -> Result<Found, String> {
    let full = crate::calendars::expand_home(path);
    let text = std::fs::read_to_string(&full).map_err(|_| "That file cannot be read".to_string())?;
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("That file is not a calendar".to_string());
    }
    Ok(counted(&text))
}

pub fn probe_secret(entry_secret: &str, stored: &str) -> String {
    if entry_secret.trim().is_empty() {
        stored.to_string()
    } else {
        entry_secret.to_string()
    }
}

pub async fn probe(provider: Provider, url: &str, user: &str, secret: &str, path: &str) -> Result<Found, String> {
    match provider {
        Provider::Ics => probe_ics(url).await,
        Provider::File => probe_file(path),
        Provider::Google => Err("Google needs OAuth".to_string()),
        _ => probe_caldav(url, user, secret).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_calendars_are_said_in_words() {
        assert_eq!(said(&Found { calendars: vec!["Work".into(), "Home".into(), "Birthdays".into()], events: 0 }, Provider::Nextcloud), "3 calendars found");
        assert_eq!(said(&Found { calendars: vec!["Only".into()], events: 0 }, Provider::CalDav), "1 calendar found");
        assert_eq!(said(&Found::default(), Provider::Fastmail), "No calendars found");
    }

    #[test]
    fn a_refused_sign_in_is_said_in_words() {
        assert_eq!(dav::friendly("curl: (22) The requested URL returned error: 401"), "Wrong user name or password");
        assert_eq!(dav::friendly("curl: (22) The requested URL returned error: 404"), "Address not found");
        assert_eq!(dav::friendly("curl: (6) Could not resolve host: typo.example"), "Cannot resolve the address");
    }

    #[test]
    fn an_ics_body_is_counted_by_its_events() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:a\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:b\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(counted(text).events, 2);
        assert_eq!(said(&counted(text), Provider::Ics), "2 events found");
        assert_eq!(said(&counted("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n"), Provider::Ics), "No events in that calendar");
    }

    #[test]
    fn a_webcal_link_is_rewritten_to_https() {
        assert_eq!(https_of("webcal://example.com/c.ics"), "https://example.com/c.ics");
        assert_eq!(https_of("WEBCAL://example.com/c.ics"), "https://example.com/c.ics");
        assert_eq!(https_of("https://example.com/c.ics"), "https://example.com/c.ics");
        assert_eq!(https_of("http://example.com/c.ics"), "http://example.com/c.ics");
        assert_eq!(https_of(" example.com/c.ics "), "https://example.com/c.ics");
        assert_eq!(https_of(""), "");
    }

    #[test]
    fn a_blank_typed_secret_falls_back_to_the_one_already_stored() {
        assert_eq!(probe_secret("", "hunter2"), "hunter2", "an untouched edit checks with what is already on file");
        assert_eq!(probe_secret("   ", "hunter2"), "hunter2", "whitespace is not a secret either");
        assert_eq!(probe_secret("fresh", "hunter2"), "fresh", "a freshly typed secret always wins");
        assert_eq!(probe_secret("", ""), "", "nothing stored and nothing typed checks with nothing");
    }

    #[test]
    fn a_local_file_probe_reads_the_file_and_refuses_anything_else() {
        let dir = std::env::temp_dir().join(format!("uxivil-probe-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let good = dir.join("good.ics");
        std::fs::write(&good, "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").expect("write");
        assert_eq!(probe_file(&good.to_string_lossy()).expect("read").events, 1);
        let bad = dir.join("bad.txt");
        std::fs::write(&bad, "hello").expect("write");
        assert_eq!(probe_file(&bad.to_string_lossy()), Err("That file is not a calendar".to_string()));
        assert_eq!(probe_file(&dir.join("nope.ics").to_string_lossy()), Err("That file cannot be read".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
