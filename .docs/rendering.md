# AkinoCAS — Math rendering

> Direction Decided (ADR 0004). Library choice: `formulary` preferred, final after spike S3.
> Everything about painting is **Proposed/Unverified** until the spike.

## 1. Goal

LaTeX-quality typesetting of every entry and of the live preview, with a visible highlight of the
selected subexpression, at interactive speed, on Linux and Windows.

## 2. Pipeline

```
Expr + Option<Path>  ──(acas-expr: MathML printer)──▶  Presentation MathML string
                                                         │  selected subtree wrapped in
                                                         │  <mrow mathbackground="…">
                                                         ▼
                               (acas-render: formulary::parse + layout, OpenType MATH font)
                                                         ▼
                                   DisplayList { glyphs by id, rules, highlight rects }
                                                         ▼
                         (acas-app: painter — glyph meshes or cached glyph textures)
                                                         ▼
                                                   egui Painter
```

LaTeX printing (`acas-expr`) is a separate path, used only for export and clipboard.

## 3. MathML printing rules (Proposed; each becomes a snapshot test)

| AST | MathML idea | Display |
|---|---|---|
| `Div(a, b)` | `<mfrac>` | stacked fraction (inline `a/b` inside exponents, P) |
| `Pow(a, b)` | `<msup>` | parenthesize `a` if it is not an atom |
| `Call(sqrt, [a])` | `<msqrt>` | radical |
| `Pow(a, 1/n)` | `<msup>` (P: as written; no automatic radical) | as written |
| `Mul(2, x, y)` | `<mn>2</mn><mo>&#x2062;</mo><mi>x</mi>…` (invisible times) | `2xy` |
| `Mul(2, 3)` | visible `<mo>·</mo>` between numbers | `2·3` |
| `Mul(a, b+c)` | parenthesized sum | `a(b+c)` |
| `Neg(a)` | `<mo>−</mo>` | `−a` |
| `Call(f, args)` | `<mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo>…<mo>)</mo></mrow>` (function application) | `f(x)` |
| `Diff(f, x, 1)` | `<mfrac><mi>d</mi><mrow><mi>d</mi><mi>x</mi></mrow></mfrac>` + f | d/dx f |
| `Integral(f, x, a, b)` | `<munderover><mo>∫</mo>…` (large operator) + `dx` | ∫ₐᵇ f dx |
| `Sum`/`Product` | `<munderover><mo>∑</mo>…` | ∑ / ∏ with limits |
| `Limit(f, x, p)` | `<munder><mo>lim</mo>…` | lim_{x→p} |
| `Matrix` | `<mtable>` inside stretchy brackets | matrix |
| `Define(lhs, rhs)` | `<mo>≔</mo>` | `f(x) ≔ …` |
| Greek names | `<mi>α</mi>` | α |
| multi-letter names | `<mi>rate</mi>` (upright for multi-letter, P) | rate |

Highlight (Proposed): the printer **always** wraps every AST node in its own `<mrow>`, selected or
not; selection only adds the attribute `mathbackground="#3a5f9f55"` (color from the theme) to the
`mrow` of the selected node. Because the element structure is identical for every selection, the
geometry is identical by construction (verify that `mathbackground` itself never affects layout).
Nodes printed without their own element otherwise (e.g. one factor of an invisible-times product)
get one anyway.

**Acceptance criterion (S3):** layout positions are identical for every selection of the same
expression (otherwise formulas jitter as the selection moves); also check that the extra `mrow`s do
not change spacing compared with minimal MathML (operator spacing in MathML can depend on `mrow`
grouping).

## 4. Fonts

- Default (P): **Latin Modern Math** (closest to LaTeX's default look) or **New Computer Modern Math**.
- Alternatives: STIX Two Math.
- Fonts are bundled with the app (`assets/fonts/`), licenses **Unverified** (believed GUST / OFL);
  check and record in `assets/fonts/LICENSES.md` when vendoring.
- UI text (menus, status bar) uses egui's default font; math uses the math font.

## 5. Painting glyphs in egui (decided in spike S3)

egui's text API draws shaped Unicode text, not arbitrary glyph ids (**Unverified** — check against
the egui version in use during S3); math layout produces glyph ids
(stretchy delimiters, large operators and size variants have no code point). Options:

| Option | How | Pros | Cons |
|---|---|---|---|
| A. Tessellated outlines | `skrifa` outline → path → triangulate (e.g. `lyon`) → `egui::Mesh` | resolution independent; crisp at any zoom | no hinting; AA depends on MSAA/feathering; tessellation cost (cache per glyph) |
| B. Rasterized glyph textures | `skrifa` outline → rasterize (e.g. `tiny-skia` or `zeno`) at the needed pixel size → texture atlas | best small-size quality, cheap drawing | re-rasterize on zoom/DPI change; atlas management |
| C. `latex-rust` egui backend | use its tessellation | already works | ties us to `latex-rust` and egui 0.36 |

Proposed: try B first (text quality at normal sizes matters most), keep A as fallback.

## 6. Caching and performance

- `DisplayList` cache keyed by `(entry id, selection path, font size, theme)`; invalidated on change.
- The live preview re-lays-out on every keystroke; target < 2 ms for typical one-line expressions
  (**Unverified**; measured in S3).
- Glyph cache keyed by `(glyph id, pixel size)`.

## 7. Spike S3 — renderer comparison (Phase 0)

Corpus: ~30 formulas covering fractions, nested radicals, scripts, big operators with limits,
matrices, stretchy parentheses, long sums, Greek, definitions.

| Criterion | Pass if |
|---|---|
| Quality | owner judges output "LaTeX-like" on screenshots (needs a display session) |
| Highlight | selected subtree visibly highlighted; **geometry unchanged** by the wrapper |
| Speed | layout of the preview corpus < 2 ms per formula on the dev machine |
| egui compatibility | works with the egui version chosen in Phase 0 |
| Windows | builds and runs on Windows |

Compare `formulary` (MathML) and `latex-rust` (LaTeX). Choose one; record the outcome as ADR 0016.
