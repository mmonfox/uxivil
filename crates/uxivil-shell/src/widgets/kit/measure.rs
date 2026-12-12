

pub const TEXT_FAMILY: &str = "sans-serif";

pub fn text_px(s: &str, size: f32) -> f32 {
    fn w(c: char) -> f32 {
        match c {
            'i' | 'l' | 'j' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 0.28,
            't' | 'f' | 'r' | 'I' | ' ' | '-' | '(' | ')' | '[' | ']' => 0.36,
            'm' | 'w' => 0.85,
            'M' | 'W' => 0.95,
            c if c.is_ascii_uppercase() => 0.68,
            c if c.is_ascii_digit() => 0.57,
            c if c.is_ascii() => 0.55,
            _ => 1.0,
        }
    }
    thread_local! {
        static EM: std::cell::RefCell<std::collections::HashMap<char, f32>> = std::cell::RefCell::new(std::collections::HashMap::new());
    }
    EM.with(|cache| {
        let mut cache = cache.borrow_mut();
        s.chars()
            .map(|c| {
                let em = *cache.entry(c).or_insert_with(|| uxivil_core::glyphs::advance_em(TEXT_FAMILY, c).unwrap_or_else(|| w(c)));
                em * size
            })
            .sum()
    })
}

pub fn wrap_px(s: &str, max_px: f32, size: f32, max_lines: usize) -> Vec<String> {
    let max_lines = max_lines.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in s.split_whitespace() {
        let candidate = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
        if text_px(&candidate, size) <= max_px || current.is_empty() {
            current = candidate;
        } else {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.len() > max_lines {
        let rest = lines[max_lines - 1..].join(" ");
        lines.truncate(max_lines - 1);
        lines.push(rest);
    }
    lines.iter().map(|l| fit_px(l, max_px, size)).collect()
}

pub fn fit_px(s: &str, max_px: f32, size: f32) -> String {
    if text_px(s, size) <= max_px {
        return s.to_string();
    }
    let budget = max_px - text_px("…", size);
    let mut used = 0.0;
    let mut out = String::new();
    for c in s.chars() {
        let cw = text_px(&c.to_string(), size);
        if used + cw > budget {
            break;
        }
        used += cw;
        out.push(c);
    }
    format!("{}…", out.trim_end())
}

pub fn fit_mid_px(s: &str, max_px: f32, size: f32) -> String {
    if text_px(s, size) <= max_px {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let budget = max_px - text_px("…", size);
    let mut head = String::new();
    let mut tail = String::new();
    let mut used = 0.0;
    let mut front = 0;
    let mut back = chars.len();
    while front < back {
        let take_front = head.chars().count() <= tail.chars().count();
        let c = if take_front { chars[front] } else { chars[back - 1] };
        let cw = text_px(&c.to_string(), size);
        if used + cw > budget {
            break;
        }
        used += cw;
        if take_front {
            head.push(c);
            front += 1;
        } else {
            tail.insert(0, c);
            back -= 1;
        }
    }
    format!("{}…{}", head.trim_end(), tail.trim_start())
}

#[cfg(test)]
mod tests {
    use super::super::{content_alpha, surface_alpha};
    use super::*;

    #[test]
    fn fit_mid_px_keeps_the_start_and_the_extension() {
        assert_eq!(fit_mid_px("notes.md", 200.0, 12.0), "notes.md");
        let cut = fit_mid_px("a-very-long-holiday-photograph-name.jpeg", 90.0, 12.0);
        assert!(cut.contains('…'), "{cut}");
        assert!(text_px(&cut, 12.0) <= 90.0, "{cut}");
        assert!(cut.starts_with('a'), "{cut}");
        assert!(cut.ends_with("jpeg"), "the tail survives so the kind stays readable: {cut}");
        assert!(fit_mid_px("日本語のとても長いファイル名です.txt", 60.0, 12.0).contains('…'));
    }

    #[test]
    fn wrap_px_breaks_on_words_and_caps_the_line_count() {
        assert_eq!(wrap_px("Kate", 100.0, 12.0, 3), vec!["Kate"]);
        let lines = wrap_px("Prism Launcher for Minecraft and more words here", 64.0, 10.5, 3);
        assert_eq!(lines.len(), 3);
        for l in &lines[..2] {
            assert!(text_px(l, 10.5) <= 64.0, "{l}");
        }
        assert!(lines[2].ends_with('…'));
    }

    #[test]
    fn a_line_budget_of_none_still_gives_one_line() {
        assert_eq!(wrap_px("Prism Launcher for Minecraft", 64.0, 10.5, 0).len(), 1, "no room asked for is still one line, never a panic");
        assert!(wrap_px("Prism Launcher for Minecraft", 64.0, 10.5, 0)[0].ends_with('…'));
        assert!(wrap_px("", 64.0, 10.5, 0).is_empty());
    }

    #[test]
    fn fit_px_cuts_with_an_ellipsis_within_budget() {
        assert_eq!(fit_px("Kate", 100.0, 12.0), "Kate");
        let cut = fit_px("Nightcode - how to be a very long title indeed", 100.0, 12.0);
        assert!(cut.ends_with('…'));
        assert!(text_px(&cut, 12.0) <= 100.0);
        assert!(!cut.contains(" …"));
    }

    #[test]
    fn the_surface_never_fades_slower_than_its_contents() {
        for i in 0..=100 {
            let a = i as f32 / 100.0;
            assert!(content_alpha(a) <= surface_alpha(a) + 1e-6, "at {a}");
            assert!((0.0..=1.0).contains(&content_alpha(a)) && (0.0..=1.0).contains(&surface_alpha(a)));
        }
        assert_eq!(content_alpha(1.0), 1.0);
        assert!(surface_alpha(0.8) >= 1.0);
        assert!(surface_alpha(0.3) > content_alpha(0.3));
    }

    #[test]
    fn wide_glyphs_measure_wider() {
        assert!(text_px("日本語", 12.0) > text_px("abc", 12.0));
    }
}
