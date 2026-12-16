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
- **Added 2026-12-02 ([ADR 0018](0018-guess-and-check.md)):** guess and check — `expr =`,
  Simplify of a relation side by side, a Check command (true / false / unknown), and equation
  arithmetic (`#3 - 6` applies to both sides).

## Not in v1

- 3D plots (needs a custom renderer).
- Step-by-step explanations (ADR 0013).
- ODE solving, statistics, data import.
- Mouse click-to-select of subexpressions.
- User scripts / plugins (prepared for by ADR 0006).
- Other Derive teaching features considered on 2026-12-02 and left for later: `vector(…)` tables
  and commands applied to each element of a list, Build-style step tools, plot extras (discrete
  points, data points, 1-2-5 zoom, copying cross coordinates) — see
  [research/derive-reference.md](../research/derive-reference.md) §10.
- Docking window layout (until `egui_dock`/`egui_tiles` support the egui version in use).
- **Added 2026-12-06 ([ADR 0027](0027-phase-6-app-ux.md)):** inequalities (solved since 2026-12-16,
  [ADR 0063](0063-solve-inequalities.md)) and the logic heads `or`/`and` they need; a queue of engine jobs (v1 refuses a second command while one runs); a
  preference to run commands at once without their form.
