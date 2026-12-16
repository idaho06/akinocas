# Exploring Derive (Glynn, 3rd ed.) walkthrough: gaps in AkinoCAS

Date: 2026-12-15. Chapters 1, 2, 4, 5, 6, 7, 8, 9, 11, 14 (plus the abs/declare part of 12) driven
through `akinocas --mcp` (release build of HEAD `bfea000`, windowed; plots checked in a window
screenshot). Keystroke instructions were translated to MCP tool calls (Simplify → `simplify`,
Factor → `factor amount=`, soLve → `solve`, Manage Substitute → `substitute`, Build → arithmetic on
an equation `(eq) - 5x`, Calculus → `derivative/integrate/limit/sum`, Plot → `plot`, Declare →
`declare`/`declare_function`/`declare_matrix`). Status of this file: findings, not decisions.

## Result

About 450 calls. Nearly everything in the ten chapters works and matches the book: factoring
(including `x^105-1` and Factor Trivial/Rational/raDical/Complex), symbolic and numeric sums
(`sum n^7`, harmonic partial sums, infinite series), linear systems (dependent → `@1`, inconsistent,
symbolic 2x2/3x3), quadratics (8 methods, iterates), complex numbers (`i^n`, `(1+i)^n`, re/im plots),
trig identities with `check`, unit-circle tables with `deg`, trig solving, calculus (limits from
one side, areas, `x^b` with `b` positive), matrices (`m.p`, `1/p`, `m^-1`, transpose, `det`).

## Gaps (each confirmed in AkinoCAS; Derive 3.14 confirmed where noted)

Priority order, my suggestion:

1. **Exact trig values at multiples of 15° / pi/8 / pi/10. Fixed 2026-12-15 (plan P11.16, ADR 0052).** `sin(pi/12)`, `cos(pi/12)`, `sin(pi/8)`,
   `sin(pi/10)` stay unevaluated. Derive: `SIN(pi/12)` → `SQRT(6)/4-SQRT(2)/4`; `COS(pi/8)` →
   `SQRT(SQRT(2)/4+1/2)` (checked). `tan(pi/8)` already works. Affects ch9 unit-circle work.
2. **Divergent improper integrals. Fixed 2026-12-16 (Phase 18, ADR 0060).** `int(1/x,x,1,inf)`, `int(1/sqrt(x),x,1,inf)`, `int(x,x,1,inf)`
   stay as `int(...)`. Derive gives `inf` (checked). Ch14's whole "area to infinity" series
   (1/x, 1/x^2 … 1/x^b) is half-answered: convergent powers work, divergent ones echo.
3. **`Declare Variable` with an interval.** Only real/complex/integer/positive/nonnegative/negative/
   nonpositive exist. The book asks for "b real and bigger than 1" for `int(1/x^b,x,1,inf)`;
   with `b` positive the integral echoes. Fixed 2026-12-16 (Phase 19, ADR 0061; owner window check passed).
4. **`solve`, `factor`, `expand`, `approximate` as expression functions.** The book authors
   `solve(sinx=1/2,x)` then Simplify, then approX. Here `simplify solve(sin(x)=1/2,x)` is a parse
   error, and in word mode `factor(x^2-1)` becomes the product `factor*(x^2-1)`. Derive's
   `SOLVE(SIN(x)=1/2,x)` simplifies (derive-reference check 82). `iterate(f,x,x0,n)` (nth term) and
   `iterates(f,x,x0)` without a count (ch7) also fail.
5. **Complex-argument evaluation.** `simplify sin(3+4i)` and `re(asin(2))` stay unevaluated
   (`approximate` works). Derive splits `SIN(3+4#i)` into `sin 3 cosh 4 + i cos 3 sinh 4`, with the hyperbolics
   written as exponentials (checks 127–135), and the book plots `re(asin x)`, `im(asin x)` (plots work; the
   symbolic forms do not). Fixed 2026-12-16 (Phase 20, ADR 0062; owner window check passed): Simplify splits
   `sin`, `cos`, `tan`, the hyperbolics, `ln`, complex powers and `asin`/`acos`/`atan` of a constant into `re + im*i`;
   `re(asin(x))` for a symbolic `x` and `atan(2i)` still stay as typed.
6. **`i`, `e`, `d` as parameter names.** `declare_function line(g,h,i,j)` (ch14) fails with the
   misleading message "distinct variable names as parameters" because `i` is the imaginary unit
   (Derive keeps `#i` for the unit and lets plain `i` be a variable). At least improve the message.
7. **Output radix** (ch1 #23, Options Radix 2..36): no setting. Low priority.
8. **Trig Expand variants.** `simplify sin(4x) trig=expand` gives `4cos^3 sin - 4 sin^3 cos`, no way to
   ask for the sines-only form `(4 sin x - 8 sin^3 x) cos x` of Manage Trigonometry Expand Sines.
9. **Solve niceties.** Roots come descending (`x^2-5x+6=0` → 3, then 2; the book shows 2, 3);
   `solve sin(x)^3=1/8` in the real domain lists non-real `asin(...)` roots.
10. **Cosmetics.** `approximate` of a factored quadratic prints `(x + (-2.5 - 0.866025*i))`;
    `substitute` leaves `--5` and `+ -547/39` (parses, but ugly); `factor` of an equation also
    normalises the right side, which the book wants left alone ("record a guess").
11. **Inequalities.** `solve 2x<12`, `-2x<12`, `x^2>4`, `abs(x)<3` answer "solving inequalities is not available yet" (ch12). Derive solves them: one entry per piece,
    `-3<x<3` for a bounded piece, `x*SIGN(k)<12/ABS(k)` for `k*x<12` (checks 136–141). Fixed 2026-12-17 (Phase 21, [ADR 0063](../adr/0063-solve-inequalities.md)): one entry per piece, `a < x < b` as a chained relation, `x*sign(k) < 12/abs(k)` for a symbolic coefficient.

## MCP ergonomics found on the way (fixes: plan P11.17, ADR 0053)

1. `plot` always returns the whole SVG as text (about 48 KB for five curves); no way to ask for the `curves #n` line alone.
2. Argument typing is uneven: `xmin/xmax/...` are numbers, `t_min/t_max` and the other input-syntax arguments strings (an integer is
   rejected with "expected a string").
3. `append "38*42="` stores `38*42 = 1596` (syntax rule R1), but `simplify "38*42="` is a parse error; the resource does not say the
   trailing `=` is an `append` feature.
4. Parse errors say only `unexpected token at bytes 14..15` (no offending text, no hint, nothing pointing at the tool for
   `solve(…)`); `declare_function` with the parameter `i` answers "distinct variable names as parameters" whatever the reason.
5. Every engine call appends an entry (the walkthrough reached `#439`); only `plot` has `transient`. A `declare` leaks into later
   results until `undo`/`reset` (`integrate 1/x` after `declare x negative` gave `ln(-x)`; that was test pollution, not an engine bug).
6. A text reply is two blocks, the canonical text and the same results as LaTeX (each result on its own line); the second block is rarely
   wanted by an agent. (An earlier note here said twelve blocks for `solve x^6-1=0`: it is two blocks with six lines each.)
7. `substitute` does not simplify and prints negative values as `--5` and `+ -547/39`: a negative numeric literal has the printer level
   of an atom.
8. One `settings` call on the 836 MB debug binary did not return (windowed, killed after minutes). Investigated 2026-12-15 without a display:
   headless the debug build answers `settings` in 2 ms and `simplify` in 25 ms, so it is not a slow build. In the windowed bridge the relay thread
   called `ctx.request_repaint()` before it put the request into the app's channel; egui runs the repaint callback synchronously, so an idle window could
   wake, drain an empty channel and sleep until the next input, which leaves a tool call unanswered. Fixed (`relay_requests` in `acas-app/src/mcp.rs`,
   send first, then repaint; a test fails on the old order). Not reproduced on a window, so the fix is not proven to be the cause of the one hang.
- Interactive-only book material has no MCP equivalent and was not exercised: marker reading, F9/F10 zoom, Center, Ticks, Options
  Precision Mixed, F3 copy. (Zoom and view exist through `plot` `set_view`.)

## Not gaps (checked)

Two-sided `limit 1/x at 0` returns `lim(...)`; Derive printed nothing within 60 s (check 77).
The book's 1..1000 harmonic value 6.48547086566 is a Derive 2 artefact: the true sum is
6.48547086055, which we print.
