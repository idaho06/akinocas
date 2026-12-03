//! S3.5: glyph rasterizer and pixel-grid placement (painter B).

use s3_render::FONTS;
use s3_render::paint::{mask_rect, snap_rect};
use s3_render::raster::{GlyphMask, Rasterizer};
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};

const LATIN_MODERN: usize = 0;

fn glyph_id(font: usize, c: char) -> u16 {
    let f = skrifa::FontRef::new(FONTS[font].1).unwrap();
    let id = f.charmap().map(c).unwrap().to_u32();
    u16::try_from(id).unwrap()
}

/// The outline's bounds in pixels at `px` per em, y up (font convention).
fn bounds(font: usize, id: u16, px: f32) -> (f32, f32, f32, f32) {
    let f = skrifa::FontRef::new(FONTS[font].1).unwrap();
    let b = f
        .glyph_metrics(Size::new(px), LocationRef::default())
        .bounds(skrifa::GlyphId::new(u32::from(id)))
        .unwrap();
    (b.x_min, b.y_min, b.x_max, b.y_max)
}

fn assert_near(actual: i64, expected: f32, what: &str) {
    assert!(
        (actual as f32 - expected).abs() <= 1.5,
        "{what}: {actual} vs {expected}"
    );
}

fn check_matches_outline(font: usize, c: char, px: f32) -> GlyphMask {
    let id = glyph_id(font, c);
    let mut r = Rasterizer::new();
    let mask = r.glyph(font, id, px).cloned().expect("ink");
    let (x0, y0, x1, y1) = bounds(font, id, px);
    assert_eq!(mask.alpha.len(), (mask.width * mask.height) as usize);
    assert!(
        mask.alpha.iter().any(|&a| a > 200),
        "{c}: some pixel nearly covered"
    );
    assert_near(i64::from(mask.width), x1 - x0, "width");
    assert_near(i64::from(mask.height), y1 - y0, "height");
    assert_near(i64::from(mask.left), x0, "left");
    assert_near(i64::from(mask.top), -y1, "top (y down)");
    mask
}

#[test]
fn x_at_32_px_matches_its_outline() {
    let mask = check_matches_outline(LATIN_MODERN, 'x', 32.0);
    assert!(mask.top < 0, "x sits above the baseline");
}

#[test]
fn descender_reaches_below_the_baseline() {
    let mask = check_matches_outline(LATIN_MODERN, 'g', 32.0);
    assert!(mask.top + i32::try_from(mask.height).unwrap() > 0);
}

#[test]
fn works_for_every_font() {
    for font in 0..FONTS.len() {
        check_matches_outline(font, 'x', 24.0);
        check_matches_outline(font, '∑', 24.0);
    }
}

#[test]
fn double_size_gives_about_double_mask() {
    let id = glyph_id(LATIN_MODERN, 'x');
    let mut r = Rasterizer::new();
    let small = r.glyph(LATIN_MODERN, id, 32.0).cloned().unwrap();
    let big = r.glyph(LATIN_MODERN, id, 64.0).cloned().unwrap();
    assert_near(i64::from(big.width), 2.0 * small.width as f32, "width");
    assert_near(i64::from(big.height), 2.0 * small.height as f32, "height");
}

#[test]
fn second_request_hits_the_cache() {
    let id = glyph_id(LATIN_MODERN, 'x');
    let mut r = Rasterizer::new();
    assert_eq!(r.misses(), 0);
    r.glyph(LATIN_MODERN, id, 32.0);
    assert_eq!(r.misses(), 1);
    r.glyph(LATIN_MODERN, id, 32.0);
    assert_eq!(r.misses(), 1);
    r.glyph(LATIN_MODERN, id, 33.0);
    assert_eq!(r.misses(), 2, "another size is another entry");
    r.glyph(1, glyph_id(1, 'x'), 32.0);
    assert_eq!(r.misses(), 3, "another font is another entry");
}

#[test]
fn glyph_without_ink_is_none_and_cached() {
    let id = glyph_id(LATIN_MODERN, ' ');
    let mut r = Rasterizer::new();
    assert!(r.glyph(LATIN_MODERN, id, 32.0).is_none());
    assert!(r.glyph(LATIN_MODERN, id, 32.0).is_none());
    assert_eq!(r.misses(), 1);
}

#[test]
fn unknown_glyph_or_font_is_none() {
    let mut r = Rasterizer::new();
    assert!(r.glyph(LATIN_MODERN, u16::MAX, 32.0).is_none());
    assert!(r.glyph(FONTS.len(), 1, 32.0).is_none());
}

// ---- placement -------------------------------------------------------------------------------

fn mask(width: u32, height: u32, left: i32, top: i32) -> GlyphMask {
    GlyphMask {
        width,
        height,
        left,
        top,
        alpha: vec![0; (width * height) as usize],
    }
}

#[test]
fn mask_is_drawn_one_to_one_at_scale_one() {
    let m = mask(10, 12, 1, -9);
    assert_eq!(mask_rect(5.0, 20.0, &m, 1.0), [6.0, 11.0, 10.0, 12.0]);
}

#[test]
fn origin_snaps_to_the_nearest_physical_pixel() {
    let m = mask(10, 12, 1, -9);
    assert_eq!(mask_rect(5.4, 20.6, &m, 1.0), [6.0, 12.0, 10.0, 12.0]);
}

#[test]
fn hidpi_mask_is_one_texel_per_physical_pixel() {
    let m = mask(20, 24, 2, -18);
    // origin 5.3 pt × 2 = 10.6 px → 11 px; 20.2 pt × 2 = 40.4 px → 40 px
    assert_eq!(mask_rect(5.3, 20.2, &m, 2.0), [6.5, 11.0, 10.0, 12.0]);
}

#[test]
fn fractional_scale_lands_on_whole_physical_pixels() {
    let m = mask(15, 18, 1, -13);
    let [x, y, w, h] = mask_rect(3.1, 7.7, &m, 1.5);
    for v in [x * 1.5, y * 1.5, w * 1.5, h * 1.5] {
        assert!((v - v.round()).abs() < 1e-4, "{v} is not a whole pixel");
    }
    assert_eq!([w, h], [10.0, 12.0]);
}

#[test]
fn rule_edges_round_to_pixels() {
    assert_eq!(snap_rect(1.2, 3.4, 10.0, 2.2, 1.0), [1.0, 3.0, 10.0, 3.0]);
    let [x, y, w, h] = snap_rect(1.2, 3.4, 10.0, 0.9, 2.0);
    for v in [x * 2.0, y * 2.0, w * 2.0, h * 2.0] {
        assert!((v - v.round()).abs() < 1e-4, "{v}");
    }
}

#[test]
fn thin_rule_keeps_one_physical_pixel() {
    let [_, _, w, h] = snap_rect(1.0, 3.45, 10.0, 0.05, 1.0);
    assert_eq!((w, h), (10.0, 1.0));
    let [_, _, _, h2] = snap_rect(1.0, 3.45, 10.0, 0.05, 2.0);
    assert_eq!(h2, 0.5, "one physical pixel at scale 2");
}
