fn main() {
    let path = std::env::args().nth(1).unwrap();
    let y: u32 = std::env::args().nth(2).unwrap().parse().unwrap();
    let img = image::open(&path).unwrap().to_rgba8();
    let w = img.width();
    let mut last = None;
    let mut edges = Vec::new();
    for x in 0..w {
        let p = img.get_pixel(x, y);
        let key = (p[0], p[1], p[2]);
        if last != Some(key) {
            edges.push((x, key));
            last = Some(key);
        }
    }
    println!("{path} row {y} edges: {:?}", edges);
}
