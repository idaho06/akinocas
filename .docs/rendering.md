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
| `Integral(f, x, a, b)` | `<msubsup><mo>∫</mo>…` (limits beside the sign, as `\int_a^b`; S3) + `dx` | ∫ₐᵇ f dx |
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
get one anyway. Exception found in S3: a negative term of a sum prints as `<mo>−</mo>` + operand
without its own `<mrow>` (wrapped, the `−` becomes a prefix operator with prefix spacing). A
power of a subscripted name prints as `msup(msub(x,1),2)`: the power after the subscript, not
stacked (owner, 2026-12-03); it mirrors the AST, where `x_1` is one name.

**Acceptance criterion (S3) — met:** layout positions are identical for every selection of the
same expression (0 of 426 variants moved), and the extra `mrow`s do not change spacing compared
with minimal MathML.

## 3a. LaTeX export rules (P1.10; each becomes a snapshot test)

`print_latex(&Expr) -> String` writes math-mode LaTeX for export and "copy as LaTeX"; it needs no
LaTeX package beyond plain `amsmath`. All rules were decided by the owner (2026-12-03); T5–T11 follow the MathML table
above.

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
- **T7 (D) Powers:** the exponent is always braced: `x^{2}`. The base is parenthesised unless it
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
