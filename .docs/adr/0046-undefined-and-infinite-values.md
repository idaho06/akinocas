# ADR 0046 — Undefined and infinite values: the constants `zoo` and `nan`

- **Status:** Decided (owner approved the plan and chose the spelling on 2026-12-14, and confirmed the alias
  `undef` the same day; drafted by Claude after the second *Exploring Derive* replay).
- **Date:** 2026-12-14

## Context

symplex computes the undirected infinity (`zoo`) and undefined (`nan`) with SymPy's arithmetic, and Derive
agrees on every case run with `just derive` (checks 71 and 75–77 of
[research/derive-reference.md](../research/derive-reference.md) §2j): `1/0`, `1/0+1`, `2*(1/0)`, `TAN(90 DEG)` and
`COT(0)` give `±inf`; `0/0`, `1/0-1/0`, `inf-inf` and `0*(1/0)` give `?`; `LN(0)` gives `-inf` (symplex: `zoo`, see below).

Our adapter loses both values: `from_tree` turns them into childless `Opaque` nodes, whose canonical text
(`ComplexInfinity()`) does not parse back, so the worker refuses the result with the wrong message ("result
nests too deeply"), and inside a list the element cannot go back through `to_tree`. A single `tan(90)` aborts
the book's whole P7 trig table, and `approximate` of an infinity is a math error.

## Decision

1. **Two reserved constants**, like `inf`: the undirected infinity (Derive's `±∞`) and undefined (Derive's `?`).
   They are `Expr::Sym` values, so no new head: every consumer of `CONSTANTS` (free variables, reserved
   names, declarations, ordering) treats them as constants.
2. **Spelling (decided by the owner on 2026-12-14).** The canonical names are `zoo` and `nan`. The input
   accepts the aliases `uinf` and `undef` as well; the parser normalizes an alias to the canonical name, so
   the AST, the `.acas` file and every reply hold only `zoo` and `nan`. `inf` stays +∞.
3. **Display.** LaTeX, MathML, the entries pane and the input preview always show the nice forms `±∞` and `?`;
   the ASCII names appear only in canonical text (MCP replies, serde, files).
4. **Engine boundary.** `to_tree` maps `zoo` to `ExprTree::ComplexInfinity` and `nan` to `ExprTree::NaN`;
   `from_tree` maps them back. The arithmetic is symplex's (`zoo+1 = zoo`, `0*zoo = nan`, `1/zoo = 0`).
5. **Approximate** keeps such a value (Derive's approX of `1/0` is `±inf`): when evaluating a numeric subterm
   fails because the value is infinite or undefined, the subterm is simplified exactly and a `zoo`, `nan` or
   `±inf` result is returned as it is.
6. **Error text.** The worker's refusal of a canonical text that does not parse back names the node that
   cannot be printed; "nests too deeply" stays for the depth cap only.
7. **Character mode:** the four names are known names (N2, longest match), so `nan` is no longer n·a·n and
   `nano` reads `nan·o`. Accepted, as for `inf`.

## Out of scope

- `ln(0)`: symplex answers `zoo`, Derive `-inf`; the adapter does not special-case it.
- Typing `?` or `±∞` (Derive's glyphs); the other nullary engine constants (`EulerGamma`, `Catalan`,
  `GoldenRatio`, `BoolTrue`, `BoolFalse`), which fail the same way (`integrate(ln(x)e^-x, x, 0, inf)`) and
  can reuse this mapping; plotting the constants; two-sided limits such as `lim(1/x, x, 0)`, which stay
  unevaluated.

## Tests

`acas-expr`: canonical round trip of both names in both input modes, alias normalization, reserved names,
LaTeX and MathML. `acas-symplex`: the cases of the Derive checks through `simplify`, a list with a bad
element, `approximate`, degree-mode `tan(90)`. `acas-engine`: the new refusal text. `acas-app`
(`exploring_derive.rs`): P7's trig table with `angle_unit=degree`.
