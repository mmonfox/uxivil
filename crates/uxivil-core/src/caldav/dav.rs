use std::io::Write;
use std::process::{Command, Stdio};

use crate::xml::{self, Node};

pub const AGENT: &str = concat!("uxivil/", env!("CARGO_PKG_VERSION"));
pub const TIMEOUT: &str = "20";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub depth: &'static str,
    pub ctype: &'static str,
    pub body: String,
    pub tag: Option<String>,
}

pub const MARK: &str = "uxivil-status:";
pub const TAG_MARK: &str = "uxivil-etag:";
pub const AUTH_MARK: &str = "uxivil-auth:";
pub const MARKS: [&str; 3] = [MARK, TAG_MARK, AUTH_MARK];
pub const CLASH: u16 = 412;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub body: String,
    pub status: u16,
    pub etag: Option<String>,
}

pub const XML: &str = "application/xml; charset=utf-8";
pub const CALENDAR: &str = "text/calendar; charset=utf-8";

pub fn join(base: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    let host = rest.split('/').next().unwrap_or("");
    if href.starts_with('/') {
        return format!("{scheme}://{host}{href}");
    }
    let dir = base.rsplit_once('/').map(|(head, _)| head.to_string()).unwrap_or_else(|| format!("{scheme}://{host}"));
    format!("{dir}/{href}")
}

pub fn options(req: &Request, body: &std::path::Path) -> Vec<String> {
    vec![
        "--silent".into(),
        "--show-error".into(),
        "--fail-with-body".into(),
        "--location".into(),
        "--max-time".into(),
        TIMEOUT.into(),
        "--user-agent".into(),
        AGENT.into(),
        "--anyauth".into(),
        "--write-out".into(),
        format!("%{{stderr}}{MARK}%{{http_code}}\n{TAG_MARK}%header{{etag}}\n{AUTH_MARK}%header{{www-authenticate}}\n"),
        "--request".into(),
        req.method.into(),
        "--header".into(),
        format!("Depth: {}", req.depth),
        "--header".into(),
        format!("Content-Type: {}", req.ctype),
    ]
    .into_iter()
    .chain(req.tag.iter().flat_map(|tag| ["--header".to_string(), format!("If-Match: {tag}")]))
    .chain([
        "--data-binary".into(),
        format!("@{}", body.display()),
        "--config".into(),
        "-".into(),
        req.url.clone(),
    ])
    .collect()
}

fn marked<'a>(said: &'a str, mark: &str) -> Option<&'a str> {
    said.lines().find_map(|line| line.trim().strip_prefix(mark)).map(str::trim)
}

pub fn status_of(err: &str) -> Option<u16> {
    marked(err, MARK).and_then(|code| code.parse().ok())
}

pub fn etag_of(said: &str) -> Option<String> {
    marked(said, TAG_MARK).filter(|tag| !tag.is_empty()).map(str::to_string)
}

pub fn offered(said: &str) -> Option<String> {
    marked(said, AUTH_MARK).filter(|challenge| !challenge.is_empty()).map(str::to_string)
}

pub fn clashed(err: &str) -> bool {
    status_of(err) == Some(CLASH)
}

pub fn config_line(secret: &str) -> String {
    if secret.trim_matches(':').is_empty() {
        return String::new();
    }
    let quoted = secret.replace('\\', "\\\\").replace('"', "\\\"");
    format!("--user \"{quoted}\"\n")
}

fn scratch(seq: u32) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("uxivil-dav-{}-{seq}.xml", std::process::id()))
}

fn ask(req: &Request, user: &str, secret: &str, body: &std::path::Path) -> Result<std::process::Output, String> {
    let mut child = Command::new("curl")
        .args(options(req, body))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl did not start: {e}"))?;
    {
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin.write_all(config_line(&format!("{user}:{secret}")).as_bytes()).map_err(|e| e.to_string())?;
    }
    child.wait_with_output().map_err(|e| e.to_string())
}

fn run(req: &Request, user: &str, secret: &str) -> Result<Answer, String> {
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let body = scratch(SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    std::fs::write(&body, req.body.as_bytes()).map_err(|e| format!("cannot stage the request: {e}"))?;
    let asked = ask(req, user, secret, &body);
    let _ = std::fs::remove_file(&body);
    let out = asked?;
    let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() {
        if matches!(status_of(&said), Some(401 | 403)) {
            tracing::warn!(method = req.method, url = %req.url, user, offered = offered(&said).unwrap_or_default(), "the server refused the account");
        }
        return Err(if said.is_empty() { format!("curl exited {}", out.status) } else { said });
    }
    Ok(Answer { body: String::from_utf8_lossy(&out.stdout).to_string(), status: status_of(&said).unwrap_or_default(), etag: etag_of(&said) })
}

pub async fn answered(req: Request, user: String, secret: String) -> Result<Answer, String> {
    tokio::task::spawn_blocking(move || run(&req, &user, &secret)).await.map_err(|e| e.to_string())?
}

pub async fn send(req: Request, user: String, secret: String) -> Result<String, String> {
    answered(req, user, secret).await.map(|a| a.body)
}

pub async fn talk(req: Request, user: String, secret: String) -> Result<Node, String> {
    let raw = send(req, user, secret).await?;
    if raw.trim().is_empty() {
        return Err("empty response".into());
    }
    xml::parse(&raw).ok_or_else(|| "response was not xml".to_string())
}

pub fn propfind(url: &str, depth: &'static str, props: &str) -> Request {
    Request {
        method: "PROPFIND",
        url: url.to_string(),
        depth,
        ctype: XML,
        tag: None,
        body: format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><d:propfind xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:cs=\"http://calendarserver.org/ns/\" xmlns:ic=\"http://apple.com/ns/ical/\"><d:prop>{props}</d:prop></d:propfind>"
        ),
    }
}

pub fn query(url: &str, from: &str, to: &str) -> Request {
    Request {
        method: "REPORT",
        url: url.to_string(),
        depth: "1",
        ctype: XML,
        tag: None,
        body: format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><c:calendar-query xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"><d:prop><d:getetag/><c:calendar-data/></d:prop><c:filter><c:comp-filter name=\"VCALENDAR\"><c:comp-filter name=\"VEVENT\"><c:time-range start=\"{from}\" end=\"{to}\"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"
        ),
    }
}

pub fn multiget(url: &str, href: &str) -> Request {
    Request {
        method: "REPORT",
        url: url.to_string(),
        depth: "1",
        ctype: XML,
        tag: None,
        body: format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><c:calendar-multiget xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"><d:prop><d:getetag/><c:calendar-data/></d:prop><d:href>{}</d:href></c:calendar-multiget>",
            crate::xml::escape(href)
        ),
    }
}

pub fn put_matching(url: &str, body: String, tag: Option<String>) -> Request {
    Request { method: "PUT", url: url.to_string(), depth: "0", ctype: CALENDAR, tag, body }
}

pub fn get(url: &str) -> Request {
    Request { method: "GET", url: url.to_string(), depth: "0", ctype: CALENDAR, tag: None, body: String::new() }
}

pub fn delete(url: &str) -> Request {
    Request { method: "DELETE", url: url.to_string(), depth: "0", ctype: CALENDAR, tag: None, body: String::new() }
}

pub fn href_of(node: &Node, prop: &str) -> Option<String> {
    node.find(prop)?.value("href").map(str::to_string)
}

const TROUBLES: [(&str, &str, bool); 11] = [
    ("returned error: 401", "Wrong user name or password", false),
    ("returned error: 403", "Access refused", false),
    ("returned error: 404", "Address not found", false),
    ("returned error: 405", "Not a calendar server", false),
    ("returned error: 5", "The server is having trouble", true),
    ("could not resolve host", "Cannot resolve the address", true),
    ("failed to connect", "Cannot reach the server", true),
    ("connection refused", "Cannot reach the server", true),
    ("timed out", "The server did not answer in time", true),
    ("ssl", "The secure connection failed", true),
    ("certificate", "The certificate was refused", false),
];

pub fn friendly(err: &str) -> String {
    let ours = |l: &&str| MARKS.iter().any(|mark| l.trim().starts_with(mark));
    let text: String = err.lines().filter(|l| !ours(l)).collect::<Vec<&str>>().join("\n");
    let text = text.trim();
    if let Some(said) = crate::trouble::named(text, TROUBLES.iter().map(|(needle, said, _)| (*needle, *said))) {
        return said.to_string();
    }
    crate::trouble::short(text.split_once(") ").map(|(_, rest)| rest).unwrap_or(text))
}

pub const NO_PASSWORD: &str = "no password";

pub fn may_pass(said: &str) -> bool {
    said != NO_PASSWORD && TROUBLES.iter().find(|(_, s, _)| *s == said).map(|(_, _, passing)| *passing).unwrap_or(true)
}

pub fn available() -> bool {
    crate::poll::has_bin("curl")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hrefs_resolve_against_the_account_url() {
        let base = "https://caldav.example.com/dav/principals/user/";
        assert_eq!(join(base, "/dav/calendars/user/work/"), "https://caldav.example.com/dav/calendars/user/work/");
        assert_eq!(join(base, "https://other.example/x/"), "https://other.example/x/");
        assert_eq!(join("https://a.example/dav/x", "y/"), "https://a.example/dav/y/");
        assert_eq!(join("https://a.example", "/z"), "https://a.example/z");
    }

    #[test]
    fn the_secret_never_reaches_the_command_line() {
        let req = propfind("https://a.example/", "0", "<d:current-user-principal/>");
        let args = options(&req, std::path::Path::new("/tmp/body.xml"));
        assert!(args.iter().all(|a| a != "--user"), "credentials only arrive through the config on stdin");
        assert!(args.iter().any(|a| a == "--config"));
        assert!(args.iter().any(|a| a == "--fail-with-body"), "an http error must not read as a successful sync");
        let data = args.iter().position(|a| a == "--data-binary").expect("the body is staged in a file");
        assert_eq!(args[data + 1], "@/tmp/body.xml", "the body comes from that file, never from stdin");
        let config = args.iter().position(|a| a == "--config").expect("the credentials come from a config");
        assert_eq!(args[config + 1], "-", "and that config is stdin, which the body therefore cannot also be");
        let line = config_line("user:hunter2");
        assert_eq!(line, "--user \"user:hunter2\"\n");
        assert_eq!(config_line("a\"b\\c"), "--user \"a\\\"b\\\\c\"\n", "quotes and slashes are escaped for curl");
    }

    #[test]
    fn a_calendar_query_asks_for_one_time_range_of_events() {
        let req = query("https://a.example/cal/", "20260901T000000Z", "20261001T000000Z");
        assert_eq!(req.method, "REPORT");
        assert_eq!(req.depth, "1");
        assert!(req.body.contains("VEVENT"));
        assert!(req.body.contains("start=\"20260901T000000Z\""));
        assert!(req.body.contains("calendar-data"));
    }

    #[test]
    fn a_write_that_expects_what_it_read_says_so_and_one_that_does_not_stays_quiet() {
        let plain = options(&put_matching("https://a.example/c/a.ics", "X".into(), None), std::path::Path::new("/tmp/b"));
        assert!(!plain.iter().any(|a| a.starts_with("If-Match")), "a first write claims nothing about what is there");
        let guarded = options(&put_matching("https://a.example/c/a.ics", "X".into(), Some("\"37\"".into())), std::path::Path::new("/tmp/b"));
        let at = guarded.iter().position(|a| a == "If-Match: \"37\"").expect("the etag goes out as If-Match: {guarded:?}");
        assert_eq!(guarded[at - 1], "--header");
        assert_eq!(guarded.last().map(String::as_str), Some("https://a.example/c/a.ics"), "the url stays last");
    }

    #[test]
    fn a_failed_request_says_which_status_it_failed_with() {
        let said = "uxivil-status:412\ncurl: (22) The requested URL returned error: 412";
        assert_eq!(status_of(said), Some(CLASH));
        assert!(clashed(said));
        assert!(!clashed("uxivil-status:403\ncurl: (22) The requested URL returned error: 403"));
        assert!(!clashed("curl: (7) Failed to connect"), "a request that never reached the server clashed with nothing");
        assert_eq!(status_of("uxivil-status:000\ncurl: (6) Could not resolve host"), Some(0));
        assert!(!friendly(said).contains(MARK), "the marker is ours, not something to show: {}", friendly(said));
        assert_eq!(friendly("uxivil-status:401\ncurl: (22) The requested URL returned error: 401"), "Wrong user name or password");
    }

    #[test]
    fn what_the_server_called_the_copy_it_stored_comes_back_with_the_answer() {
        let said = "uxivil-status:201\nuxivil-etag:\"7afa1f\"";
        assert_eq!(etag_of(said).as_deref(), Some("\"7afa1f\""));
        assert_eq!(status_of(said), Some(201));
        assert_eq!(etag_of("uxivil-status:204\nuxivil-etag:"), None, "a server that names nothing is not quoted an empty name");
        assert_eq!(etag_of("uxivil-status:204"), None);
        let refused = "uxivil-status:401\nuxivil-etag:\nuxivil-auth:Basic realm=\"Radicale - Password Required\"\ncurl: (22) The requested URL returned error: 401";
        assert_eq!(offered(refused).as_deref(), Some("Basic realm=\"Radicale - Password Required\""));
        assert_eq!(offered("uxivil-status:404\nuxivil-auth:"), None, "a failure that is not about authentication offers nothing");
        assert_eq!(friendly(refused), "Wrong user name or password", "and none of the three markers reaches the user");
        let asked = options(&put_matching("https://a.example/c/a.ics", "X".into(), None), std::path::Path::new("/tmp/b"));
        let at = asked.iter().position(|a| a == "--write-out").expect("curl is asked what it saw");
        assert!(asked[at + 1].contains("%header{etag}"), "including the etag of what it just stored: {}", asked[at + 1]);
        assert!(asked[at + 1].starts_with("%{stderr}"), "on stderr, where the body is not: {}", asked[at + 1]);
    }

    #[test]
    fn one_resource_is_asked_for_by_address() {
        let req = multiget("https://a.example/c/", "/c/a b&c.ics");
        assert_eq!(req.method, "REPORT");
        assert_eq!(req.url, "https://a.example/c/");
        assert!(req.body.contains("calendar-multiget"));
        assert!(req.body.contains("<d:getetag/>") && req.body.contains("<c:calendar-data/>"));
        assert!(req.body.contains("<d:href>/c/a b&amp;c.ics</d:href>"), "an ampersand in an address does not end the document: {}", req.body);
        assert_eq!(req.body.matches("<d:href>").count(), 1, "one address, not the month");
    }

    #[test]
    fn a_propfind_carries_the_asked_for_properties_and_depth() {
        let req = propfind("https://a.example/", "1", "<d:displayname/>");
        assert_eq!(req.method, "PROPFIND");
        assert_eq!(req.depth, "1");
        assert!(req.body.contains("<d:displayname/>"));
        assert!(options(&req, std::path::Path::new("/tmp/b")).iter().any(|a| a == "Depth: 1"));
    }

    #[test]
    fn a_trouble_that_will_never_clear_by_itself_is_not_asked_again_a_minute_later() {
        assert!(!may_pass(&friendly("curl: (22) The requested URL returned error: 401")), "a refused password is not retried every minute");
        assert!(!may_pass(&friendly("curl: (22) The requested URL returned error: 403")));
        assert!(!may_pass(&friendly("curl: (22) The requested URL returned error: 404")));
        assert!(!may_pass(NO_PASSWORD));
        assert!(may_pass(&friendly("curl: (7) Failed to connect to 127.0.0.1 port 5232")), "a server that is down may come back");
        assert!(may_pass(&friendly("curl: (28) Operation timed out after 20000 ms")));
        assert!(may_pass(&friendly("curl: (52) Empty reply")), "something nobody has classified is worth another try");
    }

    #[test]
    fn a_transport_error_is_said_in_words() {
        assert_eq!(friendly("curl: (22) The requested URL returned error: 401"), "Wrong user name or password");
        assert_eq!(friendly("curl: (22) The requested URL returned error: 404"), "Address not found");
        assert_eq!(friendly("curl: (6) Could not resolve host: caldav.example.com"), "Cannot resolve the address");
        assert_eq!(friendly("curl: (7) Failed to connect to 127.0.0.1 port 5232"), "Cannot reach the server");
        assert_eq!(friendly("curl: (28) Operation timed out after 20000 ms"), "The server did not answer in time");
        assert_eq!(friendly("curl: (60) SSL certificate problem"), "The secure connection failed");
        assert_eq!(friendly("response was not xml"), "response was not xml");
        assert!(friendly(&"x".repeat(200)).chars().count() <= 61, "a long message is trimmed");
    }

    #[test]
    fn a_principal_href_is_read_out_of_a_propfind_reply() {
        let doc = xml::parse(
            r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/</d:href><d:propstat><d:prop>
                 <d:current-user-principal><d:href>/dav/principals/user/</d:href></d:current-user-principal>
               </d:prop></d:propstat></d:response></d:multistatus>"#,
        )
        .expect("doc");
        assert_eq!(href_of(&doc, "current-user-principal").as_deref(), Some("/dav/principals/user/"));
        assert_eq!(href_of(&doc, "calendar-home-set"), None);
    }

    #[test]
    fn radicale_answers_with_the_dav_namespace_unprefixed_and_still_parses() {
        let doc = xml::parse(
            r#"<?xml version='1.0' encoding='utf-8'?><multistatus xmlns="DAV:"><response><href>/user/</href><propstat><prop><current-user-principal><href>/user/</href></current-user-principal></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#,
        )
        .expect("doc");
        let principal_href = href_of(&doc, "current-user-principal").expect("principal href");
        assert_eq!(principal_href, "/user/");
        let principal = join("https://cal.example.org/", &principal_href);
        assert_eq!(principal, "https://cal.example.org/user/", "a radicale principal joins to the account host");

        let home_doc = xml::parse(
            r#"<?xml version='1.0' encoding='utf-8'?><multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav"><response><href>/user/</href><propstat><prop><C:calendar-home-set><href>/user/</href></C:calendar-home-set></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#,
        )
        .expect("home doc");
        let home_href = href_of(&home_doc, "calendar-home-set").expect("home href");
        let home = join(&principal, &home_href);
        assert_eq!(home, "https://cal.example.org/user/", "on radicale the calendar home is the principal itself");
    }
}
