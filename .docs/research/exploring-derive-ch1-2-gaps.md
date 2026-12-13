# Exploring Derive, chapters 1–2, replayed through `akinocas --mcp`

Status: **Unverified** (a research note, not a decision). Method: the windowed server
(`target/debug/acas-app --mcp`, HEAD 52afb51) was driven over stdio, tool call by tool call, with the window
open. Chapter 1 has 27 sample problems with keystrokes; Chapter 2 ("Calculating") is mental-arithmetic
patterns, powers, fractions and repeating decimals. The full call log is
`exploring-derive-ch1-2-transcript.md`. Chapter 3 onward is out of scope.

## Translation of Derive commands to MCP tools

| Derive keystrokes | MCP |
|---|---|
| A (Author) | `append` (engine tools also take the expression directly; every engine call lands its result as a new `#n`, so `#n` numbers drift; read the one `append` returns) |
| S / E / F+R·D·C / L / X | `simplify` / `expand` / `factor(amount=rational\|radical\|complex)` / `solve` / `approximate(digits)` |
| C D / C I / C L / C S | `derivative` / `integrate(lower,upper)` / `limit(at,side)` / `simplify("sum(k,k,1,n)")` |
| D F / D M | `declare_function` / `declare_matrix` |
| M S (Substitute) | `substitute(pairs)` |
| O P (Precision) | per-call `digits` only; there is no session precision |
| W S V + plot window, P P | `plot(exprs, xmin…ymax, set_view=true)`; the window already has the plot pane |
| K / "=" tests of guesses | `check` |
| B (Build) step-by-step | no tool; emulated with `simplify("3x+5-5=21-5")` per step |

## Replay result

Fully reproduced (same answer as the book): P1, P2, P3, P5, P6, P8 (limit → cos x), P9 (by hand), P10
(rational/radical/complex factoring of x⁴+1), P12 (graph), P13, P14, P16, P17, P18, P19, P20, P21 (graph
zoom through `set_view`), P22a–c (areas), P25 (φ nesting: 8/5, 13/8, (8x+5)/(5x+3)), all of Chapter 2
(products, `check` of the pattern guesses, powers identities, 1/7 at 80 digits, repeating decimals).
Partly: P7 (lists, only as literals), P11, P15, P22 (graph), P26, P27.

## Missing features, by priority for replicating the book

**A. Blocks a whole exercise**
1. `vector(expr, k, a, b[, step])` and `iterates(f, x, x0, n)`: both fail at parse
   ("unexpected token" on the first comma; any unknown multi-argument call fails). The book uses them in
   P7 (about ten exercises), P25 and P26 and P27, which become hand-written literal lists. (Known: ADR 0012
   defers `vector` tables.)
2. Calculus and algebra commands do not distribute over lists. `derivative`/`integrate` on `[x, x^2, …]`
   return `unsupported: vectors have no symplex tree`; `solve`/`approximate` on names that split into
   products report the misleading `matrices have no symplex tree`. The book says Factor, Differentiate,
   Integrate, Sum, Limit, Expand, approX and Plot all distribute (P7, P27). `factor`, `expand`,
   `simplify` and `approximate` already do.
3. Word input mode (`Options Input Word`). `force=mass*acceleration` parses as f·o·r·c·e = m·a·s·s·… so
   P15 cannot be written as in the book; only subscripted names (`F=m_a*a`) work, and the error is
   confusing. A session or per-call switch to multi-letter names is needed.
4. Plotting points and parametric curves. `plot(["x","[1,y]"])` → `parametric curves need a parameter
   range`; Derive plots a 2-vector `[x(t), y(t)]` over the plot window's range and a point `[1,y]`
   (P22 area picture, Chapter 1 parametric lists, circles via `[cos t, sin t]`).
5. Trig expansion (`Manage Trigonometry Expand`). `expand(sin(2x))` stays `sin(2*x)`; the book expects
   `2 sin x cos x`, `(4 sin x − 8 sin³x) cos x`, … (P24). No `expand sin(x+y)` either.
6. Radix (`Options Radix`, P23): no input or output base, and no `2#101` syntax (`#101` is read as an entry
   reference).

**B. Different results from Derive**
7. `simplify((1+i)^13)` stays `(1 + i)^13`; Derive returns −64 − 64i (P11). `expand` and `approximate` do
   give it. Complex arithmetic should be reduced by Simplify.
8. `simplify(phi(phi(x)))` gives `1/(1/x+1) + 1`; Derive combines it to a single fraction. `factor` does
   (P25).
9. `1/p` for a matrix stays `1/[[…]]` (P7: "1/p or p^-1 for inverses"); `p^-1` works. A dot operator for
   matrix product (`m.m`, P7) is a parse error; `m*p` already does the product.
10. `sin(30deg)` is read as 30·d·e·g; there is no degree unit or degree mode toggle for angles in input
    (P7 trig table, Chapter 9 later). Only `pi/6` works.
11. `solve` ignores a `Real` declaration: with `x :∈ Real` in the session, `x^6-1=0` still returns all six
    complex roots and `x^2+1=0` returns ±i. The book's P6 ("for all roots") matches the output; whether
    Derive 3.14 restricts to real roots under a Real declaration is unverified (`just derive` can check).
12. `solve(x^10=2^x)` returns symbolic LambertW branches and the lambertw spelling does not round-trip
    (parse error) or approximate; P26 expects a numeric crossing (between 58 and 59, from the table).
    The solver offers no numeric root finder.

**C. Interaction and presentation, not in the MCP tools**
13. Trailing-`=` entries (`38*42 =` stores the simplified product, listed in `acas://syntax` as R1)
    fail through `append` with "unexpected end of input"; it is the Chapter 2 "guess then check" idiom.
14. Plot-window features used by P12, P21 and P22: cross cursor with coordinates (Move, Center),
    Scale/Ticks settings per axis, F9/F10 zoom, and a vertical window split command are either GUI-only or not
    reachable from MCP (`plot` has `set_view`, which replaces most of them).
15. Large approximations print as a 10-digit integer mantissa with an `e` exponent (`1024e10`,
    `205891132100000`) instead of Derive's `1.024·10^13`; the table in P26 is hard to read.
16. Seen in the live window: `x :∈ Real` rendered with a stray digit above it in the entries pane (a
    scrolling artefact in the screenshot, entry #62).

## What a faithful replay of Chapters 1–2 still needs

Items 1–6 (A) remove every "by hand" workaround; items 7–9 and 13 are small, test-first fixes; items 10–12
and 14–15 are optional polish. Closing 1–4 and 7 would let all of Chapter 1 run keystroke for keystroke.
