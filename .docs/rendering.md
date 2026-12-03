# AkinoCAS — Math rendering

> Direction Decided (ADR 0004). Spike S3 passed: `formulary` + our glyph-texture painter, STIX Two
> Math by default (ADR 0016, Decided); report in
> [`research/spike-s3-render.md`](research/spike-s3-render.md).

## 1. Goal

LaTeX-quality typesetting of every entry and of the live preview, with a visible highlight of the
selected subexpression, at interactive speed, on Linux and Windows.

## 2. Pipeline

```
Expr + Option<Path>  ──(acas-expr: MathML printer)──▶  Presentation MathML string
                                                         │  selected node's element gets
                                                         │  mathbackground="…" (§3, ML2)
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

## 3. MathML printing rules (P1.11; each becomes a snapshot test)

`print_mathml(&Expr, Option<&Path>, &MathTheme) -> String` writes the Presentation MathML that
`acas-render` lays out with formulary (ADR 0016). The rules follow the LaTeX rules of §3a, so the
screen and the export agree; the spike corpus (`spikes/s3-render/src/corpus.rs`) shows the shape.
The owner decided ML2's highlight extent, the split nodes and ML3's `e`/`i` (2026-12-03); the rest
mirrors the Decided T-rules.

- **ML1 (D) Output.** A whole document, `<math display="block">…</math>`, with no whitespace
  between elements. The minus sign is U+2212 `−`. Invisible times and function application are
  written as `&#x2062;` and `&#x2061;`. Text is XML-escaped (`&lt;`, `&gt;`, `&amp;`), because
  `Opaque` names are arbitrary text.
- **ML2 (D) One element per node; the highlight is one attribute.**
  - Every AST node has its own element. A leaf that prints as one token is that token (`<mi>`,
    `<mn>`; a subscripted name is its `<msub>`). Every other node is an `<mrow>` around its
    presentation, selected or not.
  - Parentheses that a parent adds go **outside** the child's element: selecting the base of
    `(x − 4)³` highlights `x − 4` only, as in Derive (owner, 2026-12-03).
  - Selection adds ` mathbackground="#rrggbbaa"` (ML13) to the selected node's element and changes
    nothing else, so the geometry is identical for every selection.
  - Split nodes carry the attribute on every piece (owner): the order n of `Diff` on both
    occurrences, a matrix row on each of its cells' elements (formulary ignores attributes on
    `<mtr>` and `<mtd>`), and the direction of a one-sided limit on its `<mrow><mo>−</mo></mrow>`.
  - A path that is not in the tree highlights nothing, and neither does the order of a
    first-order `Diff`, which is not drawn.
- **ML3 (D) Names (T2, T4).** One letter: `<mi>x</mi>` (italic). A Greek name is its Unicode
  letter: `alpha` → `<mi>α</mi>` (`omicron` → ο). `pi` → π, `inf` → ∞. `e` and `i` stay italic
  letters (owner, 2026-12-03; not Derive's ê/î). Other multi-letter names are `<mi>rate</mi>`
  (upright by MathML's default). After the first `_` the rest is a subscript printed by the same
  rule, digits as `<mn>`: `x_1` → `<msub><mi>x</mi><mn>1</mn></msub>`, `a_b_c` →
  `msub(a, msub(b, c))`.
- **ML4 (D) Numbers (T5).** `Int` → `<mn>`. A decimal with a negative exponent prints its
  canonical digits, `<mn>1.50</mn>`; a non-negative one prints
  `<mrow><mn>25</mn><mo>·</mo><msup><mn>10</mn><mn>2</mn></msup></mrow>`. `Rational` →
  `<mfrac><mn>p</mn><mn>q</mn></mfrac>`, inline `p<mo>/</mo>q` inside an exponent (ML7).
- **ML5 (D) Sums and signs (T5).** Terms are joined by `<mo>+</mo>`. A `Neg` term after the first
  is `<mrow><mo form="infix">−</mo>u</mrow>`, so its highlight covers the sign (owner; the explicit
  `form` keeps infix spacing, checked in the spike: identical layout). Any other `Neg` is
  `<mrow><mo>−</mo>u</mrow>`, with `u` in parentheses if it is a sum.
- **ML6 (D) Products (T6).** Factors are separated by `<mo>&#x2062;</mo>` (`2xy`); `<mo>·</mo>`
  instead before a factor that starts with a digit or is a `Neg` (`2·3`, `x·(−2)`, `x·2`), and
  before a fraction right after a numeric factor (`2·⅓` stacked). A sum factor is parenthesised:
  `a(b+c)`; so is a `Neg` factor after the first.
- **ML7 (D) Fractions (T3).** `Div` → `<mfrac>`. Inside an exponent it prints inline,
  `a<mo>/</mo>b`, with the parentheses the canonical form would need; a fraction factor of a
  product there is bracketed.
- **ML8 (D) Powers and `!` (T7).** `Pow` → `<msup>`; the base is parenthesised unless it is a
  name, a non-negative number or a function call (`sin(x)²`). A subscripted base gives
  `msup(msub(x, 1), 2)`, the power after the subscript. `Factorial` → operand + `<mo>!</mo>`, the
  operand by the same rule. `Pow(a, 1/n)` stays a power (no automatic radical). The exponent is
  never parenthesised, since the superscript already groups it: `x^(a + 1)` shows as x^{a+1},
  as Derive shows it (owner, 2026-12-03, with a Derive screenshot). The LaTeX printer still gives
  `x^{(a + 1)}`.
- **ML9 (D) Relations and definitions (T8, T4).** `<mo>=</mo>`, `≠`, `&lt;`, `≤`, `&gt;`, `≥`;
  `Define` → `<mo>≔</mo>`.
- **ML10 (D) Functions (T9).** `<mi>name</mi><mo>&#x2061;</mo><mrow><mo>(</mo>a<mo>,</mo>b<mo>)</mo></mrow>`;
  `asin`/`acos`/`atan` print as `arcsin`/`arccos`/`arctan`. `Call` and `Opaque` print the same way
  (a one-letter name is italic); a `Call` name follows ML3 (`h_2(x)` → `<msub>` + `(x)`), while
  `Fn` and `Opaque` names print as they are, escaped. Special forms: `sqrt` → `<msqrt>`; `abs` →
  `|a|`, `floor` → `⌊a⌋`, `ceil` → `⌈a⌉` (as `<mo>` fences); `log(x, b)` → `<msub><mi>log</mi>b</msub>` + `(x)`;
  `comb(n, k)` → `(` `<mfrac linethickness="0">` `)`; `gamma(x)` → `<mi>Γ</mi>(x)`; `mod(a, b)` →
  `a<mo>mod</mo>b`, parenthesised as a factor, power base or `!` operand. Fences stretch by
  themselves in MathML, so T1's tallness test is not needed.
- **ML11 (D) Calculus (T10).** The body `f` is parenthesised if it is a sum.
  - `Diff`: `<mfrac><mi>d</mi><mrow><mi>d</mi>x</mrow></mfrac>` then `f`; order n:
    `msup(d, n)` over `d msup(x, n)`.
  - `Integral`: `<mo>∫</mo>`, or `<msubsup><mo>∫</mo>a b</msubsup>` (limits beside the sign, as
    `\int_a^b`), then `f`, `<mspace width="0.1667em"/>`, `<mi>d</mi>` and `x`.
  - `Sum` / `Product`: `<munderover><mo>∑</mo><mrow>k<mo>=</mo>a</mrow>b</munderover>` then `f`
    (`∏` for products).
  - `Limit`: `<munder><mo>lim</mo><mrow>x<mo>→</mo>p</mrow></munder>` then `f`; one-sided:
    `p` becomes `msup(p, <mrow><mo>−</mo></mrow>)` (left) or `+` (right).
  - `Taylor` prints as the function `taylor(f, x, p, n)`.
- **ML12 (D) Vectors and matrices (T11).** A vector is
  `<mrow><mo>[</mo>a<mo>,</mo>b<mo>]</mo></mrow>`; a matrix is
  `<mrow><mo>(</mo><mtable><mtr><mtd>…</mtd></mtr>…</mtable><mo>)</mo></mrow>`.
- **ML13 (D) Theme.** `pub struct MathTheme { pub highlight: [u8; 4] }` (RGBA) in
  `acas_expr::print::mathml`, so the expression crate stays free of egui. `Default` is
  `#3a5f9f55`, printed in lower case as `#rrggbbaa`.

**Acceptance criterion (S3) — met:** layout positions are identical for every selection of the
same expression (0 of 442 variants moved, including the wrapped negative term and limit direction
of ML2/ML5), and the extra `mrow`s do not change spacing compared with minimal MathML.

## 3a. LaTeX export rules (P1.10; each becomes a snapshot test)

`print_latex(&Expr) -> String` writes math-mode LaTeX for export and "copy as LaTeX"; it needs no
LaTeX package beyond plain `amsmath`. All rules were decided by the owner (2026-12-03); §3
(ML1–ML13) mirrors them on screen.

- **T1 (D) Parentheses** are plain `(` `)`; they become `\left(` `\right)` only when the content
  is tall: it contains a `\frac`, `\sum`, `\prod`, `\int` or a matrix. The same holds for `[` `]`
  of vectors.
- **T2 (D) Names.** One letter prints as is (italic): `x`. A Greek name prints as its command:
  `alpha` → `\alpha` (`omicron` → `o`). Other multi-letter names are upright: `rate` →
  `\mathrm{rate}`. In a name with `_`, the part after the first `_` is a subscript printed by the
  same rule: `x_2` → `x_{2}`, `v_max` → `v_{\mathrm{max}}`, `a_b_c` → `a_{b_{c}}`. User functions
  (`Call`): one letter `f(x)`, longer `\operatorname{area}(r)`.
- **T3 (D) Fractions in exponents:** inside an exponent, `Div` prints inline as `a/b` (with
  parentheses as the canonical form would need them): `x^{1/2}`, `e^{-x^{2}/2}`. Everywhere else
  `Div` and `Rational` print as `\frac{a}{b}`.
- **T4 (D) Constants and definitions:** `e` and `i` stay italic letters; `pi` → `\pi`, `inf` →
  `\infty`. `:=` prints as `:=`.
- **T5 (D) Sums and signs:** terms joined with ` + `; a `Neg` term prints as ` - `. `Neg(a)` is
  `-a`, with `a` in parentheses if it is a sum. Decimals print with the digits of their canonical
  form; a positive exponent becomes `\cdot 10^{n}`: `1.50`, `25e2` → `25 \cdot 10^{2}`.
- **T6 (D) Products:** factors are separated by a space (`2 x y`); `\cdot` instead when the next
  factor starts with a digit or a sign (`2 \cdot 3`, `x \cdot (-2)`, `x \cdot 2`). A factor that
  is a sum is parenthesised: `a (b + c)`. A `Neg` factor after the first is parenthesised. A
  fraction right after a number also gets `\cdot`, so it cannot read as a mixed number:
  `2 \cdot \frac{1}{3}`.
- **T7 (D) Powers:** the exponent is always braced and never parenthesised: `x^{2}`,
  `x^{a + 1}` (as ML8 and Derive; owner, 2026-12-03). The base is parenthesised unless it
  is a name, a non-negative number or a function call: `(x + 1)^{2}`, `(-x)^{2}`, `\sin(x)^{2}`.
  The operand of `!` follows the same rule: `n!`, `(n + 1)!`. Powers only: a name with a subscript
  is braced as a base, so the power follows the subscript as on screen (§3): `x_1^2` →
  `{x_{1}}^{2}`; `x_1!` stays `x_{1}!` (owner, 2026-12-03).
- **T8 (D) Relations:** `=`, `\neq`, `<`, `\le`, `>`, `\ge`, with a space on each side.
- **T9 (D) Built-in functions:** LaTeX's own operator where there is one (`\sin`, `\cos`, `\tan`,
  `\cot`, `\sec`, `\csc`, `\sinh`, `\cosh`, `\tanh`, `\coth`, `\exp`, `\ln`, `\log`, `\max`,
  `\min`, `\gcd`), `asin`/`acos`/`atan` → `\arcsin`/`\arccos`/`\arctan`, otherwise
  `\operatorname{name}`; arguments in parentheses, separated by `, `. Special forms: `sqrt(a)` →
  `\sqrt{a}`, `abs(a)` → `\left|a\right|`, `floor` → `\lfloor a \rfloor`, `ceil` →
  `\lceil a \rceil`, `log(x, b)` → `\log_{b}(x)`, `comb(n, k)` → `\binom{n}{k}`, `gamma(x)` →
  `\Gamma(x)`, `mod(a, b)` → `a \bmod b` (parenthesised as a factor, power base or `!` operand:
  `2 (a \bmod b)`). Engine functions and `Opaque` print like other
  functions: `\operatorname{RootOf}(…)`.
- **T10 (D) Calculus:** `Diff(f, x, 1)` → `\frac{d}{dx} f`, order n → `\frac{d^{n}}{dx^{n}} f`;
  `Integral` → `\int f \, dx` or `\int_{a}^{b} f \, dx`; `Sum` → `\sum_{k=a}^{b} f`, `Product`
  with `\prod`; `Limit` → `\lim_{x \to p} f`, one-sided `\lim_{x \to p^{-}} f` (left) and
  `p^{+}` (right); `Taylor` prints as a function, `\operatorname{taylor}(f, x, p, n)`. The body
  `f` is parenthesised if it is a sum.
- **T11 (D) Vectors and matrices:** a vector is `[a, b, c]` (T1 for sizing); a matrix is
  `\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}`.

## 4. Fonts

- Default: **STIX Two Math** (owner's choice after S3; ADR 0016). The user can pick the math font
  in the settings: STIX Two Math, Latin Modern Math, New Computer Modern Math (the last two look
  nearly identical; closest to LaTeX's default look). Any installed MATH font is a later option.
- Fonts are bundled with the app (`assets/fonts/`): STIX Two Math OFL-1.1, Latin Modern Math and
  New Computer Modern Math GUST Font License (checked in S3, see
  `spikes/s3-render/fonts/LICENSES.md`); record them in `assets/fonts/LICENSES.md` when vendoring.
- UI text (menus, status bar) uses egui's default font; math uses the math font.

## 5. Painting glyphs in egui (decided in spike S3: option B)

egui's text API draws shaped Unicode text, not arbitrary glyph ids (checked for egui 0.38 in S3:
the glyph atlas is private and the `GlyphRasterizer` hook works per string); math layout produces
glyph ids
(stretchy delimiters, large operators and size variants have no code point). Options:

| Option | How | Pros | Cons |
|---|---|---|---|
| A. Tessellated outlines | `skrifa` outline → path → triangulate (e.g. `lyon`) → `egui::Mesh` | resolution independent; crisp at any zoom | no hinting; AA depends on MSAA/feathering; tessellation cost (cache per glyph) |
| B. Rasterized glyph textures | `skrifa` outline → rasterize (e.g. `tiny-skia` or `zeno`) at the needed pixel size → texture atlas | best small-size quality, cheap drawing | re-rasterize on zoom/DPI change; atlas management |
| C. `latex-rust` egui backend | use its tessellation | already works | ties us to `latex-rust` and egui 0.36 |

Decided by S3 (ADR 0016): **B**, rasterized at the physical pixel size, drawn 1:1 on a
pixel-snapped origin, rules snapped to whole pixels; the owner judged the result correct. A stays a
fallback; C is out (egui 0.36).

## 6. Caching and performance

- `DisplayList` cache keyed by `(entry id, selection path, font size, theme)`; invalidated on change.
- The live preview re-lays-out on every keystroke; target < 2 ms for typical one-line expressions.
  Measured in S3: formulary 10–30 µs per formula on the dev machine, ≤ 0.2 ms in the Windows VM.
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

**Result (2026-12-03):** formulary passes all five; latex-rust fails the highlight criterion
(`\colorbox` moves glyphs) and its own painter needs egui 0.36. Details in
[`research/spike-s3-render.md`](research/spike-s3-render.md); decision in ADR 0016.
