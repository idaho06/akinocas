# ADR 0043 — List generators (`vector`, `iterates`) and commands applied to each list element

- **Status:** Decided (owner confirmed 2026-12-13; drafted by Claude, from the replay in
  [research/exploring-derive-ch1-2-gaps.md](../research/exploring-derive-ch1-2-gaps.md), revised the same
  day against the code and the Derive checks 61–63 of
  [research/derive-reference.md](../research/derive-reference.md) §2j). It supersedes the "`vector(…)` tables and commands applied to each element of a list" bullet of
  [ADR 0012](0012-v1-scope.md) "Not in v1".
- **Date:** 2026-12-13

## Context

Replaying chapters 1–2 of *Exploring Derive* through `akinocas --mcp` showed that about ten exercises
(P7 lists, P25, P26, P27) need `vector(expr, k, a, b[, step])` and `iterates(f, x, x0, n)`. Both fail at
parse. Separately, `derivative`/`integrate` on a literal list reply `unsupported: vectors have no symplex
tree`. The book relies on Factor, Differentiate, Integrate, Sum, Limit, Expand, approXimate and Plot
distributing over lists; `factor`, `expand`, `simplify` and `approximate` already do.

Derive's behaviour (checks 61–63): `VECTOR(k^2,k,1,5)` is `[1,4,9,16,25]`; with a step, `VECTOR(k^2,k,2,10,3)`
is `[4,25,64]`; `VECTOR(k,k,5)` is `[1,2,3,4,5]`; a descending range with the default step is the empty
vector; `ITERATES(1+1/x,x,1,4)` has five terms; `DIF`, `INT` and `LIM` of a list give one list. soLve of a
list is a system of equations, not a mapped command.

## Decision (Proposed)

1. **Two named functions, not generic calls.** `vector` and `iterates` are built-in names
   (`acas-expr` `builtin_accepts`: `vector` takes 3, 4 or 5 arguments, `iterates` 4). A generic "any unknown
   name with a comma is a call" is not adopted: in character mode an unknown `name(` is split by rule N2,
   so the rule would be ill-defined. Both are *binders* like `sum`: child 0 is the body, child 1 the bound
   variable, the other children lie outside the binding (free variables, substitution and definition
   expansion respect that). The representation (a name-aware binder test on `Head::Fn`, or two new heads)
   is chosen by a spike at the start of the step.
2. **`vector(expr, k, a, b)` / `vector(expr, k, a, b, step)` / `vector(expr, k, n)`** reduce, in
   Simplify, to a list of `expr` with `k` substituted by `a, a+step, …` up to `b` (step default 1; the
   `n` form means `1..n`; a range that never reaches `b` is the empty list, as in Derive). Bounds and step
   must reduce to numbers, else the call stays unevaluated. **Cap: 1 000 elements**, an error that names
   the cap (decided by the owner, 2026-12-13).
3. **`iterates(f, x, x0, n)`** reduces to the list `[x0, f(x0), f(f(x0)), …]` of `n+1` terms, each term
   simplified; the same 1 000 cap applies to `n`.
4. **Element-wise commands.** `derivative`, `integrate`, `limit`, `taylor`, and `sum`/`prod` over a list
   body map over a list argument: a list in gives a list out, one result entry. The mapping lives in
   `acas-symplex` next to `calculus::eval`, after definitions are expanded, so a list held in a
   definition maps too. A command that cannot map replies with a message naming the command and the
   element, not a symplex-tree error. `solve` is **not** mapped: a list of equations stays a system.
   `substitute` (a tree operation in `acas-expr`) is checked to map as well.
5. **Plot** maps over lists too (one curve per element); a 2-vector of expressions is one parametric curve and a numeric
   pair is a point. `plot` expands `vector(…)` itself and does not expand `iterates`; see
   [ADR 0049](0049-plot-points-lists-and-complex-values.md), which replaces the earlier "append, simplify, plot" rule.

## Consequences

- `acas-expr` grows the two names and their binder behaviour; `acas-symplex` the evaluation and mapping;
  `acas-mcp` only changes replies and the manual. No new dependency.
- Goldens for the book's P7, P25 and P27 become regression tests.
- Open (owner): whether lists of lists (tables) print as matrices as they do now.

## Tests

`acas-expr`: parse and canonical round trip of both names, free variables, substitution;
`acas-symplex`: `vector`, `iterates`, the empty range, the cap, mapping (`derivative([x,x^2],x)` =
`[1, 2x]`); `acas-app`: the book's P7/P25/P27 calls end to end over the real engine.
