# ADR 0033 — Solve tries like Derive: echo, RootOf retention and complete answers

- **Status:** Decided (owner, 2026-12-08). The sub-steps P9.11b–d in implementation-plan P9.11 are
  Proposed.
- **Date:** 2026-12-08
- **Departs from:** [ADR 0020](0020-derive-behaviour-by-default.md) in one point only: a numeric
  quintic keeps symplex's `RootOf` roots where Derive echoes (Decision 1).
- **Background:** [ADR 0032](0032-symbolic-cubic-quartic-solve.md) (P9.10),
  [research/derive-reference.md](../research/derive-reference.md) §2i checks 58–60.

## Context

P9.10 (ADR 0032) solves every factor of degree ≤ 4 when symplex's `solve` refuses the equation.
Three gaps remain, all observed against Derive (derive-reference §2i):

- `x^6 + p·x^2 + q = 0` is refused outright; Derive solves it through `y = x²` (check 59).
- `x^6 + p·x^3 + q = 0`: symplex reports **success** with only 2 of its 6 roots; Derive gives 6
  (check 59).
- An unsolvable equation is an **error** in AkinoCAS; Derive echoes it rearranged as one entry
  annotated `Solve(#1)`: a polynomial in the unknown as (terms with the unknown) = −(the other
  terms), descending powers (`x^5+p*x+q=0` → `x^5+p*x=-q`; `x^5+3*x^2=p-x+1` →
  `x^5+3*x^2+x=p+1`), anything else as `left − right = 0` (`x=COS(x)` → `COS(x)-x=0`). Even a
  numeric quintic is echoed: `x^5-x-1=0` → `x^5-x=1`, no `RootOf` (check 58).

## Decision

1. **Echo, but keep `RootOf` when we have it.** When every strategy fails, Solve returns the
   equation itself instead of an error, as one entry annotated `Solve(#n)` like a solution:
   - a polynomial in the unknown: (terms with the unknown) = −(the other terms), in the
     unknown's descending powers (`x^5 + p*x = -q`, `x^5 + 3*x^2 + x = p + 1`);
   - anything else: `left − right = 0` (`cos(x) - x = 0`).
   Exception: if symplex's answer already contains `RootOf` roots (a numeric quintic such as
   `x^5 - x - 1`), those roots stand — no echo. The roots are more informative than Derive's
   rearrangement, and they are exact.
2. **Root-count rule for distrusting a successful symplex answer.** For a polynomial with
   symbolic coefficients, when symplex succeeds with fewer distinct roots than the sum of the
   degrees of its distinct irreducible factors (`factor_list`), the answer is distrusted and the
   equation is redone with our `symbolic_poly_roots` (factor, formulas up to degree 4, xᵏ
   substitution). `x^6 + p*x^3 + q` therefore gets all 6 roots.
3. **xᵏ substitution** (P9.11b): a factor whose exponents with non-zero coefficients have a gcd
   k > 1 is solved for `y = xᵏ` recursively; each root r of the reduced polynomial gives the k
   roots `r^(1/k)·ωʲ`, ω = e^(2πi/k). `x^6 + p*x^2 + q` gets 6 roots, `x^8 + p*x^4 + q` gets 8,
   `x^10 + p*x^2 + q` stays unsolved (a quintic in y) and is echoed.

## Consequences

- Solve never returns an error for an equation it can parse; the worst case is the echo, shown
  as an entry, not the status line.
- The app needs no change for the echo's display beyond showing one more result entry; the
  annotation `Solve(#n)` is today's.
- `x^10 + p*x^2 + q = 0` and `sin(x)^3 + a·sin(x) + 1 = 0` (check 60, Derive unread after 120 s)
  echo; equations that become a cubic after `t = sin x` or `t = eˣ` inside symplex stay out of
  scope.
- From degree 5 in the substituted variable there is in general no formula in radicals
  (Abel–Ruffini); the echo is the answer there, as in Derive.
