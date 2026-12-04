//! Pixel-grid placement (P2.7a; ADR 0016 §3). Adapted from spike S3's placement tests.

use acas_app::raster::GlyphBox;
use acas_app::snap::{mask_rect, snap_rect};

fn bbox(width: u32, height: u32, left: i32, top: i32) -> GlyphBox {
    GlyphBox {
        width,
        height,
        left,
        top,
    }
}

fn assert_whole_pixels(rect: [f32; 4], ppp: f32) {
    for v in rect.map(|v| v * ppp) {
        assert!((v - v.round()).abs() < 1e-4, "{v} is not a whole pixel");
    }
}

#[test]
fn mask_is_drawn_one_to_one_at_scale_one() {
    let b = bbox(10, 12, 1, -9);
    assert_eq!(mask_rect(5.0, 20.0, &b, 1.0), [6.0, 11.0, 10.0, 12.0]);
}

#[test]
fn origin_snaps_to_the_nearest_physical_pixel() {
    let b = bbox(10, 12, 1, -9);
    assert_eq!(mask_rect(5.4, 20.6, &b, 1.0), [6.0, 12.0, 10.0, 12.0]);
}

#[test]
fn hidpi_mask_is_one_texel_per_physical_pixel() {
    let b = bbox(20, 24, 2, -18);
    // origin 5.3 pt × 2 = 10.6 px → 11 px; 20.2 pt × 2 = 40.4 px → 40 px
    assert_eq!(mask_rect(5.3, 20.2, &b, 2.0), [6.5, 11.0, 10.0, 12.0]);
}

#[test]
fn fractional_scale_lands_on_whole_physical_pixels() {
    let b = bbox(15, 18, 1, -13);
    let rect = mask_rect(3.1, 7.7, &b, 1.5);
    assert_whole_pixels(rect, 1.5);
    assert_eq!([rect[2], rect[3]], [10.0, 12.0]);
}

#[test]
fn rule_edges_round_to_pixels() {
    assert_eq!(snap_rect(1.2, 3.4, 10.0, 2.2, 1.0), [1.0, 3.0, 10.0, 3.0]);
    assert_whole_pixels(snap_rect(1.2, 3.4, 10.0, 0.9, 2.0), 2.0);
    assert_whole_pixels(snap_rect(1.2, 3.4, 10.0, 0.9, 1.5), 1.5);
}

#[test]
fn thin_rule_keeps_one_physical_pixel() {
    let [_, _, w, h] = snap_rect(1.0, 3.45, 10.0, 0.05, 1.0);
    assert_eq!((w, h), (10.0, 1.0));
    let [_, _, _, h2] = snap_rect(1.0, 3.45, 10.0, 0.05, 2.0);
    assert_eq!(h2, 0.5, "one physical pixel at scale 2");
}
