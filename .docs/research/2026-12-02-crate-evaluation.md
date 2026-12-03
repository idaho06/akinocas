# Crate evaluation — 2026-12-02

Research done during the founding brainstorm session. All numbers were read from the crates.io API and
the GitHub API on **2026-12-02**; they will age. Source inspections were done on the published crate
tarballs (version noted). Anything not checked directly is marked **Unverified**.

Status labels used in all AkinoCAS docs:

- **Decided**: confirmed by the project owner.
- **Proposed**: suggested by Claude, not yet confirmed.
- **Unverified**: a factual claim that still needs a check or a spike.

---

## 1. CAS engine candidates

| Crate | Version | License | Created | Releases | Downloads | Owners | GitHub stars | Native deps |
|---|---|---|---|---|---|---|---|---|
| `symplex` | 0.60.1 | MIT OR Apache-2.0 | 2026-09-18 | 78 | 1,734 | 1 (cgorski) | 5 | none (pure Rust; `num-*`, `astro-float`, `serde`, …) |
| `symrust` | 0.4.0 | GPL-3.0-only | 2026-11-22 | 4 (all within 3 days) | 34 | 1 (kommade) | 0 | none (`arpfloat`) |
| `alkahest-cas` | 3.15.1 | Apache-2.0 | 2026-05-19 | 29 | 3,063 | 1 | 20 | `gmp-mpfr-sys`, `rug` (GMP/MPFR, C) |
| `symbolica` | 3.0.2 | **Symbolica Source-Available License 1.0** | 2023-01-11 | 50 | 51,624 | 1 (company) | 1,017 | — |
| `giacrs` | 0.1.3 | MIT (bindings; Giac is GPL) | 2025-01-12 | 4 | 3,076 | 1 | repository did not resolve on 2026-12-02 | Giac (C++) |
| `symengine` | 0.2.2 | not checked | 2020 | — | 9,734 | — | — | SymEngine (C++); last release 2020 |
| `mathcore` | 0.3.1 | MIT | 2025-08-30 | 2 | 5,893 | 1 | — | — (small; not inspected) |

Smaller or narrower crates seen and not pursued: `symcas`, `kalyx`, `tpt-math-symbolic`,
`scirs2-symbolic`, `arael-sym`, `symb_anafis`, `RustedSciThe`, `feanor-math` (number theory),
`savage`, `cas-rs`.

### 1.1 `symrust` 0.4.0 (initial idea; rejected)

Inspected the source of 0.4.0:

- Variables are single `char`s: `symbol(letter: char)`, `limit(var: char, …)`,
  `evaluate_with(&HashMap<char, E>)`.
- One built-in **independent variable `x`**; other letters are treated as constants by
  `get_derivative()`, which takes no variable argument → no partial derivatives.
- No general equation solver: polynomial `roots()` and linear `solve_system()` only.
- Expression tree: `Expr::tree()` is public, but `NodeValue`/`NodeInner` are `pub(crate)` → external
  code cannot walk the tree for custom rendering.
- Strength: "narrated" step-by-step solutions (`*_solution` APIs), which no other candidate offers.
- GPL-3.0-only.

### 1.2 `symplex` 0.60.1 (chosen)

From the README and the 0.60.1 source:

- Scope (README): exact arithmetic, differentiation, integration (rule families + Risch for exp/log
  towers + Rothstein–Trager for rational functions), limits (Gruntz), series, summation, solving
  (equations, polynomial systems, ODEs, recurrences), simplify, factor, Gröbner bases, exact linear
  algebra, LaTeX/MathML output, code generation.
- Named, multi-character symbols in a `Context`: `ctx.symbol("x")`; `diff(&x)`, `integrate(&x)`,
  `solve(&x)`, `limit(&x, …)` all take the variable explicitly.
- ~~**Public node enum**~~ **Corrected by spike S1:** `ExprNode` is in a `pub(crate)` module, not
  usable from outside; the supported interchange is `ExprTree` (`Ex::to_tree`, `Context::from_tree`).
  See [`spike-s1-symplex.md`](spike-s1-symplex.md). Original note: `pub enum ExprNode` (`src/base/node.rs`), variants include
  `Num(NumId)`, `Symbol(SymbolId)`, `Pi`, `E`, `ImaginaryUnit`, `EulerGamma`, `Catalan`, … (operator
  variants not listed here).
- `Expr::args()` (public) and `Expr::replace(closure)` with a read-only `ExprView`
  (`src/api/expr_view.rs`) for structural rewriting.
- Text parser: `symplex::parse(ctx, &str) -> Result<Ex, ParseError>` (`src/output/parse.rs`).
- `#![forbid(unsafe_code)]` outside tests; about 425k lines of Rust in `src/`.
- `Budget` type (`src/base/budget.rs`) — "the one spelling of 'how long may this run'". Its documented
  use is `LpProblem::with_budget(...)`; `Budget` is referenced inside `src/calculus/` (series, Risch,
  calculus utilities). **Checked in spike S1:** `simplify`, `integrate`, `solve`, `limit`, … do **not**
  accept a budget; there is no cancellation mechanism.
- Also present: a `plotting` module (sampling, SVG/TikZ/text plots), `compile(&["x"])` → callable
  numeric closure (README example).
- **Not found**: step-by-step explanation output.
- README warnings: pre-1.0, "a minor release may break [the API], and it may change what a call
  returns"; a "Known limitations" page lists gaps (no hypergeometric `pFq`/Meijer G, no geometry,
  no tensor algebra, no PDEs; nonlinear non-polynomial systems only numerically).
- Release cadence: 78 releases between 2026-09-18 and 2026-11-26.

> **Correction to the brainstorm conversation.** During the session Claude said symplex's README
> "admits possible wrong answers". That warning is in **Alkahest's** README ("it will contain bugs,
> including answers that are wrong without saying so"). Symplex's README warns about API and
> return-value changes before 1.0, not about wrong answers. The risk mitigation (pinning, golden
> tests) stays the same.

**Checked in spike S1** ([`spike-s1-symplex.md`](spike-s1-symplex.md)) except build times (S4):

- Whether `NumId` / `SymbolId` payloads can be resolved to numbers/names from outside the crate
  (needed for AST round-trip).
- Exact symplex calls for: expand, product (∏), N-digit numeric approximation, substitution.
- Clean and incremental build times on Linux and Windows.

### 1.3 `alkahest-cas` 3.15.1

- Very capable (Gröbner, PDEs, Lean certificates, JIT), Apache-2.0.
- Depends on GMP/MPFR through `rug`/`gmp-mpfr-sys`; README's source-build instructions mention FLINT,
  and a nightly toolchain for development. On Windows this **probably** requires an MSYS2/MinGW
  toolchain (inference from how `gmp-mpfr-sys` is usually built; not tested).
- README explicitly warns about silently wrong answers in beta.
- Rejected for v1 because of native dependencies on Windows; could be a second `Engine`
  implementation later.

### 1.4 `symbolica` 3.0.2

- The most mature Rust CAS by adoption (1,017 stars, since 2023).
- License is "Symbolica Source-Available License 1.0" (read from `License.md`): source-available,
  not open source → incompatible with distributing AkinoCAS under GPL-3.0. Excluded.

### 1.5 External CAS processes (Giac, Maxima)

Not crates, but a possible fallback: run a mature GPL CAS as a child process and talk to it in text.
Kept as a fallback only (heavy to distribute on Windows, text protocol to maintain).

---

## 2. Math layout / rendering candidates

| Crate | Version | License | Created | Downloads | Stars | Input | Output |
|---|---|---|---|---|---|---|---|
| `formulary` | 0.3.0 | MIT OR Apache-2.0 | 2026-08-28 | 4,100 | 3 | Presentation MathML (MathML Core) | display list: glyph ids + positions + rules; optional SVG |
| `latex-rust` | 3.0.3 | MIT OR Apache-2.0 | 2026-09-02 | 38,748 | 7 | LaTeX math | box tree → SVG / PNG / **egui shapes** |
| `formel` | 0.3.0 | MIT | 2026-11-11 | 240 | — | MathML | layout (not inspected) |
| `katex-rs` + `katex-native` | 0.4.0 / 0.1.1 | MIT (+OFL fonts) | 2025-09 / 2026-10 | 227,690 / 4,307 | — | LaTeX | display list (not inspected) |
| `math-core`, `pulldown-latex`, `tex2math` | — | — | — | — | — | LaTeX | MathML (converters only) |

### 2.1 `formulary` 0.3.0 (preferred)

- MathML Core layout driven by the font's OpenType MATH table: fractions, radicals, scripts,
  stretchy operators (variants + assemblies), large operators, accents, tables (`mtable`), `mstyle`,
  `mpadded`, `mphantom`, `mathcolor`/`mathbackground` on any element.
- Output `Layout { width, ascent, descent, items: Vec<Item> }`; `Item::Glyph { id, x, y, size, … }`
  and rules. Glyphs are referenced **by glyph id** — the consumer rasterizes them.
- Any OpenType math font works (STIX Two Math, Latin Modern Math, New Computer Modern Math, …).
- Dependencies (with default features off): `read-fonts`, `skrifa`, `roxmltree`; `shaping` feature
  adds `harfrust`; `svg` feature gives `svg::to_svg` (useful for golden tests).
- README: 98% of the WPT `mathml/` corpus renders, no panics.
- Display-list items carry **no source/element identity** (checked in `src/layout.rs`).
- Not supported: `menclose`, line breaking, content MathML.

### 2.2 `latex-rust` 3.0.3 (fallback)

- TeX "Appendix G"-faithful layout with exact rational dimensions.
- Built-in egui backend (feature `egui`): tessellates glyph outlines into `egui::Mesh`
  (`src/render/egui/tessellate.rs`).
- **Pins egui/epaint 0.36.2** for the `egui` feature; MSRV 1.99.
- `MathBox` tree has no source identity either.

### 2.3 Consequence

Neither library maps drawn boxes back to our expression nodes. Keyboard selection does not need it:
the selection lives in our AST and is rendered as a highlight (`mathbackground`). Mouse
click-to-select needs it and is deferred (would need a fork that propagates a node id).

### 2.4 Fonts (licenses **Unverified** — check when vendoring)

- Latin Modern Math — the LaTeX "Computer Modern" look; believed GUST Font License.
- New Computer Modern Math — Computer Modern look, larger coverage; believed GUST/OFL.
- STIX Two Math — Times-like; believed SIL OFL 1.1.

---

## 3. GUI ecosystem (egui)

| Crate | Version | Updated | Requires egui |
|---|---|---|---|
| `egui` | 0.38.0 | 2026-12-01 | — |
| `eframe` | 0.38.0 | 2026-12-01 | 0.38 |
| `egui_plot` | 0.39.0 | 2026-12-01 | 0.38 (its own version number is one ahead of egui) |
| `egui_kittest` | 0.38.0 | 2026-12-01 | 0.38 |
| `egui_dock` | 0.22.0 | 2026-11-20 | **0.37** |
| `egui_tiles` | 0.18.0 | 2026-10-19 | **0.37** |
| `egui_plot3d` | 0.1.0 | 2026-10-16 | (25 downloads; immature) |
| `insta` | 1.49.0 | 2026-10-03 | — (snapshot testing) |

Observations:

- egui 0.38 was released the day before this research. The docking crates have not caught up yet.
  → Proposed: v1 uses plain egui panels (no docking crate); adopt `egui_dock` or `egui_tiles` once
  they support the egui version in use.
- `egui_plot` is 2D only. 3D plotting needs a custom renderer (wgpu paint callback) — deferred.
- egui menus' keyboard navigation (Alt mnemonics, arrow navigation): checked in spike S5 — arrows
  inside an open menu are built in, the rest is our own layer (ADR 0017).
- **Unverified** (from knowledge, not checked against egui 0.38 docs): egui cannot draw a font glyph
  **by glyph id** through its text API (it shapes Unicode text). Math
  glyph variants (stretchy delimiters, big operators) have no code point, so math glyphs must be drawn
  by us: either tessellated outlines (`egui::Mesh`, as `latex-rust` does) or rasterized into cached
  textures. To be decided in the renderer spike.

---

## 4. Local environment (2026-12-02)

- rustc 1.100.0 (2026-11-09), cargo 1.100.0, just 1.59.0, git 2.56.1, Linux (CachyOS).
- The project directory was empty and **not** a git repository.
