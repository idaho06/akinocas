//! View ▸ Zoom math in / out (implementation-plan P6.4 loop c3; ADR 0027 §4; interaction.md §4):
//! the zoom step (`AppState::zoom`, −4..=8) scales the math size — each step by 10 % (P) — so
//! the formulas of entries that already exist are laid out again at the new size (the layout
//! cache and the row boxes must not keep the old size), and their rows grow with them.

mod common;
use common::*;

use eframe::egui::{Mesh, Rect};

/// The bounds of `mesh`'s vertices.
fn bounds(mesh: &Mesh) -> Rect {
    let mut rect = Rect::NOTHING;
    for v in &mesh.vertices {
        rect.extend_with(v.pos);
    }
    rect
}

/// The bounds of every glyph mesh of the last frame.
fn ink(h: &App) -> Rect {
    glyph_meshes(h)
        .iter()
        .map(bounds)
        .fold(Rect::NOTHING, |a, b| a.union(b))
}

/// View ▸ Zoom math in (`Alt+V`, `Z`), `n` times.
fn zoom_in(h: &mut App, n: usize) {
    for _ in 0..n {
        alt_letter(h, 'v');
        letter(h, 'z');
    }
}

/// View ▸ Zoom math out (`Alt+V`, `O`), `n` times.
fn zoom_out(h: &mut App, n: usize) {
    for _ in 0..n {
        alt_letter(h, 'v');
        letter(h, 'o');
    }
}

#[test]
fn zooming_in_grows_an_existing_entry_s_glyphs() {
    let mut h = app();
    author(&mut h, "x^2+1");
    let before = ink(&h).height();
    zoom_in(&mut h, 1);
    let after = ink(&h).height();
    let ratio = after / before;
    assert!(
        (1.05..1.15).contains(&ratio),
        "one step in: {before} -> {after} ({ratio})"
    );
}

#[test]
fn zooming_out_shrinks_them() {
    let mut h = app();
    author(&mut h, "x^2+1");
    let before = ink(&h).height();
    zoom_out(&mut h, 2);
    let after = ink(&h).height();
    let ratio = after / before;
    assert!(
        (0.75..0.88).contains(&ratio),
        "two steps out: {before} -> {after} ({ratio})"
    );
}

#[test]
fn the_rows_grow_with_the_math() {
    // Two fractions, taller than the `#n:` label at every zoom (a lone letter is not, and its
    // row is the label's): the distance from the first glyph's top to the last's spans the
    // first row's height, so it grows when the rows do.
    let mut h = app();
    author(&mut h, "a/b");
    author(&mut h, "c/d");
    let step = |h: &App| {
        let meshes = glyph_meshes(h);
        bounds(meshes.last().expect("d")).top() - bounds(&meshes[0]).top()
    };
    let before = step(&h);
    zoom_in(&mut h, 4);
    let after = step(&h);
    assert!(after > before * 1.3, "rows: {before} -> {after}");
}

#[test]
fn zooming_back_gives_the_original_size() {
    let mut h = app();
    author(&mut h, "x^2+1");
    let before = ink(&h);
    zoom_in(&mut h, 3);
    zoom_out(&mut h, 3);
    let after = ink(&h);
    assert!(
        (after.height() - before.height()).abs() < 0.5,
        "{before:?} vs {after:?}"
    );
}
