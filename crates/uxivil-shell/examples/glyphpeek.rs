fn main() {
    let family = uxivil_shell::icons::FAMILY;
    let bytes = std::fs::read(uxivil_core::glyphs::font_path(family).expect("font")).expect("read");
    let font = swash::FontRef::from_index(&bytes, 0).expect("font ref");
    let mut ctx = swash::scale::ScaleContext::new();
    for arg in std::env::args().skip(1) {
        let cp = u32::from_str_radix(arg.trim_start_matches("0x"), 16).expect("hex");
        let ch = char::from_u32(cp).expect("char");
        let id = font.charmap().map(ch);
        if id == 0 {
            println!("{arg}: missing\n");
            continue;
        }
        let mut scaler = ctx.builder(font).size(24.0).hint(true).build();
        let Some(image) = swash::scale::Render::new(&[swash::scale::Source::Outline]).render(&mut scaler, id) else {
            println!("{arg}: no outline\n");
            continue;
        };
        let (w, h) = (image.placement.width as usize, image.placement.height as usize);
        println!("{arg}: {w}x{h}");
        for y in 0..h {
            let row: String = (0..w).map(|x| if image.data[y * w + x] > 96 { '#' } else { '.' }).collect();
            println!("  {row}");
        }
        println!();
    }
}
