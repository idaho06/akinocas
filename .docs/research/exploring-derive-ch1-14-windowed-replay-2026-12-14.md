# Exploring Derive, chapters 1, 2, 4–9, 11 and 14: windowed replay through `akinocas --mcp` (HEAD e64b222)

Status: **Unverified** (a research note, not a decision). It repeats
[exploring-derive-ch2-14-replay-2026-12-14.md](exploring-derive-ch2-14-replay-2026-12-14.md) and
[exploring-derive-ch1-2-replay-2026-12-14.md](exploring-derive-ch1-2-replay-2026-12-14.md) on the build that closes the plot
gap (ADR 0049), this time with the **windowed** server, to see what changed and what only a window shows.

**Method.** `target/debug/acas-app --mcp` (windowed, no `--headless`) was driven over stdio JSON-RPC; the `akinocas` MCP
tools are not mounted in the Claude session. Every scenario file of the earlier replays (`exploring-derive-replay/ch1a…e`,
`ch2`, `r2-ch2a…r2-misc`: 36 files, about 1 900 calls) was run after a `reset` and ended with
`screenshot {"target":"window"}` (the real window as PNG; headless only has `plot`). Seven window pictures and the
`reset`-per-file outputs were read. **No new exercises were written**: the book's exercises are those of the earlier
replays, so this note measures change, not new coverage. Derive 3.14 was run with `just derive` for the three
results marked "Derive:".

Result key: ✓ same answer as the book; ~ same value, different form; ✗ blocked.

## What changed since the earlier replays

| Item | Earlier | Now |
|---|---|---|
| Plot: parametric `[cos(t),sin(t)]`, `[x,sin(x)]`, `[re(i^n),im(i^n)]` | ✗ "parametric curves need a parameter range" | ✓ drawn (window: the unit circle in green, the spiral, `[x,sin x]` over `y=1/2`) |
| Plot: point `[2,3]`, 13-dot unit circle (`points`), lists, `vector(…)` families (33 lines of `n x`, `vector([(cos t)^n,(sin t)^n],n,5)`) | ✗ | ✓ |
| Plot: `re`/`im`/`abs` of complex expressions, `re(asin(x))`, `im(sin(x+x*i))` | ✗ "cannot plot re / i" | ✓ |
| Chapter 1 P7d, the trig table `vector([sin,cos,tan,cot of n*30deg],n,0,6)` | ✗ aborted at the poles | ✓ 7 rows, `zoo` at the poles; the window shows `±∞` in the matrix |

Everything else is as in the earlier notes: gaps 2–11 of the 2026-12-14 replay are **unchanged** (rerun, same outputs).

## Update (2026-12-14, after ADR 0050)

Gaps 2 and 3 below are closed (plan P11.14, P11.15): a windowed replay of the same 36 scenarios changed only where the gaps were.
`solve [a x+b y=c, d x+h y=f]` (vars x, y) answers `[x = (c*h - b*f)/(a*h - b*d), y = (a*f - c*d)/(a*h - b*d)]`;
`[2x+y=k, x-y=1]` answers `[x = (k+1)/3, y = (k-2)/3]`; the dependent system answers `[x = @1, y = 27 - @1]`, two free unknowns
`[x = @1, y = @2, z = -@1 - @2 + 1]`, `3x+1=3x+1` answers `x = @1`; the substituted general solution simplifies to `[c = c, f = f]`;
`simplify (a*c*g-b*c*d)/(a*g-b*d)` is `c`, `(x^2-y^2)/(x-y)` is `x + y`, `factor 4*(3x+2)/(4*(2x+1))` is `(3*x+2)/(2*x+1)` and the
iterates of `1 + 1/x` come out in lowest terms; `1/x+1/y` stays. A system with more names than equations and no `vars` answers an error
that names the cause. Gaps 4–13 are unchanged.

## Verdict per chapter (this run)

| Ch | Verdict | Notes |
|---|---|---|
| 1 Why we like Derive | ✓ ~ | 27 sample problems: all answer as the book; 7d and 7e now work; trig `expand` (P24) ✗ unchanged; `Options Precision 33` ~ (the `digits` argument) |
| 2 Calculating | ✓ | patterns, `check`, 80-digit `1/7`, the `2x−1` family plot |
| 4 Factoring | ✓ ~ | all exercises; `factor` order and form in places; Precision Approximate + Radical ✗ |
| 5 Sums | ✓ | symbolic `n^7` ✓ (Factor of the result ~); `r^n` to `m` ✗ (opaque `Piecewise`) |
| 6 Linear equations | ✓ ✗ | numeric systems ✓; **every symbolic or dependent system ✗** |
| 7 Quadratic, seven ways | ✓ | `iterates` ✓; `iterate`, `iterates` without a count ✗ |
| 8 Complex numbers | ✓ | **plots now ✓**; `sin(i)` stays `sin(i)` (Derive `#i*(#e/2−#e^−1/2)`) ~ |
| 9 Trigonometry | ✓ ✗ | `sin(x+180deg)` → `sin(x + pi)` (not `−sin(x)`) ~; **Trigonometry Expand ✗** |
| 11 Trig equations | ✓ ~ | graphical method ✓ (`[x,sin x]` with `[x,1/2]`); `solve(…)` as an expression ✗ |
| 14 Calculus | ✓ ✗ | tangent function, tables, limits, areas ✓; divergent improper integrals ✗; `declare` has no interval ✗ |

## Gaps, ranked by how much of the book each blocks

Gap numbers keep the numbering of the 2026-12-14 replay.

1. ~~Plots~~ **closed** (ADR 0049).
2. **Rational simplification with symbolic denominators (open).** `simplify (a*c*g-b*c*d)/(a*g-b*d)` splits into two
   fractions (Derive: `c`); `factor c*(a*g-b*d)/(a*g-b*d)` is unchanged. **Wider than noted:** `factor` also leaves a
   numeric factor uncancelled in a quotient: `factor iterates(1+1/x,x,1+1/x,5)` gives `4*(3*x + 2)/(4*(2*x + 1))`,
   `9*(5*x + 3)/(9*(3*x + 2))`. `factor sum(n^2,n,1,k)` and `expand sum(n^7,n,1,k)` leave the sum while `simplify` and
   `sum` evaluate it.
3. **Symbolic and dependent linear systems (open).** `solve [a x+b y=c, d x+g y=f]` fails; **one symbolic parameter is
   enough to fail**: `[2x+y=k, x-y=1]` → "expression is not polynomial in the given variables". Without `vars` the same
   systems answer "infinitely many solutions (ideal is positive-dimensional…)", which is misleading. Dependent
   `[x+y=27,2x+2y=54]` and `3x+1=3x+1` are errors (Derive: `[x=@1,y=27-@1]`, `x=@1`). Blocks the whole second half of
   chapter 6 and the general-solution check.
4. **Trig Expand (P11.9) (closed 2026-12-15, ADR 0051)**, plus `sin(x+pi)` → `-sin(x)` and `cot`.
5. **Session precision `digits` (P11.10) (open)**; `approximate` does not fold numbers next to a variable
   (`x + 2.692582404 - 3.5`).
6. **Divergent improper integrals (open):** `∫1/x` from 1 to `inf` stays `int(…)` (Derive `inf`).
7. **`declare` takes a class only (open):** `b>1` and `(1,inf)` are refused ("unknown domain"); `∫x^b`, `Σr^n` hit the
   opaque `Piecewise` node.
8. **Names (open):** `iterate(f,x,x0,n)`, `iterates(f,x,x0)` (no count), `solve(…)` as a function.
9. **Argument hygiene (open):** `factor` with `amount:"bogus"` falls back silently.
10. **Cosmetic forms (open):** factor order; `-(8*i)`; `-((4*x - 5*y)*(4*x + 5*y))` for `25y^2-16x^2` (the
    Derive form was not run); `ln(1/2)`; `check` refuses a list of relations.
11. **Decided differences:** relations stay relations (`38*42=1596` → `1596 = 1596`, ADR 0018); two roots of `sin x=1/2`;
    `i` is not a parameter name; `tan(90deg)` → `zoo`.
12. **New, small. Closed forms outside the real range (open).** Derive: `SOLVE(SIN(x)=2)` →
    `x=pi/2+#i*(2*LN(SQRT(3)+1)-LN(2))` and two more; `SOLVE(SIN(x)^3=1/8)` → `pi/6`, `5*pi/6`, `-7*pi/6` and three
    complex `ATAN…+#i*LN…` roots. AkinoCAS: `asin(2)` and `pi - asin(2)` unevaluated; for the cube `pi/6`, `5*pi/6` (no `-7*pi/6`)
    and four unevaluated `asin(…i…)` forms.
13. **New, windowed only: GUI details (open).**
    - **Plot legend labels.** A call of a defined function is shown **expanded**: `line(0.8,0.6,0,1)` appears as
      `(0.6 - 1)/(0.8 - 0)*x + 0.6 - (0.6 - 1)/(0.8 - 0)*0.8` (the entries pane shows the call). A point set made by
      `vector([cos(n deg),sin(n deg)],n,0,360,30)` shows the **whole expanded list** as one label, which runs out of the
      pane on the left. The 33-line family overflows the pane at the bottom. Every member of a family carries the **same
      `#n`** (the one entry).
    - **First screenshot after a scroll.** The first capture after a command that adds a tall entry (a fraction) shows
      the pane before it scrolled: the last entry is cut at the bottom edge; a second capture is right. Probably a
      capture-timing artefact of `screenshot`, not a user-visible fault (one frame); worth a one-line check.
    - **Selection box.** The highlight box of a tall fraction cuts 1–2 px of the radical bar and the numerator at the
      right and top edges.

## What to do next (recommendation)

1. **Gaps 2 and 3 together, one phase.** Chapter 6 is blocked after its first half, and the check of the general
   solution needs the cancellation of gap 2. First the rational simplification (cancel common factors of a quotient,
   numeric ones included; `factor` as well), then `solve` of linear systems with symbolic coefficients and parameters,
   then the dependent systems with `@n` arbitrary constants (Derive's own form).
2. **Trig Expand (gap 4)**: chapters 1, 9 and 11 stop here; P11.9 already describes it.
3. **Session `digits` (gap 5)**, then **divergent integrals and `declare` intervals (6, 7)**.
4. **Legend labels (13)** is cheap and visible: show the typed source (elided to the pane width), not the expansion.

## Derive 3.14 checks of this run (to be numbered in derive-reference.md §2j when a test pins them)

- `SOLVE(SIN(x)=2)` (`l 1 enter`) → three entries, the first `x=pi/2+#i*(2*LN(SQRT(3)+1)-LN(2))`, then
  `x=pi/2+#i*(LN(2)-2*LN(SQRT(3)+1))` and `x=-3*pi/2+#i*(2*LN(SQRT(3)+1)-LN(2))`.
- `SOLVE(SIN(x)^3=1/8)` (`l 1 enter`) → `x=pi/6`, `x=5*pi/6`, `x=-7*pi/6`, then three complex roots
  `x=ATAN(SQRT(2*SQRT(21)/3-3))±pi+#i*(…)`.
- `SOLVE(a*x+b*y=c,x)` as a function form, Simplify → `[x=(c-b*y)/a]` (a vector, as the book's function form).

## Update (after ADR 0051)

Gap 4 is closed. The MCP `simplify` tool takes `trig` (`auto`, `expand`, `collect`); Expand runs to a fixed point (`sin(x-y)`, `sin(x+pi/6)`,
`sin(2*x+y)`, `tan(x+y)`, `cot(x+y)`, multiples up to 20 and lists/relations part by part), and `sin(x+pi)`, `cos(x+pi)`, `sin(x+180deg)` reduce
without any option. The written forms are equal functions, not Derive's text (check 98; owner's decision). Scenarios `ch1e.txt` and
`ch8-14-probes.txt` now call `simplify … trig: expand`; `r3-trig.txt` replays the identities. Still open from the list above: gaps 5–13.
