# ADR 0057 — A `piecewise` value for parametric sums and integrals

- **Status:** **Decided** (owner, 2026-12-16: the answer is a real piecewise value, not the generic branch only; Derive's x = 1 anchoring for the logarithmic family is matched).
  Implemented in Phase 14 (2026-12-16).
- **Date:** 2026-12-16
- **Source:** [research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md](../research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md), gap 3.
  Follows [ADR 0046](0046-undefined-and-infinite-values.md) (the loss this closes) and the built-in-function approach of [ADR 0056](0056-command-valued-expression-forms.md).

## Context

`sum(r^n,n,1,m)` and `integrate x^n` end in `unsupported: opaque node "Piecewise" has no symplex tree`. symplex answers a parametric sum or integral as a `Piecewise` of
(value, condition) pairs, one per special case of the parameter; the adapter keeps it as `Head::Opaque("Piecewise")` and the next Simplify step refuses to convert it back.
The failing class is wide: every parametric integral with a degenerate parameter value (`e^(a*x)`, `sin(a*x)`, `cos(n*x)`, `x*e^(a*x)`, `1/(x^2+a)`, `1/(a*x+b)`, `(a*x+b)^n`, `a^x`, `x^a`, `x^n*ln(x)`) and every
geometric-like sum (`sum(r^n,n,0,m)`, `sum(r^n,n,a,b)`, `sum(n*r^n,n,1,m)`, `sum(x^k,k,0,n)`). Only the calculus operations produce a `Piecewise`.

The raw conditions are of three kinds: `p = k`, `p /= k` and `true` (the last pair):

| input | symplex |
|---|---|
| `sum(r^n,n,1,m)` | `[(m, r = 1), ((r - r^(m+1))/(1-r), r /= 1)]` |
| `int(x^n,x)` | `[(x^(n+1)/(n+1), n /= -1), (ln\|x\|, true)]` |
| `int(e^(a*x),x)` | `[(exp(a*x)/a, a /= 0), (x, true)]` |

Derive 3.14 (`just derive`, 2026-12-16) never returns a case split; it returns the generic formula:

- `SUM(r^n,n,1,m)` → `r^(m+1)/(r-1)-r/(r-1)`; `SUM(r^n,n,0,m)` → `r^(m+1)/(r-1)-1/(r-1)`; `SUM(r^n,n,a,b)` → `r^a/(1-r)+r^(b+1)/(r-1)`; `SUM(r^n,n,1,inf)` → `?`.
- `INT(e^(a*x),x)` → `e^(a*x)/(a*LN(e))` (plain `e` is a variable in Derive); `INT(SIN(a*x),x)` → `-COS(a*x)/a`; `INT(COS(n*x),x)` → `SIN(n*x)/n`; `INT(a^x,x)` → `a^x/LN(a)`.
- `INT(x^n,x,1,2)` → `(2^(n+1)-1)/(n+1)`; `INT(x^n,x,a,b)` → `(b^(n+1)-a^(n+1))/(n+1)`; `INT(x^n,x,0,1)` → `?`.
- The logarithmic family is anchored at x = 1 (the antiderivative is zero there), so the limit at n = -1 is `LN(x)` (the book, chapter 12): `INT(x^n,x)` → `(x^(n+1)-1)/(n+1)`,
  `INT(x^a,x)` → `(x^(a+1)-1)/(a+1)`, `INT(a*x^n,x)` → `a*(x^(n+1)-1)/(n+1)`, `INT(x^n*LN(x),x)` → `(x^(n+1)*((n+1)*LN(x)-1)+1)/(n+1)^2`. `e^(a*x)/a` and `a^x/LN(a)` are not anchored.

## Decision

1. **`piecewise` is a built-in function, not a new head** (`Head::Fn("piecewise")`). `free_variables`, `substitute`, `#n` references, `serde` and the `.acas` canonical round trip work as for any function,
   and no exhaustive `match` on `Head` changes. The same step fixes the reload of an `Opaque("Piecewise")` as a `Call` (code review 2026-12-10).
2. **Shape:** `piecewise(v1, c1, v2, c2, …)`; an odd argument count adds a final unpaired `else` value: `piecewise(m, r = 1, (r - r^(m+1))/(1 - r))`. The first pair whose condition holds wins (Derive's
   `IF(test, then, else)`). The `else` maps to symplex's `BoolTrue`, so no `true` constant is added. The arity is at least 2. The conditions are relations; the parser reads them at relation level, as for `solve`'s equation.
3. **Conversion:** `to_tree` builds `ExprTree::Piecewise`; `from_tree` builds the call. A piece the printers cannot show (`And`, `Or`, `Not`, `BoolFalse`, a `BoolTrue` that is not last) stays `Opaque`, and the calculus pass
   then **keeps the unevaluated node** (an echo) instead of failing.
4. **Calculus keeps the case split.** `sum` and `int` answer the `piecewise` as symplex gives it, so the answer is exact at the special parameter values (`r = 1` gives `m`).
   This is a decided difference from Derive, which gives the generic formula and is undefined there.
5. **Anchoring.** For an indefinite integral whose piecewise answer has a branch containing `ln`, every branch `v` becomes `v - v[x := 1]` (Derive's form). Other integrals and all definite integrals are not changed.
6. **Printing:** LaTeX `\begin{cases} … \end{cases}` with `\text{if}` and `\text{otherwise}`; MathML an `mrow` with a `{` and a left-aligned `mtable`; the canonical text is the call.
7. **`plot` of a piecewise** answered `cannot plot piecewise` in Phase 14; [ADR 0059](0059-plot-piecewise.md) plots it pointwise. The MCP instructions and the `acas://syntax` text describe the form.

## Consequences

- `acas-expr` gains one built-in name, its arity rule, relation-level argument parsing and three printer arms.
- `acas-symplex` gains the two conversions and the anchoring; `calculus::finish` no longer fails on a `Piecewise`.
- The limit of an anchored integral at n = -1 needs the branch for n ≠ -1; whether symplex's `lim` does that is verified in Phase 14, and a gap otherwise (the MCP has no `part` argument to pick a branch).
- `and`, `or` and `not` conditions are out of scope.
- The engine treats each case on its own: `diff(sum(r^n,n,1,m), r)` is `0` in the `r = 1` case, where the true derivative is `m*(m+1)/2`. The engine has no `<`, so a `<` or `<=` condition comes back with the sides swapped; the adapter
  turns it around when the left side has no free symbol and the right side has one (`0 > x` reads `x < 0`, a typed `0 > x` too), and a condition with symbols on both sides
  (`x < y + 1`) still reads `y + 1 > x`. `integrate(x^n, x, a, b)` with symbolic bounds echoed; [ADR 0058](0058-definite-integral-fallback.md) answers it.
- Verified: `lim(int(x^n,x), n, -1)` is `ln(x)`, as in Derive (the book, chapter 12); `simplify` of a `piecewise` with a decided condition picks its value, with an undecided one keeps the call.

## Tests

`acas-expr`: parse and print in both input modes and canonical mode, arity and non-relation errors, free variables, round trip through `serde`, LaTeX and MathML.
`acas-symplex`: conversion round trips, Simplify and Approximate of decidable and undecided conditions, the sum and integral answers above, the anchored and unanchored families, the echo of an unprintable piece.
`acas-render`: the display list of the MathML. `acas-mcp`: the tool replies, the syntax text, the `plot` refusal; `just mcp-smoke`.
