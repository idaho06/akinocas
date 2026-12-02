# ADR 0012 — v1 scope

- **Status:** Decided ("OK" — owner)
- **Date:** 2026-12-02

## In v1

- Author line with live 2D preview; numbered entry list; definitions with `:=`.
- Algebra: simplify, expand, factor, solve, substitute, numeric approximation (exact ↔ decimal).
- Calculus: differentiate, integrate (indefinite and definite), limits, Taylor series, sums, products.
- Matrices and vectors (basic operations).
- Subexpression selection with the keyboard; commands apply to the selection.
- 2D plots: y = f(x), parametric curves, implicit curves f(x, y) = 0; several curves per plot;
  keyboard plot mode.
- Save/load sessions (JSON), preferences (TOML), configurable key map, LaTeX export.
- Undo/redo for the whole session.

## Not in v1

- 3D plots (needs a custom renderer).
- Step-by-step explanations (ADR 0013).
- ODE solving, statistics, data import.
- Mouse click-to-select of subexpressions.
- User scripts / plugins (prepared for by ADR 0006).
- Docking window layout (until `egui_dock`/`egui_tiles` support the egui version in use).
