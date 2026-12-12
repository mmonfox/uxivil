pub fn hex_byte(hi: Option<u8>, lo: Option<u8>) -> Option<u8> {
    fn digit(b: Option<u8>) -> Option<u8> {
        match b? {
            d @ b'0'..=b'9' => Some(d - b'0'),
            d @ b'a'..=b'f' => Some(d - b'a' + 10),
            d @ b'A'..=b'F' => Some(d - b'A' + 10),
            _ => None,
        }
    }
    Some(digit(hi)? * 16 + digit(lo)?)
}

pub fn unpercent(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if let Some(b) = hex_byte(bytes.get(i + 1).copied(), bytes.get(i + 2).copied()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percent_next_to_a_multibyte_character_decodes_instead_of_panicking() {
        assert_eq!(unpercent("100%ä"), "100%ä");
        assert_eq!(unpercent("%aä"), "%aä");
        assert_eq!(unpercent("/home/user/50%ok/ä.png"), "/home/user/50%ok/ä.png");
        assert_eq!(unpercent("%ä"), "%ä");
        assert_eq!(unpercent("done%"), "done%");
        assert_eq!(unpercent("%2"), "%2");
        assert_eq!(unpercent("/home/user/caf%C3%A9/a%20b.png"), "/home/user/café/a b.png");
        assert_eq!(unpercent("/home/user/caf%c3%a9"), "/home/user/café");
        assert_eq!(unpercent("/home/user/100%25.png"), "/home/user/100%.png");
    }

    #[test]
    fn a_wallpaper_file_url_decodes_the_same_way_a_bookmark_does() {
        assert_eq!(unpercent("/pic/caf%C3%A9%20wall.png"), "/pic/café wall.png");
        assert_eq!(unpercent("/pic/50%ok.png"), "/pic/50%ok.png", "a bare percent survives instead of eating the next bytes");
    }
}
