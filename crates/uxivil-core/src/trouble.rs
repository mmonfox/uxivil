pub const LIMIT: usize = 60;

pub fn short(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or("").trim();
    let mut out: String = line.chars().take(LIMIT).collect();
    if line.chars().count() > LIMIT {
        out.push('…');
    }
    out
}

pub fn spoken(text: &str, fallback: &str) -> String {
    let short = short(text);
    if short.is_empty() { fallback.to_string() } else { short }
}

pub fn named<'a>(text: &str, table: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<&'a str> {
    let lower = text.to_ascii_lowercase();
    table.into_iter().find(|(needle, _)| lower.contains(&needle.to_ascii_lowercase())).map(|(_, said)| said)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: [(&str, &str); 2] = [("secrets were required", "Wrong password"), ("no network with ssid", "Network not found")];

    #[test]
    fn a_long_message_is_cut_and_says_that_it_was() {
        assert_eq!(short("short enough"), "short enough");
        let long = "x".repeat(200);
        let cut = short(&long);
        assert_eq!(cut.chars().count(), LIMIT + 1);
        assert!(cut.ends_with('…'), "a message that was cut says so rather than stopping mid word: {cut}");
        assert_eq!(short(&"y".repeat(LIMIT)), "y".repeat(LIMIT), "one exactly as long as the limit is not marked");
    }

    #[test]
    fn only_the_first_line_is_shown_and_it_is_trimmed() {
        assert_eq!(short("  first \n second \n third "), "first");
        assert_eq!(short(""), "");
        assert_eq!(short("\n\n"), "");
    }

    #[test]
    fn a_tool_that_says_nothing_still_gets_words() {
        assert_eq!(spoken("", "Failed"), "Failed");
        assert_eq!(spoken("   \n  ", "Failed"), "Failed");
        assert_eq!(spoken("no route to host", "Failed"), "no route to host");
    }

    #[test]
    fn a_known_trouble_is_named_however_the_tool_capitalised_it() {
        assert_eq!(named("Error: Secrets were required, but not provided", TABLE), Some("Wrong password"));
        assert_eq!(named("SECRETS WERE REQUIRED", TABLE), Some("Wrong password"));
        assert_eq!(named("no network with ssid 'x' found", TABLE), Some("Network not found"));
        assert_eq!(named("something nobody has seen", TABLE), None);
    }
}
