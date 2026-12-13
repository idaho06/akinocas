# ADR 0043 — List generators (`vector`, `iterates`) and commands applied to each list element

- **Status:** Proposed (Claude, 2026-12-13, from the replay in
  [research/exploring-derive-ch1-2-gaps.md](../research/exploring-derive-ch1-2-gaps.md); confirm
  before relying on it). If accepted, it supersedes the "`vector(…)` tables and commands applied to
  each element of a list" bullet of [ADR 0012](0012-v1-scope.md) "Not in v1".
- **Date:** 2026-12-13

## Context

Replaying chapters 1–2 of *Exploring Derive* through `akinocas --mcp` showed that about ten
exercises (P7 lists, P25, P26, P27) need `vector(expr, k, a, b[, step])` and
`iterates(f, x, x0, n)`. Both fail at parse: any call to an unknown name with a comma is a syntax
error. Separately, `derivative`/`integrate` on a literal list reply `unsupported: vectors have no
symplex tree`, and `solve` on names that split into products reports `matrices have no symplex
tree`. The book relies on Factor, Differentiate, Integrate, Sum, Limit, Expand, approXimate and
Plot all distributing over lists; `factor`, `expand`, `simplify` and `approximate` already do.

## Decision (Proposed)

1. **Generic calls.** The parser accepts `name(arg, …)` with any number of arguments for every
   name; unknown heads become an application node, as `f(x)` does today. `vector` and `iterates`
   are recognised heads, not new syntax.
2. **`vector(expr, k, a, b)` / `vector(expr, k, a, b, step)` / `vector(expr, k, n)`** reduce, in
   Simplify, to a list of `expr` with `k` substituted by `a, a+step, …` up to `b` (step default 1;
   the `n` form means `1..n`). Bounds and step must reduce to numbers, else the call stays
   unevaluated. Hard cap on the length (proposed 10 000) with an error that names the cap.
3. **`iterates(f, x, x0, n)`** reduces to the list `[x0, f(x0), f(f(x0)), …]` of `n+1` terms, as
   Derive does (the book notes five terms for `n = 4`).
4. **Element-wise commands.** The engine maps `derivative`, `integrate`, `limit`, `solve`, `sum`,
   `taylor` and `substitute` over a list argument, so a list in gives a list out, one result entry.
   A command that cannot map still replies with a message naming the command and the element, not a
   symplex-tree error.
5. **Plot** maps over lists too (one curve per element) once ADR 0044's plot items land; until then
   `plot` keeps its current argument list.

## Consequences

- `acas-expr` grows the call node and the two heads; `acas-engine` the mapping; `acas-mcp` only
  changes replies. No new dependency.
- Goldens for the book's P7, P25 and P27 become regression tests.
- Open (owner): the length cap, and whether lists of lists (tables) print as matrices as they do
  now.

## Tests

`acas-expr`: parse of generic calls; `acas-engine`/`acas-symplex`: `vector`, `iterates`, mapping
(`derivative([x,x^2],x)` = `[1, 2x]`); `acas-mcp`: the book's P7/P27 calls end to end.
