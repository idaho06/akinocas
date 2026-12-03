# ADR 0016 — Math renderer: formulary + our glyph-texture painter, STIX Two Math by default

- **Status:** Decided (the owner accepted it as written, 2026-12-03). The owner's own judgements
  recorded here — quality, no jitter, STIX Two Math preferred, font user-selectable — were given in
  the spike's live test.
- **Date:** 2026-12-03
- **Background:** [research/spike-s3-render.md](../research/spike-s3-render.md); ADR 0004 (rendering
  pipeline), ADR 0010 (crates), ADR 0017 (egui 0.38).

## Context

ADR 0004 chose the pipeline (AST + selection → Presentation MathML → layout → display list →
egui) with `formulary` as the preferred layout library, final after spike S3. S3 compared
`formulary` 0.3.0 with `latex-rust` 3.0.3 on a 33-formula corpus against the criteria of
rendering.md §7, on Linux and Windows, with three OpenType MATH fonts.

## Decision

1. **Layout: `formulary`** (pinned exactly, `=0.3.x`), in `acas-render`, behind our own egui-free
   `DisplayList` (glyph ids + positions, rules, backgrounds). The MathML printer of P1.11 stays.
2. **Highlight:** `mathbackground` on the selected node's element, as rendering.md §3 says. The
   spike showed it never moves a glyph (0 of 426 variants) and the extra `<mrow>`s never change
   spacing.
3. **Painter B** in `acas-app`: glyph outlines (`skrifa`) rasterized with `tiny-skia` at the
   physical pixel size (points × `pixels_per_point`), cached by (font, glyph id, pixel size), drawn
   1:1 with nearest filtering on an origin snapped to the physical pixel grid; rules and
   backgrounds snapped to whole pixels, at least one pixel thick. The app keeps the glyphs in a
   texture atlas (the spike used one texture per glyph). Painter A (tessellated meshes) is not
   needed.
4. **Fonts:** **STIX Two Math** is the default math font (owner's preference); the bundled fonts
   are STIX Two Math, Latin Modern Math and New Computer Modern Math, and the user picks the math
   font in the settings. Fonts ship in `assets/fonts/` with their licenses (OFL-1.1, GUST Font
   License). Allowing any installed font with a MATH table (`formulary::MathFont::probe`) is a
   later option.
5. **`latex-rust` is not used.** Its `\colorbox` moves glyphs (only a text-colour highlight would
   be stable), its own painter needs egui 0.36, and it is about 10× slower. LaTeX stays an export
   format only (ADR 0004).

## Consequences

- P1.11 (MathML printer with highlight) can start; the spike's corpus (`spikes/s3-render/src/
  corpus.rs`) shows the expected MathML shape. Its findings go into the P1.11 rules: a negative term
  of a sum is `<mo>−</mo>` + operand without its own `<mrow>`; integrals use `<msubsup>`; a power of a
  subscripted name is `msup(msub)`, the power after the subscript (owner, 2026-12-03).
- `acas-render` depends on `formulary`; `acas-app` on `skrifa` and `tiny-skia` (the `skrifa`
  version egui uses, 0.49 with egui 0.38, to avoid a third copy).
- Preview layout costs about 10–30 µs per formula (≤ 0.2 ms worst in the Windows VM), so the live
  preview can re-lay-out on every keystroke without a cache; the `DisplayList` cache of
  rendering.md §6 is an optimisation, not a requirement.
- Painter B was judged on screen only at `pixels_per_point` 1.00 (Linux and Windows); its HiDPI
  rules are unit-tested at 1, 1.5 and 2. Check a scaled display (125 %, 200 %) once the app draws
  math (Unverified).
- Mouse click-to-select still needs a box → node map that formulary does not provide (ADR 0004);
  unchanged.

## Alternatives considered

- **latex-rust** as layout engine under our painter: works and looks as good, but the highlight
  moves glyphs and it is slower. Rejected (point 5).
- **latex-rust's egui backend:** pinned to egui 0.36.2. Rejected (ADR 0017).
- **Drawing glyphs through egui's text system:** egui 0.38 cannot draw by glyph id (private
  atlas; its `GlyphRasterizer` hook works per string). Rejected.
- **Painter A (tessellated outlines):** kept in reserve; painter B's quality was judged good.
