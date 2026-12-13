use std::collections::HashSet;
use std::path::Path;

use engine::chat;

fn rows() -> Vec<chat::Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("tests").join("fixtures").join("real_chat_ic.png");
    let mut rows = chat::extract_rows(&image::open(path).unwrap().to_rgb8());
    for r in rows.iter_mut() {
        r.keep = true;
    }
    rows
}

#[test]
fn backing_puts_a_box_under_every_line() {
    let rows = rows();
    for scale in [1.0, 1.25, 0.8] {
        let plain = chat::chat_layer(&rows, 2, 0, scale, None).unwrap();
        let boxed = chat::chat_layer(&rows, 2, 100, scale, None).unwrap();
        assert_eq!(boxed.pad, 0);
        assert_eq!(boxed.painted, plain.painted);
        let im = &boxed.image;
        assert!((0..im.height()).all(|y| im.get_pixel(0, y)[3] == 255), "scale {scale}: gap between line boxes");
        let ends: HashSet<u32> = (0..im.height()).map(|y| (0..im.width()).rev().find(|&x| im.get_pixel(x, y)[3] > 0).unwrap()).collect();
        assert!(ends.len() > 2, "scale {scale}: boxes should follow line lengths");
        let half = chat::chat_layer(&rows, 2, 70, scale, None).unwrap();
        assert!((178..=179).contains(&half.image.get_pixel(0, half.image.height() / 2)[3]));
    }
}
