//! The glyph atlas (P2.7a; ADR 0016 §3): one cache by (font, glyph, pixel size), masks packed into
//! square pages, dirty regions for upload.

mod common;
use common::*;

use acas_app::atlas::{AtlasSlot, GlyphAtlas, GlyphKey, PixelRect};
use acas_app::raster::rasterize;
use acas_render::MathFont;
use skrifa::MetadataProvider;

const STIX: MathFont = MathFont::STIX_TWO_MATH;
const LM: MathFont = MathFont::LATIN_MODERN_MATH;

/// The texels of `slot` copied out of its page.
fn texels(atlas: &GlyphAtlas, slot: &AtlasSlot) -> Vec<u8> {
    let page = &atlas.pages()[slot.page];
    let mut out = Vec::new();
    for row in slot.y..slot.y + slot.bbox.height {
        let start = (row * page.size + slot.x) as usize;
        out.extend_from_slice(&page.alpha[start..start + slot.bbox.width as usize]);
    }
    out
}

fn overlaps(a: PixelRect, b: PixelRect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn contains(outer: PixelRect, inner: PixelRect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.w <= outer.x + outer.w
        && inner.y + inner.h <= outer.y + outer.h
}

/// Up to `n` glyph ids with ink, from 'a'… and other mapped characters of `font`.
fn inked_ids(font: &MathFont, n: usize) -> Vec<u16> {
    ('!'..='~')
        .chain('α'..='ω')
        .filter_map(|c| {
            let f = skrifa::FontRef::new(font.bytes).ok()?;
            let id = u16::try_from(f.charmap().map(c)?.to_u32()).ok()?;
            rasterize(font, id, 24.0).map(|_| id)
        })
        .take(n)
        .collect()
}

#[test]
fn key_rounds_to_quarter_pixels() {
    let id = glyph_id(&STIX, 'x');
    assert_eq!(
        GlyphKey::new(&STIX, id, 20.0),
        GlyphKey::new(&STIX, id, 20.1)
    );
    assert_ne!(
        GlyphKey::new(&STIX, id, 20.0),
        GlyphKey::new(&STIX, id, 20.25)
    );
    assert_ne!(GlyphKey::new(&STIX, id, 20.0), GlyphKey::new(&LM, id, 20.0));
    assert_eq!(GlyphKey::new(&STIX, id, 20.0).quarter_px, 80);
}

#[test]
fn the_same_glyph_is_rasterised_once() {
    let id = glyph_id(&STIX, 'x');
    let mut atlas = GlyphAtlas::new(256);
    assert_eq!(atlas.rasterized(), 0);
    let first = atlas.glyph(&STIX, id, 20.0).expect("ink");
    let again = atlas.glyph(&STIX, id, 20.0).expect("ink");
    assert_eq!(first, again);
    assert_eq!(atlas.rasterized(), 1);
}

#[test]
fn another_size_or_font_is_another_entry() {
    let mut atlas = GlyphAtlas::new(256);
    let a = atlas.glyph(&STIX, glyph_id(&STIX, 'x'), 20.0).expect("ink");
    let b = atlas.glyph(&STIX, glyph_id(&STIX, 'x'), 30.0).expect("ink");
    let c = atlas.glyph(&LM, glyph_id(&LM, 'x'), 20.0).expect("ink");
    assert_eq!(atlas.rasterized(), 3);
    assert_ne!(a, b);
    assert_ne!(a, c);
}

#[test]
fn a_glyph_without_ink_is_none_and_cached() {
    let id = glyph_id(&STIX, ' ');
    let mut atlas = GlyphAtlas::new(256);
    assert!(atlas.glyph(&STIX, id, 20.0).is_none());
    assert!(atlas.glyph(&STIX, id, 20.0).is_none());
    assert_eq!(atlas.rasterized(), 1);
}

#[test]
fn the_slot_holds_the_rasterised_mask() {
    let id = glyph_id(&STIX, '∑');
    let mut atlas = GlyphAtlas::new(256);
    let _ = atlas.glyph(&STIX, glyph_id(&STIX, 'x'), 20.0);
    let slot = atlas.glyph(&STIX, id, 24.0).expect("ink");
    let mask = rasterize(&STIX, id, 24.0).expect("ink");
    assert_eq!(slot.bbox, mask.bbox);
    assert_eq!(texels(&atlas, &slot), mask.alpha);
}

#[test]
fn slots_never_overlap_and_stay_inside_their_page() {
    let ids = inked_ids(&STIX, 60);
    assert!(ids.len() >= 40, "enough glyphs: {}", ids.len());
    let mut atlas = GlyphAtlas::new(64);
    let slots: Vec<AtlasSlot> = ids
        .iter()
        .map(|&id| atlas.glyph(&STIX, id, 24.0).expect("ink"))
        .collect();
    assert!(atlas.pages().len() > 1, "a small page fills up");
    for page in atlas.pages() {
        assert_eq!(page.alpha.len(), (page.size * page.size) as usize);
    }
    for (i, a) in slots.iter().enumerate() {
        let size = atlas.pages()[a.page].size;
        assert!(a.x + a.bbox.width <= size && a.y + a.bbox.height <= size);
        for b in &slots[i + 1..] {
            assert!(
                a.page != b.page || !overlaps(a.rect(), b.rect()),
                "{a:?} overlaps {b:?}"
            );
        }
    }
    for (slot, &id) in slots.iter().zip(&ids) {
        let mask = rasterize(&STIX, id, 24.0).expect("ink");
        assert_eq!(texels(&atlas, slot), mask.alpha, "glyph {id} intact");
    }
}

#[test]
fn a_glyph_larger_than_a_page_gets_a_page_that_fits() {
    let mut atlas = GlyphAtlas::new(16);
    let slot = atlas
        .glyph(&STIX, glyph_id(&STIX, '∑'), 120.0)
        .expect("ink");
    let page = &atlas.pages()[slot.page];
    assert!(slot.bbox.width > 16 || slot.bbox.height > 16);
    assert!(slot.x + slot.bbox.width <= page.size);
    assert!(slot.y + slot.bbox.height <= page.size);
}

#[test]
fn new_slots_are_reported_dirty_once() {
    let mut atlas = GlyphAtlas::new(256);
    assert!(atlas.take_dirty().is_empty());
    let a = atlas.glyph(&STIX, glyph_id(&STIX, 'x'), 20.0).expect("ink");
    let b = atlas.glyph(&STIX, glyph_id(&STIX, 'y'), 20.0).expect("ink");
    let dirty = atlas.take_dirty();
    for slot in [a, b] {
        assert!(
            dirty
                .iter()
                .any(|&(page, r)| page == slot.page && contains(r, slot.rect())),
            "{slot:?} not in {dirty:?}"
        );
    }
    assert!(atlas.take_dirty().is_empty(), "cleared");
    let _ = atlas.glyph(&STIX, glyph_id(&STIX, 'x'), 20.0);
    assert!(atlas.take_dirty().is_empty(), "a cache hit changes nothing");
}

#[test]
fn the_dirty_regions_are_one_rect_per_page() {
    // Many new glyphs in one frame are uploaded as one patch per page, not one per glyph (P6.9).
    let mut atlas = GlyphAtlas::new(256);
    let slots: Vec<AtlasSlot> = inked_ids(&STIX, 40)
        .into_iter()
        .filter_map(|id| atlas.glyph(&STIX, id, 20.0))
        .collect();
    assert!(slots.len() > 1);
    let dirty = atlas.take_dirty();
    let mut pages: Vec<usize> = dirty.iter().map(|&(page, _)| page).collect();
    pages.dedup();
    assert_eq!(pages.len(), dirty.len(), "one rect per page: {dirty:?}");
    for slot in &slots {
        assert!(
            dirty
                .iter()
                .any(|&(page, r)| page == slot.page && contains(r, slot.rect())),
            "{slot:?} not in {dirty:?}"
        );
    }
}
