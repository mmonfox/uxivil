pub const CALENDAR: &str = "X-UXIVIL-CALENDAR";
pub const HREF: &str = "X-UXIVIL-HREF";
pub const ETAG: &str = "X-UXIVIL-ETAG";

fn escaped(value: &str) -> String {
    value.chars().filter(|c| *c != '\r' && *c != '\n').collect()
}

fn lines_of(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|raw| raw.strip_suffix('\r').unwrap_or(raw)).filter(|line| !line.is_empty())
}

pub fn stamped(data: &str, calendar: &str, href: &str) -> String {
    stamped_at(data, calendar, href, None)
}

pub fn stamped_at(data: &str, calendar: &str, href: &str, tag: Option<&str>) -> String {
    let mut out = String::with_capacity(data.len() + 128);
    let tag = tag.map(|t| format!("{ETAG}:{}\r\n", escaped(t))).unwrap_or_default();
    for line in lines_of(data) {
        out.push_str(line);
        out.push_str("\r\n");
        if line.to_ascii_uppercase().starts_with("BEGIN:VEVENT") {
            out.push_str(&format!("{CALENDAR}:{}\r\n{HREF}:{}\r\n{tag}", escaped(calendar), escaped(href)));
        }
    }
    out
}

pub fn tag_at(text: &str, href: &str) -> Option<String> {
    let mark = format!("{HREF}:{}", escaped(href));
    parts(text)
        .into_iter()
        .filter(|(event, block)| *event && holds(block, &mark))
        .find_map(|(_, block)| lines_of(&block).find_map(|l| l.strip_prefix(&format!("{ETAG}:")).map(str::to_string)))
}

fn parts(text: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    let mut inside = false;
    for line in lines_of(text) {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("BEGIN:VEVENT") {
            inside = true;
            out.push((true, String::new()));
        } else if !inside && !matches!(out.last(), Some((false, _))) {
            out.push((false, String::new()));
        }
        if let Some((_, part)) = out.last_mut() {
            part.push_str(line);
            part.push_str("\r\n");
        }
        if upper.starts_with("END:VEVENT") {
            inside = false;
        }
    }
    out
}

fn holds(block: &str, mark: &str) -> bool {
    block.lines().any(|l| l.trim_end() == mark)
}

pub fn without(text: &str, href: &str) -> String {
    let mark = format!("{HREF}:{}", escaped(href));
    parts(text).into_iter().filter(|(event, block)| !(*event && holds(block, &mark))).map(|(_, block)| block).collect()
}

fn theirs(block: &str) -> Vec<String> {
    let mine = |l: &&str| !l.starts_with(CALENDAR) && !l.starts_with(HREF) && !l.starts_with(ETAG);
    lines_of(block).filter(mine).map(|l| format!("{l}\r\n")).collect()
}

pub fn only(text: &str, href: &str) -> String {
    let mark = format!("{HREF}:{}", escaped(href));
    parts(text).into_iter().filter(|(event, block)| *event && holds(block, &mark)).flat_map(|(_, block)| theirs(&block)).collect()
}

pub fn unwrapped(text: &str) -> String {
    parts(text).into_iter().filter(|(event, _)| *event).flat_map(|(_, block)| theirs(&block)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Ymd;

    fn month() -> (Ymd, Ymd) {
        (Ymd { year: 2026, month: 9, day: 1 }, Ymd { year: 2026, month: 9, day: 30 })
    }

    #[test]
    fn a_fetched_event_is_marked_with_the_calendar_and_address_it_came_from() {
        let data = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20260907T133000\nUID:a\nEND:VEVENT\nEND:VCALENDAR\n";
        let out = stamped(data, "Work", "https://dav.example/cal/work/a.ics");
        assert!(out.contains("X-UXIVIL-CALENDAR:Work\r\n"));
        assert!(out.contains("X-UXIVIL-HREF:https://dav.example/cal/work/a.ics\r\n"));
        assert_eq!(out.matches("X-UXIVIL-HREF").count(), 1, "one stamp for one event");
        let (from, to) = month();
        let got = super::super::parse(&out, from, to);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].calendar, "Work");
        assert_eq!(got[0].href.as_deref(), Some("https://dav.example/cal/work/a.ics"));
    }

    #[test]
    fn every_event_in_one_resource_carries_that_resources_address() {
        let data = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20260901\r\nUID:a\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20260902\r\nUID:a\r\nRECURRENCE-ID:20260902\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let out = stamped(data, "Home", "/dav/home/a.ics");
        assert_eq!(out.matches("X-UXIVIL-HREF:/dav/home/a.ics").count(), 2);
    }

    #[test]
    fn a_stamp_can_never_be_broken_across_lines_by_its_own_value() {
        let out = stamped("BEGIN:VEVENT\nUID:a\nDTSTART:20260901\nEND:VEVENT\n", "We\r\nird", "/a\n.ics");
        assert_eq!(out.matches("X-UXIVIL-CALENDAR").count(), 1);
        assert!(out.contains("X-UXIVIL-CALENDAR:Weird\r\n"));
        assert!(out.contains("X-UXIVIL-HREF:/a.ics\r\n"));
    }

    #[test]
    fn what_one_address_holds_comes_back_the_way_the_server_sent_it() {
        let a = stamped("BEGIN:VEVENT\nUID:a\nDTSTART:20260901\nRRULE:FREQ=WEEKLY\nEND:VEVENT\n", "Work", "/w/a.ics");
        let b = stamped("BEGIN:VEVENT\nUID:a\nDTSTART:20260908\nRECURRENCE-ID:20260908\nEND:VEVENT\n", "Work", "/w/a.ics");
        let c = stamped("BEGIN:VEVENT\nUID:b\nDTSTART:20260902\nEND:VEVENT\n", "Work", "/w/b.ics");
        let cache = format!("BEGIN:VCALENDAR\r\n{a}{b}{c}END:VCALENDAR\r\n");
        let out = only(&cache, "/w/a.ics");
        assert_eq!(out.matches("BEGIN:VEVENT").count(), 2, "both blocks of that one resource: {out}");
        assert!(!out.contains("UID:b"), "and nothing from its neighbour: {out}");
        assert!(!out.contains("X-UXIVIL"), "our own bookkeeping never goes back to the server: {out}");
        assert!(!out.contains("BEGIN:VCALENDAR"), "the caller wraps it: {out}");
        assert_eq!(only(&cache, "/w/nowhere.ics"), "", "an address we hold nothing for");
    }

    #[test]
    fn what_the_server_called_this_copy_is_kept_beside_it_and_never_sent_back() {
        let data = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20260907T133000\nUID:a\nEND:VEVENT\nEND:VCALENDAR\n";
        let out = stamped_at(data, "Work", "/w/a.ics", Some("\"37-1\""));
        assert!(out.contains("X-UXIVIL-ETAG:\"37-1\"\r\n"), "{out}");
        assert_eq!(tag_at(&out, "/w/a.ics").as_deref(), Some("\"37-1\""));
        assert_eq!(tag_at(&out, "/w/other.ics"), None, "an address we hold nothing for has no etag either");
        assert!(!only(&out, "/w/a.ics").contains("X-UXIVIL"), "bookkeeping stays here: {}", only(&out, "/w/a.ics"));
        let bare = stamped(data, "Work", "/w/a.ics");
        assert!(!bare.contains("X-UXIVIL-ETAG"), "a resource that came without an etag is stamped without one: {bare}");
        assert_eq!(tag_at(&bare, "/w/a.ics"), None);
    }

    #[test]
    fn a_deleted_event_leaves_the_cache_and_its_neighbours_stay() {
        let a = stamped("BEGIN:VEVENT\nUID:a\nDTSTART:20260901\nSUMMARY:Gone\nEND:VEVENT\n", "Work", "/w/a.ics");
        let b = stamped("BEGIN:VEVENT\nUID:b\nDTSTART:20260902\nSUMMARY:Stays\nEND:VEVENT\n", "Work", "/w/b.ics");
        let cache = format!("BEGIN:VCALENDAR\r\n{a}{b}END:VCALENDAR\r\n");
        let out = without(&cache, "/w/a.ics");
        let (from, to) = month();
        let left = super::super::parse(&out, from, to);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].summary, "Stays");
        assert!(out.starts_with("BEGIN:VCALENDAR\r\n") && out.ends_with("END:VCALENDAR\r\n"), "the wrapper survives: {out}");
        assert_eq!(without(&cache, "/w/nothing.ics"), cache, "an address that is not there removes nothing");
    }
}
