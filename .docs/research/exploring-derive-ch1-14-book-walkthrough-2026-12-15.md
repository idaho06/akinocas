# Exploring Derive, chapters 1, 2, 4, 5, 6, 7, 8, 9, 11, 14: a walkthrough from the book text (HEAD 87e5283)

Status: **Unverified** (a research note; the ranking at the end is **Proposed**).

## Method

- `target/release/acas-app --mcp --headless` (rebuilt from HEAD), driven over stdio with `exploring-derive-replay/drive.py`. The `initialize`
  instructions and the `acas://syntax` resource were read first; every keystroke box was translated into tool calls (Simplify → `simplify`,
  Factor → `factor amount=`, soLve → `solve`, Manage Substitute → `substitute`, Build → arithmetic on an equation such as
  `simplify (88x-104=600)+104`, Calculus → `derivative`/`integrate`/`limit`/`sum`/`taylor`, Plot → `plot`, Options Precision → `digits`).
- **Unlike the earlier passes, this one read the chapters' text** (OCR of the 3rd edition) and built each scenario from the book's numbered
  problems, worked examples and "Opportunities", not from the old scenario files: `exploring-derive-replay/r5-ch{1,2,4,5,6,7,8,9,11,14}.txt`
  (about 800 calls; chapter 1's 27 problems, the chapter 2 patterns, every worked example of the others). Where the OCR was damaged I used the
  obvious reading (the book's 3×3 system answer prints `y=7.87692`, `z=-14.6256`; the exact values are `92/13=7.0769`, `-547/39=-14.0256`, so those are OCR errors).
- Entry references (`#n`) drifted in a first run because plots and `substitute` append entries; the scenarios now inline the expressions, were rerun
  whole, and every `ERR`/`!!` line was read. The ones left are the gaps listed below.
- Derive 3.14 (`just derive`) answered six points (list at the end); two further runs printed nothing (key drift) and are not used.
- Looked at: four headless plot screenshots (equations `y=x…`, `x^2+y^2=1` with a vertical `[1,y]`, the `(1+i)^t` spiral, the 13-point circle).
  All draw. The unit circle is drawn as an ellipse because the picture is 3:2 with equal x and y ranges (no equal-aspect option; the book says
  to fix this with Ticks), and `[1,y]` stops at about ±1.25 inside a ±2 view (not investigated). Not covered: GUI-only material (marker, F9/F10 zoom, Center, Ticks, windows).

## Result

Nothing in these chapters is silently wrong. Almost every exercise runs and agrees with the book; the failures are listed.

| Ch | Verdict | Items that differ or fail |
|---|---|---|
| 1 | 24 of 27 ✓ | 23 radix ✗ (no setting); 24 sines-only expansion ~; 26 table prints exact integers, `approximate 2^100` prints `12676506e23` ~ |
| 2 | ✓ | none: patterns, `check` of the power identities, 80-digit `1/7`, repeating decimals as fractions |
| 4 | ✓ | recording a guess ✗ (gap 3); `squarefree` with several variables ✗; Factor raDical of `x^4+2` stays ✗ (gap 9); factor order `(x+3)*(x+2)` ~ |
| 5 | ✓ ✗ | `sum(r^n,n,1,m)` errors ✗; `n^7` factors to the book's `k^2(k+1)^2(3k^4+6k^3-k^2-4k+2)/24` ✓ |
| 6 | ✓ | Build steps to `x = 8` ✓, symbolic 2×2 and 3×3 ✓; `A^-1.[…]` tight form ✗ (gap 7) |
| 7 | ✓ ✗ | all seven methods ✓; `iterate(f,x,x0,n)` ✗ and `iterates(f,x,x0)` without a count ✗ (the book asks for both) |
| 8 | ✓ ✗ | powers of `i`, `(1+i)^n`, slow-motion `(1+a)^n`, `re`/`im` plots ✓; `e^(i*pi/3)`, `sin(3+4i)`, `re(asin x)` stay unevaluated ✗ (`approximate` is right) |
| 9 | ✓ | all identities and unit-circle values ✓; `check sin(k deg)=cos((90-k) deg)` "could not decide" ~; `xmin: "-2pi"` rejected ~ |
| 11 | ✓ ✗ | `solve(sinx=1/2,x)` as an expression ✗ (the chapter's own flow); `cos x = x` echoes ✗ |
| 14 | ✓ ✗ | `line(g,h,i,j)` refused ✗ (decided); `1/x`, `1/sqrt(x)`, `1/x^b` to `inf` echo ✗; `x^b` on 0..1 echoes then gives `1/(b+1)` once `b` is positive, as the book says ✓; `x^n` errors |

## Gaps, ranked (Proposed)

Tags: **K** = already in the earlier notes and still open, **P** = in the plan, **N** = new here. Engine gaps first, then MCP-surface gaps.

### Engine

1. **K — `iterate(f,x,x0,n)`, `iterates(f,x,x0)` without a count, and `solve(…)` as an expression.** Derive: `ITERATES(5-6/x,x,1.8)` runs until the value repeats
   (`…,3,3`); `ITERATE(5-6/x,x,1.8,6)` is the nth term `473/115`. Chapter 7 asks for both forms and chapter 11 is built on Author `solve(sinx=1/2,x)`, Simplify, approX.
   **Closed by Phase 13 (ADR 0056, 2026-12-16):** `iterate`, count-less `iterates`, `solve(…)`, `factor(…)`, `expand(…)` and `[]` evaluate inside an expression; the replay of
   `r5-ch7.txt` and `r5-ch11.txt` runs the book's lines as typed. The exact Simplify of `iterates(5-6/x,x,1.8)` never repeats and answers the 1000-term error that asks for a count.
2. **K — improper integrals.** `1/x`, `1/sqrt(x)` to `inf` echo (Derive: `inf`, earlier notes); `1/x^2` on (0,1) echoes; `1/x^b` to `inf` echoes for `b` real and for `b` positive, and
   `declare` takes a class, not an interval (`b>1`). Finishes chapter 14's area-to-infinity family.
   **Planned in Phases 18 (divergence is `inf`/`-inf`, ADR 0060) and 19 (`declare` with an interval, ADR 0061); Derive checks 124–126.**
3. **K — `sum(r^n,n,1,m)` and `integrate x^n` die with "opaque node `Piecewise`"** (ADR 0046 loss). Derive: `SUM(r^n,n,1,m)` → `r^(m+1)/(r-1)-r/(r-1)`;
   `INT(x^n,x)` → `(x^(n+1)-1)/(n+1)`; `INT(x^n,x,0,1)` → `?`. An error is worse than an echo; the geometric sum has a closed form.
   **Closed by Phase 14 (ADR 0057, 2026-12-16):** `sum` and `integrate` answer a `piecewise(…)` for a parameter with a special case (`sum(r^n,n,1,m)`, `integrate x^n`, and every parametric
   integral that failed the same way); the logarithmic family is anchored at `x = 1`, so `lim(int(x^n,x),n,-1)` is `ln(x)`.
4. **P (P11.10, P11.6) — `digits`/radix settings and large-number printing.** `approximate 2^100` → `12676506e23`; no `digits` or `radix` in `set_setting` (chapter 1 problem 23).
5. **K — complex arguments of elementary functions** (`e^(i*pi/3)`, `sin(3+4i)`, `sin(i)`, `re(asin 2)`); only the Opportunities of chapter 8 touch it.
6. **P (P11.5) — numeric roots:** `solve cos x = x` echoes.
7. **K, incomplete fix of Phase 12b (ADR 0055 §5) — a dot after a number with no space:** `A^-1.[11,-1]`, `A^2.[1,2]` and `[[2,3],[1,1]]^-1.[11,-1]` are "malformed number";
   `A^-1 . [11,-1]`, `A^(-1).[11,-1]` and `A.[11,-1]` work. Off the book's text (it only writes `m.m`), but the new fix covers only the spaced form.
8. **N (small) —** Factor raDical leaves `x^4+2` alone; Derive: `(x^2+2^(3/4)x+√2)(x^2-2^(3/4)x+√2)` (checked). AkinoCAS splits `x^4+8` and `x^4+128` but not `x^4+2`, `x^4+32`, `x^4+512`
   (Complex for `x^4+2` was not run in Derive; the rows of the chapter 4 table are otherwise right). `squarefree` with several variables is an error.
   `check sin(k deg)=cos((90-k) deg)` is "could not decide" (Derive reduces both sides to `SIN(pi k/180)` and answers a trivial equality).
9. **K, decided — `i` and `e` as names:** `declare_function line(g,h,i,j)` (chapter 14, verbatim) is refused with a clear reason; `e` is Euler's number where the book's general 2×2 system uses it
   as a coefficient (`solve … vars=[x,y]` still works). Cosmetics (K): roots descend, `-((4x-5y)(4x+5y))`, sines-only expansion, `x + (-2.5 - 0.866*i)`, `sin(36deg)` as nested radicals.

### MCP surface

10. **K, reframed — no way to apply a command to one side or part of an entry.** The app has Select mode (`interaction.md`: commands apply to the selected subexpression), so this is an
    MCP gap, not an engine one. The book relies on it: chapter 4's "record a guess" (`7x+21z-35y=7(x+3z-5y)`, Factor Trivial on the left side only) gives
    `7*(x-5*y+3*z) = 7*(x-5*y+3*z)` here. The workaround (factor the left side as its own entry, then `append` the equation) works. A `part` argument, or `#n` followed by a path, would match the book's flow.
11. **N (small) —** `plot` `xmin`/`xmax`/`ymin`/`ymax` take numbers only (`"-2pi"` is rejected, `t_max: "2pi"` is accepted); no equal-aspect option for circles; `set_setting` has no `digits`/`radix` (item 4).

## Not gaps (checked)

- `solve x^2+1=0` with `x` declared real still gives `±i`: decided (results are not restricted to the domain, as in Derive; `interaction.md`).
- `solve sin x = 1/2` gives two roots where Derive gives three; `tan(90deg)` is `zoo`; relations stay relations (decided differences).
- `sum 1/n` 2..100 prints `4.18738`; the book's `4.18737` is probably Derive 2 truncating (not checked); its 6.48547086566 for 2..1000 differs from the true value 6.48547086055 in the last digits, which we print.
- `1/x` at 0 two-sided stays `lim(…)`; Derive prints nothing (earlier note).

## What to implement next (Proposed)

1. **Done (Phase 13):** expression forms `iterate`, count-less `iterates` (stop at a repeated value), and `solve(…)` (gap 1), used by chapters 7 and 11.
2. **Improper integrals and an interval form for `declare`** (gap 2): completes chapter 14.
3. **Turn the `Piecewise` errors into an echo, then a closed form for `sum(r^n,…)`** (gap 3): cheap, and the only hard errors in these chapters besides unsupported syntax.
4. **A `part` argument on the MCP tools** (gap 10), starting with `factor`/`approximate`/`substitute` on one side of an equation.
5. Then the planned P11.10/P11.6/P11.5 (gaps 4, 6), complex elementary functions (gap 5), and one cleanup commit for gaps 7, 8 and 11.

Leave the GUI items (zoom, marker, Ticks) for a session with a display.

## Derive 3.14 checks of this pass (to number in derive-reference.md when a test pins them)

- `SUM(r^n,n,1,m)` Simplify → `r^(m+1)/(r-1)-r/(r-1)`.
- `ITERATES(5-6/x,x,1.8)` approX → the list ends `…,3,3` (it stops at a repeated value); `ITERATE(5-6/x,x,1.8,6)` approX → `473/115`.
- `SIN(k*pi/180)=COS((90-k)*pi/180)` Simplify → `SIN(pi*k/180)=SIN(pi*k/180)`.
- `INT(x^n,x,0,1)` Simplify → `?`; `INT(x^n,x)` Simplify → `(x^(n+1)-1)/(n+1)`.
- `X^4+2` Factor raDical → `(x^2+2^(3/4)*x+SQRT(2))*(x^2-2^(3/4)*x+SQRT(2))`; `X^4+8` → `(x^2+2*2^(1/4)*x+2*SQRT(2))*(x^2-2*2^(1/4)*x+2*SQRT(2))`.
