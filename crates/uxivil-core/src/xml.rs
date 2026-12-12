#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    pub name: String,
    pub text: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}

pub fn attrs_of(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].rsplit(|c: char| c.is_whitespace()).next().unwrap_or("").trim();
        rest = &rest[eq + 1..];
        let quote = rest.trim_start();
        let skipped = rest.len() - quote.len();
        let Some(mark) = quote.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            rest = &rest[skipped..];
            continue;
        };
        let body = &quote[1..];
        let Some(end) = body.find(mark) else { break };
        if !name.is_empty() {
            out.push((local(name), unescape(&body[..end])));
        }
        rest = &body[end + 1..];
    }
    out
}

impl Node {
    pub fn find(&self, name: &str) -> Option<&Node> {
        if self.name == name {
            return Some(self);
        }
        self.kids.iter().find_map(|k| k.find(name))
    }

    pub fn all<'a>(&'a self, name: &str, out: &mut Vec<&'a Node>) {
        if self.name == name {
            out.push(self);
        }
        for k in &self.kids {
            k.all(name, out);
        }
    }

    pub fn every(&self, name: &str) -> Vec<&Node> {
        let mut out = Vec::new();
        self.all(name, &mut out);
        out
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.find(name).map(|n| n.text.trim()).filter(|t| !t.is_empty())
    }

    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

fn local(tag: &str) -> String {
    let name = tag.split_once(':').map(|(_, rest)| rest).unwrap_or(tag);
    name.to_ascii_lowercase()
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            n if n.starts_with("#x") || n.starts_with("#X") => {
                if let Some(c) = u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            n if n.starts_with('#') => {
                if let Some(c) = n[1..].parse().ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            _ => {
                out.push_str(&rest[..=end]);
            }
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

pub fn parse(xml: &str) -> Option<Node> {
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut rest = xml;
    while let Some(at) = rest.find('<') {
        let text = &rest[..at];
        if let Some(top) = stack.last_mut() {
            top.text.push_str(&unescape(text));
        }
        rest = &rest[at..];
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let Some(end) = body.find("]]>") else { break };
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&body[..end]);
            }
            rest = &body[end + 3..];
            continue;
        }
        if rest.starts_with("<!--") {
            let Some(end) = rest.find("-->") else { break };
            rest = &rest[end + 3..];
            continue;
        }
        let Some(close) = rest.find('>') else { break };
        let tag = &rest[1..close];
        rest = &rest[close + 1..];
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            let name = local(name.trim());
            while stack.len() > 1 {
                let done = stack.pop()?;
                let matched = done.name == name;
                let parent = stack.last_mut()?;
                parent.kids.push(done);
                if matched {
                    break;
                }
            }
            continue;
        }
        let bare = tag.strip_suffix('/').unwrap_or(tag);
        let name = local(bare.split_whitespace().next().unwrap_or(""));
        if name.is_empty() {
            continue;
        }
        let node = Node { name, attrs: attrs_of(bare), ..Node::default() };
        if tag.ends_with('/') {
            stack.last_mut()?.kids.push(node);
        } else {
            stack.push(node);
        }
    }
    while stack.len() > 1 {
        let done = stack.pop()?;
        stack.last_mut()?.kids.push(done);
    }
    stack.pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_we_put_in_a_document_survives_being_read_back_out_of_it() {
        let href = "/cal/a & b <c> \"d\" 'e'";
        assert_eq!(escape(href), "/cal/a &amp; b &lt;c&gt; &quot;d&quot; &apos;e&apos;");
        let doc = parse(&format!("<r><href>{}</href></r>", escape(href))).expect("doc");
        assert_eq!(doc.value("href"), Some(href), "an address goes out escaped and comes back as itself");
        assert_eq!(escape("plain.ics"), "plain.ics", "nothing that needs no escaping is touched");
    }

    #[test]
    fn namespaces_are_dropped_and_text_is_unescaped() {
        let doc = parse(r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:href>/cal/a &amp; b</d:href></d:multistatus>"#).expect("doc");
        assert_eq!(doc.value("href"), Some("/cal/a & b"));
        assert!(doc.has("multistatus"));
        assert!(!doc.has("nothing"));
    }

    #[test]
    fn every_response_is_reachable_in_document_order() {
        let doc = parse(
            r#"<multistatus>
                 <response><href>/one/</href><propstat><prop><displayname>One</displayname></prop></propstat></response>
                 <response><href>/two/</href><propstat><prop><displayname>Two</displayname></prop></propstat></response>
               </multistatus>"#,
        )
        .expect("doc");
        let names: Vec<&str> = doc.every("response").iter().filter_map(|r| r.value("displayname")).collect();
        assert_eq!(names, vec!["One", "Two"]);
        let hrefs: Vec<&str> = doc.every("response").iter().filter_map(|r| r.value("href")).collect();
        assert_eq!(hrefs, vec!["/one/", "/two/"]);
    }

    #[test]
    fn attributes_are_read_with_their_namespace_dropped() {
        let doc = parse(r#"<set><comp name="VEVENT"/><comp name='VTODO'/><time-range start="20260901T000000Z" end="20261001T000000Z"/><bare/></set>"#).expect("doc");
        let comps: Vec<&str> = doc.every("comp").iter().filter_map(|c| c.attr("name")).collect();
        assert_eq!(comps, vec!["VEVENT", "VTODO"]);
        let range = doc.find("time-range").expect("range");
        assert_eq!(range.attr("start"), Some("20260901T000000Z"));
        assert_eq!(range.attr("missing"), None);
        assert!(doc.find("bare").expect("bare").attrs.is_empty());
    }

    #[test]
    fn self_closing_elements_mark_presence_without_text() {
        let doc = parse("<prop><resourcetype><collection/><calendar/></resourcetype></prop>").expect("doc");
        let kind = doc.find("resourcetype").expect("resourcetype");
        assert!(kind.has("calendar"));
        assert!(kind.has("collection"));
        assert_eq!(kind.value("calendar"), None);
    }

    #[test]
    fn cdata_and_comments_survive_as_content() {
        let doc = parse("<data><!-- skip me --><![CDATA[BEGIN:VEVENT\nEND:VEVENT]]></data>").expect("doc");
        assert_eq!(doc.value("data"), Some("BEGIN:VEVENT\nEND:VEVENT"));
    }

    #[test]
    fn a_missing_close_tag_does_not_lose_what_came_before() {
        let doc = parse("<multistatus><response><href>/a/</href>").expect("doc");
        assert_eq!(doc.value("href"), Some("/a/"));
    }

    #[test]
    fn calendar_data_keeps_its_newlines_and_escapes() {
        let doc = parse("<r><calendar-data>BEGIN:VEVENT&#13;\nSUMMARY:a &lt;b&gt;&#13;\nEND:VEVENT</calendar-data></r>").expect("doc");
        let ics = doc.value("calendar-data").expect("ics");
        assert!(ics.contains("SUMMARY:a <b>"));
        assert_eq!(ics.lines().count(), 3);
    }
}

#[cfg(test)]
mod rough_input {
    use super::*;

    fn fragments() -> Vec<&'static str> {
        vec![
            "", " ", "<", ">", "<>", "</>", "<a", "a>", "<a>", "</a>", "<a/>", "<a b>", "<a b=>", "<a b=\">", "<a b=\"c\">", "<a b='c'>", "<?xml?>",
            "<!--", "-->", "<!-- c -->", "<![CDATA[", "]]>", "<![CDATA[x]]>", "&", "&amp;", "&#", "&#x;", "&#999999999;", "\u{feff}", "\t\n\r",
            "<a><b></a></b>", "<a>&lt;</a>", "<ä>", "<a:b>", "<a  b  =  \"c\"  >", "<a b=\"<\">", "\"", "'", "<a>", "</a></a></a>",
        ]
    }

    #[test]
    fn a_broken_document_is_refused_rather_than_taken_down() {
        let parts = fragments();
        let mut trees = 0;
        for a in &parts {
            for b in &parts {
                for text in [a.to_string(), format!("{a}{b}"), format!("{a}{b}{a}"), format!("<d>{a}{b}</d>")] {
                    let _ = attrs_of(&text);
                    if let Some(node) = parse(&text) {
                        trees += 1;
                        assert!(node.name.len() < text.len() + 2, "{text:?} named a node out of nothing: {:?}", node.name);
                    }
                }
            }
        }
        assert!(trees > 100, "the rough input really does reach the parser: {trees} trees");
    }
}
