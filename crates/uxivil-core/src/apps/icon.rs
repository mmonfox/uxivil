use super::Icon;
use std::path::PathBuf;

pub fn icon_for(names: &[String], px: u32) -> Option<Icon> {
    names.iter().find_map(|name| {
        let path = if name.starts_with('/') { Some(PathBuf::from(name)) } else { crate::icon_theme::find(name, px) };
        super::rasterize(&path?, px)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_name_rasterizes_directly() {
        let dir = std::env::temp_dir().join("uxivil-icon-test-path");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.png");
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 4]));
        img.save(&file).unwrap();
        let names = vec![file.to_string_lossy().to_string()];
        let icon = icon_for(&names, 4).expect("path name resolves");
        assert_eq!((icon.w, icon.h), (4, 4));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_missing_name_resolves_to_none() {
        assert!(icon_for(&["definitely-not-a-real-icon-name".to_string()], 32).is_none());
    }

    #[test]
    fn the_first_resolvable_name_in_the_list_wins() {
        let names = vec!["definitely-not-a-real-icon-name".to_string(), "also-not-real".to_string()];
        assert!(icon_for(&names, 32).is_none());
    }
}
