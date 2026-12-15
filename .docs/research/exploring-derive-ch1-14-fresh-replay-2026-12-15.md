# Exploring Derive, chapters 1, 2, 4–9, 11 and 14: fresh replay through `akinocas --mcp` (HEAD 1a1e90e)

Status: **Unverified** (a research note, not a decision). Fourth pass over the same ten chapters. The earlier ones
([ch1-2](exploring-derive-ch1-2-replay-2026-12-14.md), [ch2-14](exploring-derive-ch2-14-replay-2026-12-14.md),
[windowed](exploring-derive-ch1-14-windowed-replay-2026-12-14.md), [walkthrough gaps](book-walkthrough-gaps.md)) found the gaps
that the plan phase P11 then closed. This pass asks: **what is left, and what did the replays never ask?**

**Method.** `target/release/acas-app --mcp --headless` (rebuilt from HEAD) driven over stdio with `exploring-derive-replay/drive.py`;
the `initialize` instructions and the `acas://syntax` resource were read first and the book steps translated from them. Two parts:

1. **Regression pass:** 32 of the 36 earlier scenario files (1 033 calls) on the new build; every error was read, `#n` drift of the scenarios
   discarded. Not rerun: `ch3-8-probes`, `ch3-16-extra-probes`, `ch15-16-appendix-a-probes`, `probes` (chapters 3, 15, 16 and early probes).
   **Book coverage is inherited from those scenarios.** To test that, the 250 `type …` expressions of the keystroke boxes of the ten chapters were
   extracted from the OCR and matched against all scenario files: 200 appear verbatim (modulo OCR `^`/`—` damage); the other 50 are OCR garbage or
   the same expression spaced differently (`asinx`, `[cosx,sinx]`, `sinx/x`, `distance(17,11,-5,-13)`), read by eye. This session did **not** re-read the chapters' prose.
2. **New coverage (472 calls, `r4-*.txt`), my own variants, not book text:** what the Opportunities blocks invite ("make up your own") and
   Derive features the examples lean on: number functions, factoring families, sums with symbolic bounds,
   symbolic 3×3 systems, matrix products, abs equations, complex powers and roots, trig simplify/expand/collect, exact values,
   inverse-trig compositions, trig equations, limits, Riemann sums, Taylor, improper integrals, Newton iteration.

Derive 3.14 (`just derive`, about 25 expressions) settled every result marked "Derive:" below; the other new results were judged by hand. Headless only: no window was opened, so the GUI items of the
windowed note (legend labels, selection box) are not re-checked.

Result key: ✓ same answer as the book (inherited scenarios) or as Derive; **ran** = a new variant that ran with a plausible answer, not compared with
a book answer or Derive; ~ same value, different form; ✗ blocked or wrong.

## What the regression pass shows

Closed since the 2026-12-14 notes and now ✓: plots of chapters 8, 9, 11 (parametric, points, `re`/`im`), symbolic and dependent linear
systems (`@1`), rational cancellation, Trigonometry Expand, `sin(x+pi)`, exact `sin(pi/12)`, `cos(pi/5)`, `sin(18deg)`,
`1/p` and `m.m`, `vector`/`iterates`, `deg`. The 3×3 generic system now solves with `a_1`-style names. (Typing `a1 x+…` reads `a·1` by rule N4, so my first try became one repeated equation and
answered `[x=@1,y=@2,…]` with no warning; the book's own symbolic system uses `a…f`, not `a1`.) Everything else in the 36 files answers as in the notes
of 2026-12-14/15; the open items below are the ones that survived.

## Verdict per chapter

| Ch | Verdict | What is left |
|---|---|---|
| 1 Why we like Derive | ✓ ~ | radix (`Options Radix`, P23) ✗; `Options Precision` has no setting (the `digits` argument per call) ~; `factor` of an *expression* that is a number (`2^11-1`) ✗ |
| 2 Calculating | ✓ ~ | `approximate 2^100` prints `12676506e23` ~; `mod`/`gcd`/`lcm`/`comb` do not evaluate (appendix functions, no chapter uses them) ~ |
| 4 Factoring | ✓ ~ | every exercise ✓; 40 new families **ran**; Precision Approximate + Factor Radical ✗ (unchanged); order/forms ~ |
| 5 Sums | ✓ ✗ | all opportunities ✓, new symbolic and infinite sums **ran** (a result `Zeta(3)` cannot be typed back, gap 13); `r^n` to `m` ✗ (opaque `Piecewise`); off-book: `i` as the index is wrong (gap 1) |
| 6 Linear equations | ✓ | symbolic 2×2, dependent, inconsistent ✓; new 3×3 and nonlinear pairs **ran**; `A^-1 . v` with spaces ✗ (parse error) |
| 7 Quadratic, seven ways | ✓ ✗ | `iterates` ✓; `iterate`, `iterates` without a count ✗; off-book: `iterates` with `diff` in the body is wrong (gap 2) |
| 8 Complex numbers | ✓ ✗ | plots ✓, powers/roots of unity ✓; square root of a Gaussian number, `i^i`, `e^(i*pi/3)`, `sin(1+i)` stay unevaluated ✗ |
| 9 Trigonometry | ✓ ✗ | identities, `check`, expand/collect ✓; `cos(asin x)`, `sin(acos x)`, `asin(sin 2)` unevaluated ✗ |
| 11 Trig equations | ✓ ✗ | 30 new equations **ran** (also `sin x cos x=1/4`, which Derive cannot do); `solve(…)` as an expression ✗; numeric roots (`cos x = x`) ✗ |
| 14 Calculus | ✓ ✗ | book exercises ✓; new derivatives, limits (also Riemann sums to `1/3`), Taylor and 30 integrals **ran**; divergent integrals ✗; `declare` interval ✗; `x^n` ✗ |

## Gaps, ranked

**N** = new in this pass, **P** = already in the plan or an ADR, **K** = known from earlier notes and still open.

1. **N, off-book — wrong result: `i` as a dummy index in `sum`, `prod`, `limit`.** (The book types `n` for sums and `i` appears only in `line(g,h,i,j)`;
   I found this with variants. Ranked first for being silent, not for blocking the book.) `i` is the imaginary unit (the decided difference of the `line(g,h,i,j)` item), so the index is silently a constant:
   `sum(i^2,i,1,4)` → `-4` (Derive: **30**), `sum(i,i,1,3)` → `3*i`, `prod(i,i,1,4)` → `1` (24), `limit(sum(i,i,1,n)/n^2,n,inf)` → `0`
   (1/2), `sum(sum(i*j,i,1,3),j,1,3)` → `18*i` (36). `vector(i^2,i,1,5)` is right (inconsistent). `i` is a common index outside the book. **Owner decision:** an error naming the reserved constant (as `declare_function`
   already gives) or the bound variable shadows the constant (Derive writes the unit as `#i`, so `i` is free there). Only `i` was probed; `e` and `pi` as indices were not.
2. **N, off-book — wrong result: `iterates` with `diff` in the body.** Newton's method (the book never uses it: no `Newton`, no `DIF` inside `iterates`):
   `simplify iterates(x-(x^3-3x)/diff(x^3-3x,x),x,2,3)` → `[2, -1/(3(x-1))+1/(3(x+1))+2, …]`, a rational function in `x`, not a number. Derive:
   **`[2, 16/9, 8192/4725, 1099511627776/634802412825]`**. The same body with the derivative typed out (`3x^2-3`) is right; my hypothesis (not traced) is that the binder substitution
   skips the term when `diff` also binds `x`. Same for a defined `f` (`x-f(x)/diff(f(x),x)`).
3. **K (P11.10) — session precision / output settings.** `set_setting` knows `input_mode`, `implicit_mul`, `domain`, `angle_unit`; no `digits`
   (the book's `Options Precision 33`, `Approximate`/`Exact`/`Mixed`) and no radix (P23; ADR 0045 backlog). Per-call `digits` covers the arithmetic.
4. **K (P11.6) — large and small approximations.** `approximate 1.024*10^13` → `1024e10`; `2^100` → `12676506e23`; with `digits:5`, `12677e26`.
   Book P26 and the chapter 1 tables of `2^x`, `x^10`. Planned; the printing change is still the open step.
5. **N — number functions parse and print but do not evaluate.** `mod(17,5)`, `gcd(84,36)`, `lcm(4,6)`, `comb(10,3)` come back unchanged;
   input-syntax lists them as supported. Derive: `2`, `12`, (`LCM` not run), `120`. `round` and `ceiling` are not Derive 3.14 functions either (Derive reads them as
   products too), so they are not gaps. Appendix A of the book lists them; chapters 1–14 do not need them.
6. **N — `factor` does not evaluate a numeric expression first.** `factor 2^11-1` → `2^11 - 1`, `factor 2^64-1` unchanged; `factor 18446744073709551615`
   and `factor 360` work. Derive: `23*89`. Chapter 1's "factor 123454321" works; any "factor 2^n-1" exercise does not.
7. **K — divergent and singular improper integrals.** Still `int(…)`: `1/x` and `x` and `1` from 1 or 0 to `inf`, `sin(x)` to `inf`,
   `1/x^2` on (0,1). Derive: `inf` for `1/x^2` on (0,1) (checked) and for `1/x`, `1/sqrt(x)` to `inf`. **K — `declare` takes a class only**
   (`b>1`, `(1,inf)` refused), so `1/x^b` to `inf` stays; `x^n`, `x^b` (indefinite) and `r^n` to `m` give "opaque node `Piecewise`" (ADR 0046 loss).
8. **N (extends K) — elementary functions of complex arguments.** Derive: `SQRT(#i)` → `√2/2+√2#i/2`, `SQRT(-#i)` → `√2/2-√2#i/2`, `#i^#i` →
   `#e^(-π/2)`, `#e^(#i π/3)` → `1/2+√3#i/2`, `SIN(1+#i)` → the `e`/`sin 1`/`cos 1` form, `(COS x+#i SIN x)^3` → `#e^(3#i x)`.
   AkinoCAS: all unevaluated. It shows in **`solve`**: `x^2+i=0` → `x = sqrt(-i)`; `x^2+(1+i)x+i=0` (roots `-1`, `-i`) → `x = -1/2 - i/2 + sqrt(2)*sqrt(-i)/2`.
   Derive solves the first (`±(√2/2−√2#i/2)`). `approximate` is right everywhere, so the numbers exist.
9. **N — inverse-trig compositions.** `cos(asin x)` → unchanged (Derive `SQRT(1-x^2)`), `sin(acos x)`, `asin(sin 2)` (Derive `π-2`), `acos(cos 1)`, `atan(tan 1)`.
   `sin(asin x)`, `tan(atan x)` work.
10. **N — `solve` of an absolute value.** `solve abs(x-1)=3` → `abs(x - 1) - 3 = 0` (an echo, with the equation moved to one side). Derive: `[x=-2, x=4]`.
    Chapter 12 material, but chapter 8 and 14 use `abs`. Inequalities (`2x<12`, `x^2>4`) are the recorded post-v1 gap of ADR 0024.
11. **K — expression forms of commands.** `solve(sin(x)=1/2,x)` inside an expression, `iterate(f,x,x0,n)` (nth term), `iterates(f,x,x0)` (no count). The error
    for `solve(…)` now says "use the `solve` tool" (improved). **N:** `approximate integrate(1/x,x,1,10)` answers `int cannot take 1 argument(s) … (`inte`)`: the
    character-mode split of the unknown word `integrate` hides the cause.
12. **K (P11.5) — numeric roots.** `solve cos(x)=x`, `sin(x)=x/2` echo `f(x) = 0`.
13. **N, small — a result that cannot be typed back.** `sum(1/n^3,n,1,inf)` prints `Zeta(3)`, and `Si(1)` for `int(sin(x)/x,x,0,1)`; typing `Zeta(3)` or `zeta(3)`
    reads `Z*e*t*a*3` (and `approximate zeta(3)` is garbage). `erf` reads back. The canonical text of a reply is not always valid input.
14. **N, small — syntax and arguments.**
    - `[[1,2],[3,4]]^-1 . [5,6]` → "malformed number" (the `.` after `-1` or after a space); `^(-1).[…]` works. `2.5.[1,2]` too.
    - `derivative`, `integrate`, `steps` require `var`/`n`; a missing field answers "invalid arguments: missing field `var`" (no default `x`, no hint).
    - `check` still refuses a list of relations; `solve x+y=27` (no `vars`) says "choose a variable".
15. **Cosmetics (K):** `-(4*x)` for `-4x` in lists, `e^x^2/2` for `e^(x^2)/2` (right-associative, but unreadable), `-((4*x-5*y)*(4*x+5*y))` for `25y^2-16x^2`,
    `sin(pi/8)` as `sqrt(2)/(4*sqrt(sqrt(2)/4+1/2))` (Derive has `cos(pi/8)` as `SQRT(SQRT(2)/4+1/2)`), `approximate` leaves `x + 2.69 - 3.5`.

## Still open from the earlier notes (reproduced in this rerun, not new)

`factor` with `amount:"bogus"` falls back silently; `solve sin(x)^3=1/8` lists unevaluated `asin(…i…)` roots and `solve sin(x)=2` gives `asin(2)`, `pi - asin(2)` (Derive:
`pi/2+i*(…)`); `solve` lists roots in descending order (`3` before `2`; the book shows 2, 3); `sum(x^n,n,0,inf)` stays a `sum` (Derive `?`); `ln(1/2)` stays (Derive `-LN(2)`);
`simplify sin(4x) trig=expand` has no sines-only form (Manage Trigonometry Expand Sines); `declare_function line(g,h,i,j)` is refused (decided: `i` is the unit, message now clear);
`factor` of an equation also normalises its right side; `approximate` of a factored quadratic prints `(x + (-2.5 - 0.866025*i))`.

## Checked and **not** gaps

- Undefined `f(x)`: `simplify f(x)` → `f*x`, `derivative f(x)` → `f`. Derive does the same (`DIF(F(x),x)` → `f`): a letter followed by parentheses is a product until `f` is defined.
- `ROUND`, `CEILING` as Derive 3.14 functions do not exist (parsed as products there too).
- `SOLVE(SIN(x)*COS(x)=1/4,x)`: Derive leaves it; AkinoCAS returns four exact (unsimplified) `atan` roots.
- The two-roots-of-`sin x = 1/2`, `tan(90deg) = zoo`, relations that stay relations: decided differences (ADR 0018, 0046).

## Derive 3.14 checks of this pass (to number in derive-reference.md §2j when a test pins them)

- `SUM(i^2,i,1,4)` → `30`; `MOD(17,5)` → `2`; `GCD(84,36)` → `12`; `COMB(10,3)` → `120`; `INT(1/x^2,x,0,1)` → `inf`.
- `ASIN(SIN(2))` → `pi-2`; `COS(ASIN(x))` → `SQRT(1-x^2)`; `#i^#i` → `#e^(-pi/2)`; `#e^(#i*pi/3)` → `1/2+SQRT(3)*#i/2`;
  `SQRT(#i)` → `SQRT(2)/2+SQRT(2)*#i/2`; `SQRT(-#i)` → `SQRT(2)/2-SQRT(2)*#i/2`; `LN(#i)` → `pi*#i/2`;
  `SIN(1+#i)` → `(#e/2+#e^-1/2)*SIN(1)+#i*(#e/2-#e^-1/2)*COS(1)`; `(COS(x)+#i*SIN(x))^3` → `#e^(3*#i*x)`.
- `SOLVE(x^2+#i=0,x)` → `[x=SQRT(2)/2-SQRT(2)*#i/2, x=-SQRT(2)/2+SQRT(2)*#i/2]`; `SOLVE(ABS(x-1)=3,x)` Simplify → `[x=-2,x=4]`.
- `ITERATES(x-(x^3-3*x)/DIF(x^3-3*x,x),x,2,3)` → `[2,16/9,8192/4725,1099511627776/634802412825]`; Factor Rational of `2^11-1` → `23*89`.
- Tooling: a run of five Simplify keys saved `OUT.MTH`; runs of six and of twelve keys (and one of six with a 120 s wait) printed "no OUT.MTH" and the cause was not found;
  two to four keys with `-n` and a screenshot always worked.

## What to do next (Proposed)

**A. What still blocks the ten chapters' own exercises** (ranked by how much of the book each stops):
1. P11.10 `digits`/radix and P11.6 large-number printing (chapters 1–2 tables, the 33- and 80-digit exercises).
2. Divergent integrals plus `declare` intervals (gap 7) and the opaque `Piecewise` results (`x^n`, `r^n`): all of chapter 14's area-to-infinity family and chapter 5's `r^n`.
3. The expression forms `solve(…)`, `iterate`, `iterates` without a count (gap 11), and the complex elementary functions (gaps 8, 9) for chapter 8's `sin(i)`.
4. P11.5 numeric roots.

**B. Silent wrong results found off-book** (small, fix before more features; not ranked by the book):
1. `i` as an index in `sum`/`prod`/`limit` (gap 1; needs the owner's choice: error or shadowing).
2. `iterates` with `diff` in the body (gap 2).

**C. Cheap evaluation gaps for one commit:** `mod`, `gcd`, `lcm`, `comb` on integers; `factor` of a constant expression; `solve abs(…)=c`; make a printed `Zeta(3)`/`Si(1)` readable as input.

Leave inequalities (ADR 0024), the interval `declare` UI and the GUI details for the next owner decision.

## Follow-up: the two silent wrong results (Phase 12a, 2026-12-15)

Replayed the 41 scenario files (`r4-*` and the 32 earlier ones) on the build after plan A against the build before it; only these
lines changed:

- `iterates` with a `diff` in the body gives numbers: `[2, 16/9, 8192/4725, 1099511627776/634802412825]` (`r4-undefined-f-newton`),
  `[2, 1.777777778, …]` approximated (`r4-ch14`, `r4-undefined-f-newton`).
- `i` as the variable of `sum`, `prod`, `lim`, `vector` is an error with the reason ("`i` is the imaginary unit"), in `r4-ch5-6`,
  `r4-ch6-7` and `r4-large-and-index-i`; before, `sum(i^2,i,1,4)` gave `-4`, `prod(i,i,1,4)` gave `1` and the limit `0`.

`g(x):=diff(x^3,x)` with `g(2)` gives `diff(8, 2)` and `g(y)` gives `3*y^2` since step P12a.4, as Derive does (checks 105–106); `h(k):=sum(k^2,k,1,3)` with `h(5)` stays `sum(25, 5, 1, 3)`
(it was 14, then 75 for a typed `sum(5^2,5,1,3)`). The replay of the 41 files is identical before and after that step.

## Follow-up: the cheap evaluations (Phase 12b, 2026-12-15)

Replayed the 45 scenario files on the build after plan B against the build before it (the commit of the 12a docs); only these lines changed:

- `mod(17,5)` → `2`, `mod(-7,3)` → `2`, `gcd(84,36)` → `12`, `gcd(12,18)` → `6`, `lcm(4,6)` → `12`, `comb(10,3)` → `120`, `comb(5,2)` → `10`
  (`r4-ch1-2-4`, `r4-ch5-6`, the appendix and extra probes; `approximate gcd(12,18)` and `approximate comb(5,2)` no longer an error).
- `factor 2^11-1` → `23*89` and `factor 2^64-1` → `3*5*17*257*641*65537*6700417` (`r4-ch1-2-4`, `r4-ch5-6`).
- `solve abs(x-1)=3` → `x = 4`, `x = -2`; `solve abs(2x+1)=5` → `x = 2`, `x = -3` (`r4-ch5-6`, `r4-ch6-7`); before, the equation was echoed.
- `[[1,2],[3,4]]^-1 . [5,6]` → `[-4, 9/2]`; before, a malformed number (`r4-ch6-7`).
- `Zeta(3)` and `Si(1)` read back as the function calls; `approximate Zeta(3)` → `1.202056903` (`r4-special-names`); `approximate` of a `LambertW(…)` typed as printed
  gives `1.07755015` and `-0.9371092012` (`probes`).
- Entry numbers after a declaration shift by two in `ch3-16-extra-probes`: the calls that used to fail now give a result and append an entry.

Derive differences decided: `solve abs(x)=x-2` gives no solutions (Derive echoes `[ABS(x)-x=-2]`), ADR 0055 §3. Over the complex domain an equation with an absolute value stays an echo.

