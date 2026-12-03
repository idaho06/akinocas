# Spike S3 — math renderer comparison

- **Date:** 2026-12-03
- **Result:** **passed** — `formulary` + our glyph-texture painter (painter B) meets every
  criterion of [rendering.md](../rendering.md) §7; decision in ADR 0016.
- **Code:** `spikes/s3-render/` — `just spike s3-render` (comparison window),
  `just spike s3-render --timing`, `just spike s3-render --geometry`, `just spike-test s3-render`.

## Setup

- `formulary =0.3.0` (default features: `svg`, `shaping` on), `latex-rust =3.0.3` (`std`, `png`;
  its `egui` feature pins egui/epaint `=0.36.2`, so its own painter cannot be used with egui 0.38),
  `eframe =0.38.0`, `skrifa =0.49.0` + `tiny-skia 0.11` (painter B), `acas-expr` (corpus LaTeX).
- Fonts (committed, `spikes/s3-render/fonts/LICENSES.md`): Latin Modern Math 1.959 (GUST Font
  License), New Computer Modern Math (package 8.1.1, GUST Font License), STIX Two Math 2.12
  (OFL-1.1). latex-rust takes them through `MathFont::from_bytes(&'static [u8])`, so both
  renderers were compared with the same three fonts.
- `skrifa` versions in the tree: 0.39 (latex-rust), 0.46 (formulary), 0.49 (epaint 0.38 and
  painter B).
- Corpus: 33 formulas (`src/corpus.rs`): fractions, nested radicals, scripts, power tower, big
  operators with limits, integrals, limits, derivatives, matrices, vectors, stretchy delimiters,
  long sums, Greek, definitions, relations. MathML hand-written in the shape the P1.11 printer
  would produce (every compound node in its own `<mrow>`); LaTeX from our parser + `print_latex`;
  7 formulas also in minimal MathML.
- Both libraries' output is converted to one egui-free `DisplayList` (glyph ids + positions, rules,
  backgrounds; `src/layout.rs`, `src/latex.rs`) and painted by the same painter, so the layouts are
  compared on equal terms. latex-rust's own PNG is shown as a third reference row.

## Criteria (rendering.md §7)

| Criterion | formulary + painter B | latex-rust |
|---|---|---|
| Quality (owner, screenshots) | **pass** — "looks great … correct for all the cases" | looks as good, painted with our painter |
| Highlight, geometry unchanged | **pass** — 0 of 426 variants move anything | **fail** — `\colorbox` moves glyphs (3–10 units at size 20); only `\color` (text colour) leaves layout alone |
| Speed, < 2 ms per formula | **pass** — mean 10–12 µs, worst 29 µs (Linux) | pass — mean 110–127 µs, worst 381 µs (Linux); worst 1.46 ms in the Windows VM |
| egui 0.38 | **pass** — layout is egui-free; painter is ours | own painter needs egui 0.36.2; layout usable under our painter |
| Windows | **pass** — builds, tests pass, owner confirmed on the VM screen | same |

## Details

### Speed (`--timing`, release, 200 runs per formula, size 20)

Full per-keystroke path: string → parse → layout → our `DisplayList`.

| Machine | Font | formulary mean / worst | latex-rust mean / worst |
|---|---|---|---|
| Linux (dev machine) | Latin Modern Math | 11.9 / 26.7 µs | 127.2 / 357.6 µs |
| | New Computer Modern Math | 10.2 / 27.4 µs | 110.3 / 360.0 µs |
| | STIX Two Math | 10.6 / 28.7 µs | 110.4 / 380.6 µs |
| Windows 11 VM (4 vCPU) | Latin Modern Math | 19.3 / 75.8 µs | 192.2 / 1456.6 µs |
| | New Computer Modern Math | 21.0 / 96.8 µs | 180.3 / 1422.8 µs |
| | STIX Two Math | 21.5 / 196.2 µs | 189.6 / 1316.7 µs |

### Highlight geometry (`--geometry`)

- **formulary:** `mathbackground` on each of the 426 selectable elements (every element except
  `mo`, `mtr`, `mtd`, `mspace`) leaves every glyph and rule exactly where it was and yields exactly
  one background rect — all three fonts, Linux and Windows.
- **Wrapped vs minimal MathML:** identical or ≤ 7.6·10⁻⁶ at size 20 (float rounding). The extra
  `<mrow>`s of rendering.md §3 do not change spacing.
- **Follow-up for P1.11 (2026-12-03, Linux):** two formulas added. One wraps a negative term as
  `<mrow><mo form="infix">−</mo>b</mrow>` (rendering.md ML5). The other wraps a limit direction in
  its own `<mrow>` (ML2). Both lay out like their flat forms (identical, or ≤ 7.6·10⁻⁶ in STIX).
  0 of 442 highlight variants move anything.
- **latex-rust:** `\colorbox` pads by 3 mu and makes the box an Inner atom, so glyphs move in every
  case (under `\sqrt` even the item list changes). `\color` changes nothing.
- latex-rust accepts colours only as `[HTML]{rrggbb}`; the harness rewrites `{#rrggbb}`.

### Can egui 0.38 draw a glyph by id? (S3.4)

No public API. `epaint::text` keeps the glyph atlas (`glyph_atlas`, `allocate_outline(face,
glyph_id, …)`) private; text enters as strings and egui shapes it. The only hook,
`GlyphRasterizer` (`FontPriority::Highest`), is asked per grapheme cluster, not per glyph id
(mapping private-use code points to glyph ids would work, but awkwardly). So we draw glyphs
ourselves.

### Painter B (glyph textures)

skrifa outline → tiny-skia anti-aliased fill at the **physical** pixel size (points ×
`pixels_per_point`) → coverage mask, cached by (font, glyph id, size in quarter pixels) → one egui
texture per glyph (`TextureOptions::NEAREST`), drawn 1:1 on an origin snapped to the physical pixel
grid; rules and backgrounds snapped to whole pixels, at least one pixel thick. The spike uses one
texture per glyph; the app should use an atlas. Painter A (tessellated outlines) was **not
needed**.

### Owner's live test (Linux/Wayland and the Windows VM, 2026-12-03)

- formulary + painter B correct for every formula; same output on Windows (DX12).
- Scale factor: `pixels_per_point` 1.00 on both Linux and the Windows VM. The HiDPI placement
  rules (physical pixel size, snapped origin) are unit-tested at 1, 1.5 and 2, but scales above 1
  were **not checked on screen** (Unverified; check in the real app, Phase 2).
- No jitter while tabbing the highlight through every element.
- Latin Modern Math and New Computer Modern Math look nearly identical; STIX Two Math is a bit
  bolder and better on a dark background. The owner prefers **STIX Two Math** and wants the math
  font to be **user-selectable**.

### Findings for P1.11 (MathML printer)

- A negative term of a sum prints as `<mo>−</mo>` + operand, without its own `<mrow>` (wrapped, the
  `−` becomes a prefix operator with prefix spacing).
- Integrals use `<msubsup>` (limits beside the sign, like `\int_a^b`), not `<munderover>` as the
  table in rendering.md §3 says.
- **Decided (owner, 2026-12-03): power after the subscript** (`msup(msub)`). `x_1^2`: formulary draws `msup(msub(x,1),2)` with the power after the subscript (the
  owner's taste; mirrors our AST name `x_1`); latex-rust stacks `x_{1}^{2}` (TeX convention;
  `msubsup` would do the same in MathML and match the LaTeX export).
- `\lfloor … \rfloor` (LaTeX export T9) does not stretch around a fraction; MathML `⌊ ⌋` does.

### Notes

- Clean release build of the spike: 4 min 57 s on the Windows VM (S4 measures build times).
- During the first Windows attempt the VirtualBox GUI process segfaulted in Qt on the host right
  after a USB device change; unrelated to the spike.
