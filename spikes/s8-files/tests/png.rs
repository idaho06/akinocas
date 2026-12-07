//! The pure part of the PNG route: crop a screenshot to a rect and encode it.

use eframe::egui::{Color32, ColorImage, Rect, pos2};
use s8_files::{config_dir, crop_png};

#[test]
fn a_cropped_region_encodes_with_its_size_and_colours() {
    let mut image = ColorImage::new([40, 30], vec![Color32::BLUE; 40 * 30]);
    for y in 10..20 {
        for x in 10..30 {
            image.pixels_mut()[y * 40 + x] = Color32::RED;
        }
    }
    // 2 pixels per point: the rect (5,5)-(15,10) in points is (10,10)-(30,20) in pixels.
    let bytes = crop_png(&image, Rect::from_min_max(pos2(5.0, 5.0), pos2(15.0, 10.0)), 2.0).unwrap();
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (20, 10));
    assert!(buf.chunks(4).all(|p| p == [255, 0, 0, 255]));
}

#[test]
fn there_is_a_config_dir() {
    let dir = config_dir().expect("a config dir");
    assert!(dir.ends_with("akinocas") || dir.to_string_lossy().contains("akinocas"));
}
