use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct DirSpec {
    pub path: String,
    pub size: u32,
    pub min_size: u32,
    pub max_size: u32,
    pub threshold: u32,
    pub kind: DirType,
    pub context: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirType {
    Fixed,
    Scalable,
    Threshold,
}

pub(super) fn parse_index(text: &str) -> (Vec<DirSpec>, Vec<String>) {
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_kv: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(name) = current_name.take() {
                sections.push((name, std::mem::take(&mut current_kv)));
            }
            current_name = Some(line[1..line.len() - 1].to_string());
        } else if let Some((k, v)) = line.split_once('=') {
            current_kv.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    if let Some(name) = current_name.take() {
        sections.push((name, current_kv));
    }

    let mut inherits: Vec<String> = Vec::new();
    let mut directory_names: Vec<String> = Vec::new();
    for (name, kv) in &sections {
        if name.eq_ignore_ascii_case("Icon Theme") {
            for (k, v) in kv {
                if k == "Inherits" {
                    inherits = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                } else if k == "Directories" {
                    directory_names = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                }
            }
        }
    }

    let mut dirs = Vec::new();
    for dir_name in &directory_names {
        let kv = sections.iter().find(|(n, _)| n == dir_name).map(|(_, kv)| kv);
        let kv = match kv {
            Some(kv) => kv,
            None => continue,
        };
        let mut size: u32 = 48;
        let mut min_size: Option<u32> = None;
        let mut max_size: Option<u32> = None;
        let mut threshold: u32 = 2;
        let mut kind = DirType::Threshold;
        let mut context = String::new();
        for (k, v) in kv {
            match k.as_str() {
                "Size" => size = v.parse().unwrap_or(48),
                "MinSize" => min_size = v.parse().ok(),
                "MaxSize" => max_size = v.parse().ok(),
                "Threshold" => threshold = v.parse().unwrap_or(2),
                "Context" => context = v.clone(),
                "Type" => {
                    kind = match v.as_str() {
                        "Fixed" => DirType::Fixed,
                        "Scalable" => DirType::Scalable,
                        _ => DirType::Threshold,
                    };
                }
                _ => {}
            }
        }
        let min_size = min_size.unwrap_or(size);
        let max_size = max_size.unwrap_or(size);
        dirs.push(DirSpec {
            path: dir_name.clone(),
            size,
            min_size,
            max_size,
            threshold,
            kind,
            context,
        });
    }

    (dirs, inherits)
}

pub(super) fn strip_quotes(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('\'').unwrap_or(s);
    let s = s.strip_suffix('\'').unwrap_or(s);
    let s = s.strip_prefix('"').unwrap_or(s);
    let s = s.strip_suffix('"').unwrap_or(s);
    s.to_string()
}

pub(super) fn read_ini_value(path: &Path, section: &str, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let mut in_section = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line[1..line.len() - 1].eq_ignore_ascii_case(section);
            continue;
        }
        if in_section {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return Some(strip_quotes(v));
                }
            }
        }
    }
    None
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub const SAMPLE_INDEX: &str = "
[Icon Theme]
Name=Sample
Inherits=hicolor,gnome
Directories=48x48/apps,scalable/apps,16x16/status

[48x48/apps]
Size=48
Context=Applications
Type=Fixed

[scalable/apps]
Size=48
MinSize=16
MaxSize=256
Context=Applications
Type=Scalable

[16x16/status]
Size=16
Context=Status
Type=Threshold
Threshold=2
";

    #[test]
    fn parses_directories_and_inherits() {
        let (dirs, inherits) = parse_index(SAMPLE_INDEX);
        assert_eq!(inherits, vec!["hicolor".to_string(), "gnome".to_string()]);
        assert_eq!(dirs.len(), 3);
        assert_eq!(dirs[0].path, "48x48/apps");
        assert_eq!(dirs[0].kind, DirType::Fixed);
        assert_eq!(dirs[0].size, 48);
        assert_eq!(dirs[1].path, "scalable/apps");
        assert_eq!(dirs[1].kind, DirType::Scalable);
        assert_eq!(dirs[1].min_size, 16);
        assert_eq!(dirs[1].max_size, 256);
        assert_eq!(dirs[2].kind, DirType::Threshold);
        assert_eq!(dirs[2].threshold, 2);
    }

}
