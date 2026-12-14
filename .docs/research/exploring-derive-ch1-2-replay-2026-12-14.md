# Exploring Derive, chapters 1–2: second replay through `akinocas --mcp` (HEAD 01bd2c7)

Status: **Unverified** (a research note, not a decision). It updates
[exploring-derive-ch1-2-gaps.md](exploring-derive-ch1-2-gaps.md) (the 2026-12-13 replay, HEAD 52afb51) after the
Phase 11 steps that landed since (`vector`/`iterates`, list distribution, word mode, `settings`, `sum`/`prod`).

**Method.** The `akinocas` MCP tools were not mounted in the Claude session, so the release build
(`target/release/acas-app --mcp --headless`) was driven over stdio JSON-RPC by
`exploring-derive-replay/drive.py`. Every call of the table below is in
`exploring-derive-replay/ch1a…ch1e.txt`, `ch2.txt` and `probes.txt` (re-run with
`python3 -I .docs/research/exploring-derive-replay/drive.py <file>` from the repo root). **Headless only:**
the windowed server, the plot pane and the live window were not exercised. The book text is the OCR
(`Assembly_djvu.txt`); the screen pictures are unreadable in it, so pages 5 and 19 were read as images
(P7 matrix, P25, P26). Derive 3.14 was run with `just derive` for the points marked "Derive:" (new checks
71–74 of [derive-reference.md](derive-reference.md) §2j). Pages 1–4, 6–18 and 20 were not read as images.

Result key: ✓ same answer as the book; ~ works with a workaround or differs in form; ✗ cannot be done.

## Translation, as used

| Derive | MCP |
|---|---|
| A (Author) | `append`, or pass the expression straight to an engine tool (each engine call also appends its result as `#n`, so `#n` drifts: read the number a call returns) |
| S / E / F+R·D·C / L / X | `simplify` / `expand` / `factor(amount)` / `solve(vars)` / `approximate(digits)` |
| C D, C I, C L, C S | `derivative`, `integrate(lower,upper)`, `limit(at,side)`, `sum`; an element-wise list result is one call |
| D F, D M, D V | `declare_function`, `declare_matrix`, `declare_vector`; `define` for `m:=…` |
| M S (Substitute) | `substitute(pairs)` on an expression or `#n`, then `simplify #n` |
| O I W / C (Input Word) | `set_setting(input_mode, word\|character)`; `angle_unit` and `domain` likewise |
| O P (Precision) | the `digits` argument of one `approximate` call; no session precision |
| window split + 2D-plot designate, P | none needed: `plot(exprs, xmin…ymax, set_view)` |
| A part of an entry (arrow keys) | pass the part as `expr` |
| Guess then check (`38 42 = …`) | `append "38*42 ="` or `check` |

## Chapter 1, the 27 sample problems

| # | Book step | MCP call (abridged) | Result | |
|---|---|---|---|---|
| 1 | Factor Rational | `factor x^2-12x+35` | `(x - 5)*(x - 7)` | ✓ |
| 2 | Factor 123454321 | `factor 123454321` | `41^2*271^2` | ✓ |
| 3 | Solve | `solve x^2-23x+132=0` | `x = 12`, `x = 11` | ✓ |
| 4 | Plot y=x, x², x³ | `plot ["x","x^2","x^3"]` | three curves, SVG/PNG renders | ✓ |
| 5 | Expand | `expand (y-13)(y+5)` | `y^2 - 8*y - 65` | ✓ |
| 6 | Solve x⁶−1=0 | `solve x^6-1=0` | six roots; `domain=real` does not change it | ✓ Derive: the same six (checks 65, 72) |
| 7a | `vector(k^2,k,1,10)`, `vector(x^n,n,1,10)`, `vector(2^n,n,12)`, `vector((a+b)^n,n,5)` + Expand | `simplify`, `expand` | lists as in the book | ✓ |
| 7b | Differentiate the list | `derivative vector(x^n,n,1,10)` | `[1, 2*x, 3*x^2, …]` | ✓ |
| 7c | `iterates(cos x,x,0.3,4)` + approX | `approximate iterates(cos x,x,0.3,4)` | `[0.3, 0.9553364891, 0.5773340445, 0.8379206831, 0.6690097308]` (page 5 agrees) | ✓ |
| 7d | Trig table `vector([sin(n*30deg),cos…,tan…,cot…],n,0,6)` | same; with `angle_unit=degree`; with `n*pi/6` | `30deg` → `30*e*d*g`; with `angle_unit=degree` rows n=0..2 are right, but the poles (`tan(90)`, `cot(0)`) abort the whole table with `unsupported: opaque node "ComplexInfinity"…` or `result nests too deeply` | ✗ |
| 7e | Plot `vector([(cos t)^n,(sin t)^n],n,5)` (parametric), `vector(n x,n,-4,4,1/4)` (lines) | `plot` | `parametric curves need a parameter range` / `cannot plot vector` (the lists themselves simplify fine) | ✗ |
| 7f | `vector([n,1/n],n,23,33,1)` at 33 digits | `approximate {…,"digits":33}` | correct 33-digit table; no session precision to raise and restore | ~ |
| 7g | Matrices `m`, `p`, `2m`, `m+p`, `m.m`, `1/p`, `p^-1`, `2p+3m` | `define`, `declare_matrix`, `simplify` | all as expected; `1/p` inverts, `.` multiplies | ✓ |
| 7h | `vector(x^n-1,n,4)`, `vector(x^(2^n)-1,n,3)` + Factor | `factor` | factored lists | ✓ |
| 8 | Limit of the difference quotient | `limit (sin(x+h)-sin(x))/(x+h-x), h→0 right` | `cos(x)` | ✓ |
| 9 | Solve 3x+5=21 by Build | `simplify (3x+5=21)-5`, then `(…)/3`, `approximate` | `3*x = 16`, `x = 16/3`, `x = 5.333333333` | ~ (no Build; relation arithmetic covers it) |
| 10 | Factor x⁴+1: Rational, raDical, Complex; the two quadratics | `factor … amount` on each | `x^4 + 1`; `(x^2+√2x+1)(x^2−√2x+1)`; four complex linear factors | ✓ |
| 11 | `(1+i)^13` | `simplify (1+i)^13` | `-64 - 64*i` | ✓ (was ✗ on 12-13) |
| 12 | Graph sin, cos; read crossings with the cross cursor; Author 0.775, 3.925 | `plot`; `approximate pi/4`, `5pi/4` | the picture renders; no cursor | ~ |
| 13 | `solve sin(x)=cos(x)` | `solve` | `x = pi/4`, `x = -3*pi/4`. Derive: also `x = 5*pi/4` | ~ |
| 14 | Limit sin x/x | `limit … at 0` | `1` | ✓ |
| 15 | force = mass·acceleration, Word mode, Solve, Substitute 12 and 9.8, approX | `set_setting word`; `append`; `solve vars=[mass]`; `substitute #1`; `simplify #2`; `approximate #2` | `mass = force/acceleration`; `force = 588/5`; `force = 117.6` | ✓ (was ✗) |
| 16 | Factor 64x⁶−125y³ | `factor` | `(4*x^2 - 5*y)*(16*x^4 + 20*x^2*y + 25*y^2)` | ✓ |
| 17 | Declare `distance`, evaluate, approX | `declare_function`; `simplify distance(17,11,-5,-13)` | `2*sqrt(265)`, `32.55764119` | ✓ |
| 18 | Slope of 2x−3y=13 | `solve vars=[y]` | `y = 2*x/3 - 13/3` | ✓ |
| 19 | Circle: solve for y, plot the top, then both | `solve`; `plot ["sqrt(1-x^2)","-sqrt(1-x^2)"]` | two branches; two curves. `plot "x^2+y^2=1"` → `parametric curves need a parameter range` (wrong message; Derive 3 does not plot implicit equations either) | ✓ |
| 20 | Σk to 10, 20, 30, n | `sum` | `55`, `210`, `465`, `n*(n + 1)/2` | ✓ |
| 21 | Slope by zoom at (1,1), (2,4), (3,9) | `plot x^2` with a 0.002-wide view and `set_view`; `derivative` | a straight line on a grid without tick labels, so no slope can be counted; derivative 2, 4, 6 | ~ |
| 22 | Areas under x, x², x³ on [0,1]; picture with `[1,y]` | `integrate`; `plot ["x","[1,y]"]` | `1/2`, `1/3`, `1/4`; `[1,y]` → `parametric curves need a parameter range` | ~ |
| 23 | Radix 2 output, `32`, factor x⁴−1 | none | no radix setting; `2#100000` parses as entry `#100000`, `#b100000` is an error | ✗ |
| 24 | Trig expand `sin(2x)`, `sin(4x)`, `sin(6x)` | `expand`, `simplify` | unchanged (`sin(2*x)`). Derive: `2 sin x cos x` etc. (check 69) | ✗ |
| 25 | `phi(x):=1+1/x`, nesting, `phi^4(1)`, `iterates(1+1/x,x,1+1/x,5)` + Factor, then x=1 | `declare_function`; `simplify phi(phi(x))`; `factor iterates(…)`; `substitute #2`; `simplify #3` | `2 - 1/(x + 1)` ✓; `8/5` → `1.6` ✓; the factored list is `[(x+1)/x, (2x+1)/(x+1), 4*(3x+2)/(4*(2x+1)), 9*(5x+3)/(9*(3x+2)), …]`, an uncancelled constant in each element from the third on (the same terms factored one at a time are right); after x=1: `[2, 3/2, 5/3, 8/5, 13/8, 21/13]` ✓ | ~ (defect B2) |
| 26 | `vector([x,x^10,2^x,3^x],x,10,60,10)` + approX; narrow to 55..60 | `approximate … digits 6` | right values, but integers print exactly (`10240000000000`); the book shows `1.024 10^13` (page 19). No crossing is read by the tool | ~ |
| 27 | `vector(ln(x^n),n,5)`, Integrate the list | `simplify`, `integrate` | `[x*(ln(x) - 1), x*(ln(x^2) - 2), …]` | ✓ |

## Chapter 2, "Calculating"

All ✓ with `simplify`, `check`, `expand`, `approximate`: the 25×n and 75×n families (`25*16=400`, `75*23=1725`, …),
the `9*11 19*21 …` and `8*12 18*22 …` patterns (39·41=1599, 38·42=1596), `append "38*42 ="` and
`check 38*42=1596` (the guess idiom; was ✗ on 12-13), `(n-1)(n+1)`, `(n-a)(n+a)`, the power identities
(`3^2+4^2=5^2` true; `4^2+5^2=6^2` false, and `simplify` gives `41 = 36`, as Derive does, check 73),
`(3n)^2+(4n)^2=(5n)^2` true, `1^3+2^3+3^3=(1+2+3)^2` true, `(n-1)^3+n^3+(n+1)^3=(3n)^2` "depends on n", the
decimals of 1/4 … 4/7, 1/7 and 2/7 at 80 digits (`digits:80`), 1/9, 1/11, 1/17, 1/37, 1/3 at 12 digits, and the
repeating-decimal fractions (37/99, 24/99, 13/99, 97/99, 7/99, 1+62/99, 379/999, 264/9990 approximate back to the
decimals; `sum 37/100^k, k=1..inf` = 37/99). The book's advice to restore 6-digit precision after 12 or 80 digits
does not arise: the precision is per call. Not run: the book's last example `13.0043924392…` (the OCR does not
give its repeating block).

## What is still missing, by class

**Not gaps:** Derive solves x⁶−1 with all six roots under any declaration (check 65); Derive 3 does not plot implicit
equations either.

### A. Engine or parser (the replay cannot be done without them)
1. **`deg` / `°`** (P7 table; P11.10, ADR 0044): `30deg` parses as `30*d*e*g` and then silently *simplifies* to
   `sin(pi*e*d*g/6)`; `°` is a lexer error. A multi-letter name that splits into constants is a trap: it should
   be a name or an error. `angle_unit=degree` already makes `sin(30)` right.
2. **Undefined and infinite values (NEW; closed the same day by P11.11, ADR 0046: the constants `zoo` and `nan`, shown `±∞` and `?`).** `1/0`, `tan(pi/2)`, `tan(90)` in degree mode and
   `cot(0)` fail with `result too large: result nests too deeply`, or inside a list with
   `unsupported: opaque node "ComplexInfinity" has no symplex tree`; `approximate` says `cannot evaluate infinity
   to finite precision`. Derive answers `"+-"inf` for all three (check 71) and the book's trig table contains
   them. This needs an undirected-infinity value (and probably `?`, undefined) in the expression tree and the
   printers, and element-wise lists that survive one bad element.
3. **Trig expand** (P24; P11.9): `expand` and `simplify` leave `sin(2x)`; Derive's forms are in check 69.
4. **Radix** (P23; ADR 0045, backlog): input and output base 2..36; no `2#101` syntax.
5. **`LambertW`** (P26; P11.5): `solve x^10=2^x` returns three `LambertW` branches; one prints as
   `lambertw(…, -1)`, the other two as `LambertW(…)`, and none of them parses back as a function (`approximate`
   multiplies the letters: `L*a*m*b*2.718281828*r*t*W*…`), so the crossing the book looks for cannot be read.
   Derive has no closed form here; the numbers come from a table, so a table also needs readable floats (B1).
6. **Session precision** (O P; ADR 0044, P11.10): `set_setting precision` is "unknown setting". Per-call `digits`
   covers every book use except Approximate mode (Simplify itself giving decimals).

### B. Defects in what exists (small, test-first)
1. **Large approximations** (P11.6, check 68): `approximate` of an integer-valued result returns the exact integer
   (`10240000000000`, `42391158275216203514294433201`), where Derive gives `1.024*10^13`; the P26 table is
   unreadable as numbers. Beyond the printer change planned in P11.6, `approximate` must turn integers into decimals.
2. **`factor` of a list leaves common factors** (NEW): `factor iterates(1+1/x,x,1+1/x,5)` gives
   `4*(3*x + 2)/(4*(2*x + 1))`; the same terms factored singly give `(3*x + 2)/(2*x + 1)`. P25 expects the
   cancelled fractions.
3. **`solve sin(x)=cos(x)`** returns two of Derive's three solutions (check 72). Low priority.
4. **Misleading errors:** `plot "x^2+y^2=1"` and every 2-vector say `parametric curves need a parameter range`;
   `1/0` says `nests too deeply`.

### C. Present in the app, not reachable over MCP (P11.8, P11.10)
- **Parametric curves and points in `plot`:** `Curve.range` exists in the GUI; the tool has no `t_min`/`t_max`
  and rejects `[cos(t),sin(t)]`, `[1,y]` and a vector of expressions (`cannot plot vector`). P7 (three plots),
  P22 and the circle need them.
- **Plot decoration:** the PNG/SVG has an unlabeled grid, so the "mathematical microscope" (P21) and every
  "read the marker" step (P12) cannot be followed by eye; there is no coordinate readout.
- `set_option`/`get_options` (ADR 0044) as one place for precision, radix and trig options.

### D. Derive user-interface ideas with no MCP analogue (backlog, ADR 0012 / 0013)
Build (step-by-step; the only use in Chapters 1–2 is P9, emulated by relation arithmetic); plot cursor, Center,
Scale and Ticks per axis, F9/F10 zoom (replaced by `plot` + `set_view`); window split and Designate;
highlighting a sub-expression (pass it as `expr`); F3/F1 copy and window keys; `Alt`-typed symbols.

## Closed since the 12-13 note
`vector` and `iterates` (A1); Differentiate/Integrate/Sum/Limit/Factor/Expand/approX over lists (A2); word input
mode (A3, via `set_setting`); `simplify (1+i)^13` and `simplify phi(phi(x))` (B7, B8); `1/p` and `m.m` (B9); trailing
`=` in `append` (C13). Still open from that note: A4 (parametric/point plot), A5 (trig expand), A6 (radix), `deg`
(B10), LambertW (B12), large-number printing (C15), plot-window controls (C14).

## Priority for a faithful replay of Chapters 1–2
1. Undefined/infinite values (A2): new, and the book's own table needs it.
2. `deg` (A1) and the `factor`-over-list cancellation (B2): small and test-first.
3. Parametric/point `plot` (C; P11.8), then trig expand (A3; P11.9), then `approximate` of integers with the
   P11.6 printer (B1), then precision and `LambertW` numerics.
4. Radix and Build stay in the backlog; Chapters 1–2 have one exercise each.
