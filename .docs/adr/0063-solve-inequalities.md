# ADR 0063 — Solve inequalities: one entry per piece, a chained relation for a bounded piece

- **Status:** **Decided** for the answer shape, the chained relation, the mathematically correct boundary and the symbolic linear step (owner, 2026-12-16). Implemented in Phase 21 (2026-12-17); the details below are as built.
- **Date:** 2026-12-16
- **Source:** [research/book-walkthrough-gaps.md](../research/book-walkthrough-gaps.md) gap 11 (inequalities); derive-reference checks 84 and 136–141. Supersedes the postponement in [ADR 0027](0027-phase-6-app-ux.md) §1.

## Context

`solve` on an inequality answers `unsupported: solving inequalities is not available yet`. Derive 3.14 solves them, and chapter 12 of the book starts with `2x<12`, `-2x<12` and `kx<12`.

symplex 0.60.1 (pinned) solves a single-variable inequality with a sign chart: `Ex::solve_gt/ge/lt/le(&var)` returns a `SetEx`, read with `as_intervals()`, `as_finite_set()` and `has_unevaluated()`.
Probed on 34 cases: polynomial, rational, `sqrt`, `ln`, `exp` and `abs` inequalities are exact, declarations are honoured (`x^2<4` is `(0, 2)` for a positive `x`, `{-1, 0, 1}` for an integer one), and
`(x-1)/(x+1)<=0` is `(-1, 1]`. A symbolic parameter (`k*x<12`, `x-b<0`, `2x+3y<6`) comes back as an unevaluated `ConditionSet` and a periodic case (`sin(x)>1/2`) as an `ImageSet`.

Derive's answers are in derive-reference checks 136–141: one entry per piece, a chain for a bounded piece (`-3<x<3`), no entry for no solution, `x=@1` for every value, the inequality echoed when it cannot solve,
`SOLVE(…)` giving the vector of the pieces, and `x*SIGN(k)<12/ABS(k)` for a symbolic coefficient. It has `AND`/`OR` but never simplifies them. Its `(x-1)/(x+1)<=0` is wrong at the pole.

## Decision

1. **One entry per piece, ascending** (symplex's order; Derive's varies): a bounded interval is a chain `a < x < b` (`≤` at a closed end), a half line is `x > a`, `x ≥ a`, `x < b` or `x ≤ b`, a single point is `x = a`,
   the whole line is `x = @1` (as for an identity equation), a finite set (integer unknown) is one `x = n` per element, no solution is no entry with the existing note, and anything symplex leaves unevaluated
   echoes the inequality. `solve(ineq, x)` gives the vector of the pieces, `[]` for none (ADR 0056).
2. **`Head::Chain(ChainKind)`:** a new head with three children `[lo, mid, hi]`; the kind says whether each `<` is `≤`. The parser reads an ascending chain (`a < b < c`, `≤` in either place) in both input modes and
   the canonical parser reads it back, so it round-trips through `.acas` files. Any other chained relation stays `ChainedRelation`. A chain is not a relation for `Head::is_relation`: Build arithmetic on it is a
   `RelationOperand` error, and it is an `EntryKind::Equation` entry. Simplify, Expand, Factor and Approximate map over its three children; the symplex tree never sees a chain. `plot` of a chain says `cannot plot an inequality`.
3. **The unknown is real.** An inequality is solved over the reals whatever the Domain setting (an equation's unknown is complex); the unknown's own declarations still apply.
4. **The boundary is the mathematically correct one** where Derive's is wrong (check 141): `(x-1)/(x+1)<=0` is `-1 < x ≤ 1`. This is a decided difference from Derive, like ADR 0057's case split.
5. **A symbolic linear coefficient** (last step of the phase): when symplex leaves a `ConditionSet` and the left side minus the right side is `c*x + d` with `c` free of the unknown, a numeric `c` solves directly
   (and flips for `c < 0`), a symbol with a declared sign decides the direction, and an undeclared one gives Derive's `x*sign(k) < 12/abs(k)`. Anything non-linear echoes.
6. **Out of scope:** `and`/`or`/`not` heads, `≠` (refused with a new message), a system or a vector of inequalities, a periodic or several-unknown inequality (echo), plotting an inequality.

## Consequences

- `acas-expr` gains one head, one parser rule, four printer arms and a normal-form rule; `acas-session` one entry-kind arm; `acas-symplex` a module `ops/inequality.rs` and the chain map.
- Differences from Derive, recorded: ascending order, the correct boundary at a pole, and the echo of a non-linear symbolic inequality (Derive echoes only the periodic ones).
- Known limits: an end symplex writes with `RootOf(…)` (`x^5-x-1>0` gives `x > RootOf(x^5 - x - 1, 4)`) or `LambertW(1)` is printed as the equation solver prints it and is not evaluated; a cubic with three real roots
  (`x^3-3x+1>0`) has ends written with complex radicals; `a < b < c` of three plain names is a chain like any other.
- Built differently from the first draft: an answer a chain cannot carry (`≠`) and a system with an inequality are refused with their own messages (`solving ≠ is not available yet`, `solving a system with an inequality is not
  available yet`); the symbolic linear case compares the coefficient's sign through the request's declarations (`k > 0` gives `x < 12/k`).

## Tests

`acas-expr` `tests/chain.rs`; `acas-symplex` `tests/solve_inequality.rs` (every row of checks 136–141) and the rewritten refusal tests; `acas-app` `exploring_derive.rs` and `scenarios.rs`; `just mcp-smoke`.
