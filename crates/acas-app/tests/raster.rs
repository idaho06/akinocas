//! Glyph rasterising (P2.7a; ADR 0016 §3). Adapted from spike S3's raster tests.

use acas_app::raster::{GlyphMask, rasterize};
use acas_render::MathFont;
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};

const LM: MathFont = MathFont::LATIN_MODERN_MATH;

fn glyph_id(font: &MathFont, c: char) -> u16 {
    let f = skrifa::FontRef::new(font.bytes).expect("font");
    let id = f.charmap().map(c).expect("mapped").to_u32();
    u16::try_from(id).expect("u16 id")
}

/// The outline's bounds in pixels at `px` per em, y up (font convention).
fn bounds(font: &MathFont, id: u16, px: f32) -> (f32, f32, f32, f32) {
    let f = skrifa::FontRef::new(font.bytes).expect("font");
    let b = f
        .glyph_metrics(Size::new(px), LocationRef::default())
        .bounds(skrifa::GlyphId::new(u32::from(id)))
        .expect("bounds");
    (b.x_min, b.y_min, b.x_max, b.y_max)
}

fn assert_near(actual: i64, expected: f32, what: &str) {
    assert!(
        (actual as f32 - expected).abs() <= 1.5,
        "{what}: {actual} vs {expected}"
    );
}

fn check_matches_outline(font: &MathFont, c: char, px: f32) -> GlyphMask {
    let id = glyph_id(font, c);
    let mask = rasterize(font, id, px).expect("ink");
    let b = mask.bbox;
    let (x0, y0, x1, y1) = bounds(font, id, px);
    assert_eq!(mask.alpha.len(), (b.width * b.height) as usize);
    assert!(
        mask.alpha.iter().any(|&a| a > 200),
        "{c}: some pixel nearly covered"
    );
    assert_near(i64::from(b.width), x1 - x0, "width");
    assert_near(i64::from(b.height), y1 - y0, "height");
    assert_near(i64::from(b.left), x0, "left");
    assert_near(i64::from(b.top), -y1, "top (y down)");
    mask
}

#[test]
fn x_at_32_px_matches_its_outline() {
    let mask = check_matches_outline(&LM, 'x', 32.0);
    assert!(mask.bbox.top < 0, "x sits above the baseline");
}

#[test]
fn descender_reaches_below_the_baseline() {
    let mask = check_matches_outline(&LM, 'g', 32.0);
    assert!(mask.bbox.top + i32::try_from(mask.bbox.height).expect("i32") > 0);
}

#[test]
fn works_for_every_bundled_font() {
    for font in MathFont::bundled() {
        check_matches_outline(font, 'x', 24.0);
        check_matches_outline(font, '∑', 24.0);
    }
}

#[test]
fn double_size_gives_about_double_mask() {
    let id = glyph_id(&LM, 'x');
    let small = rasterize(&LM, id, 32.0).expect("ink").bbox;
    let big = rasterize(&LM, id, 64.0).expect("ink").bbox;
    assert_near(i64::from(big.width), 2.0 * small.width as f32, "width");
    assert_near(i64::from(big.height), 2.0 * small.height as f32, "height");
}

#[test]
fn glyph_without_ink_is_none() {
    assert!(rasterize(&LM, glyph_id(&LM, ' '), 32.0).is_none());
}

#[test]
fn unknown_glyph_is_none() {
    assert!(rasterize(&LM, u16::MAX, 32.0).is_none());
}
