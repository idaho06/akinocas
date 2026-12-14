# Exploring Derive, chapters 3–16 and the appendices: what `akinocas --mcp` can check (HEAD 650b61e)

Status: **Unverified** (a research note, not a decision). It extends
[exploring-derive-ch1-2-replay-2026-12-14.md](exploring-derive-ch1-2-replay-2026-12-14.md) to the rest of the book.

**Method.** The book text is the OCR (`Assembly_djvu.txt`); its keystroke boxes were extracted per chapter
(counts below) and the typed expressions were translated to MCP calls with the table of the chapter 1–2 report.
Every new call is in `exploring-derive-replay/ch3-8-probes.txt`, `ch8-14-probes.txt`,
`ch15-16-appendix-a-probes.txt` and `ch3-16-extra-probes.txt` (re-run with
`python3 -I .docs/research/exploring-derive-replay/drive.py FILE` from the repo root, after `just release`).
This is a **feasibility pass, not a full replay**: results were read as text and not compared line by line with the
book's pictures, and no plot picture was looked at (screenshots were not taken). Where the Derive answer was not
known, Derive 3.14 was run (`just derive`; checks 81–84 of [derive-reference.md](derive-reference.md) §2j).
Headless only; the windowed server was not exercised.

Result key: **✓** replayable now; **~** replayable with a workaround or a difference in form; **✗** blocked by a
missing feature; **n/a** Derive's screen, windows, cursor or files, no MCP equivalent.

## Verdict per chapter

| Ch | Title (pages) | Keystroke blocks | Checkable by MCP? | What blocks the rest |
|---|---|---|---|---|
| 1–2 | Why we like Derive; Calculating | 27 + 6 | **done** (second replay) | see that report |
| 3 | Graphs, Graphs, Graphs! (29) | 53 | **~ half**: `plot` lines, parabolas, cubics, `sinx`, `1/sin x`, `(x-1)/(x²-1)`; Solve for the crossings | scale/zoom/cross-cursor/windows (n/a); point `[2,3]`, point lists, parametric `[cos 3x,sin x]`, `[x,(x-1)²]`, plot of a `vector(…)` family (✗ P11.8); `Fit` and `chi` (✗ unknown functions); colour options (n/a) |
| 4 | Factoring (49) | 18 | **✓ almost all** | Options Precision Approximate before Factor (✗ no session precision); the book's keystrokes for editing a part (n/a) |
| 5 | Sums (59) | 26 | **✓** | none found; `F3`/`Ctrl-A` editing is n/a (pass the expression) |
| 6 | Solving Linear Equations (67) | 19 | **✓ mostly** | symbolic system `[ax+by=c, dx+ey=f]` (✗, see below); Build is replaced by relation arithmetic (~) |
| 7 | Many Ways to Solve a Quadratic (73) | 11 | **✓** | reading a crossing with the cursor (n/a) |
| 8 | Complex Numbers (79) | 21 | **✓ except the plots** (since 2026-12-14, ADR 0048) | `re`, `im`, `conj`, `phase` (also `conjugate`, `arg`) and rectangular complex quotients work; parametric plot of `[re(iⁿ),im(iⁿ)]` and the unit circle (✗ P11.8); `sqrt(i)` stays unevaluated |
| 9 | Trigonometry (87) | 14 | **~ half** | Manage Trigonometry Expand: `sin(x+30°)`, `vector(sin(nx),n,4)` (✗ P11.9); unit circle and `[cos(90°),x sin(90°)]` plots (✗ P11.8); `sin(30deg)`, `sin(-x)`, `sin(180°)=sin(π)` work |
| 10 | Graphing Trig Functions (97) | 18 | **✓ for the curves, by picture only** | the whole chapter is plots: the check is a screenshot read by a person or an image model, no text answer; Taylor (`taylor sin x`, degree 7) works; cursor reading (n/a); parametric `[x,sin x]` (✗) |
| 11 | Solving Trigonometric Equations (103) | 13 | **✓ mostly** | `solve sin x=1/2` gives two roots, Derive three (`-7π/6` too, check 82); `solve sin(x deg)=1/2` works; `abs` and declarations work; Declare Variable Real with an interval `(-inf,0)` is not accepted (`negative` is) |
| 12 | Subtleties of Derive (109) | 15 | **~ half** | inequalities `2x<12`, `-2x<12`, `kx<12` (✗, check 84); `∫xⁿdx` fails (check 83) and with it the limit n→-1; solve `sin 2x=cos 3x` after trig expand (✗ P11.9); the 3D intro (✗) |
| 13 | 3D Graphs (115) | 8 | **✗ not checkable** | 3D plots are not in v1 (ADR 0012): `plot x^2-y^2` → "cannot plot a surface", `z=…` → "cannot plot three or more variables". Only the algebra of the functions (`f(c,d):=…`) can be checked |
| 14 | Calculus (121) | 15 | **✓ mostly** | `line(g,h,i,j)`: `i` is the imaginary unit, so it cannot be a parameter (decided, N5), the error message is "distinct variable names as parameters"; the tables (`vector((√(1-x²)-0.6)/(x-0.8),x,…)` at 12 digits), left limit `-4/3`, `derivative`, `integrate`, plots of `y=sin x`, `y=x`, `y=1/x` all work |
| 15 | Using Derive to Teach Math (131) | 4 | **n/a** | prose; Transfer Load of Derive's utility files (`dif_apps.mth`) has no equivalent: no `.mth` loader and no `tangent`/`tangent_line` library |
| 16 | New Stuff (135) | 16 | **~ half** | tables of differences `vector([x,f(x),f(x+1)-f(x),…],x,5)` ✓; `m.v` ✓; `f(f(x))` plot ✓; `int(1/(x-1)^(2/3),x,0,3)` gives a complex number and there is no Manage Branch Real (✗); `int(1/x²,x,-1,1)` stays unevaluated and `approximate` reports divergence (Derive prints a wrong answer, the book's point); `?` in a list to break a curve (✗ parse error); polar plot `r=sin(5/6x)` and plot of a matrix·vector (✗) |
| A | Commands and functions (145) | – | the function list is the best checklist of missing names | see below |
| B–E | Session with Andrea, utility files, bibliography, production | – | n/a | prose |

## Findings that are new (not in the chapter 1–2 report)

Ordered by how much of the book each one unlocks. *P11.x* is the open step of the implementation plan.

1. **Plot of points, parametric curves, lists and families (✗, P11.8).** Used from Chapter 3 to 16: `[2,3]` →
   "cannot plot a point"; `[[2,3],[-1,1]]` → "cannot plot a matrix"; `[cos(3x),sin(x)]`, `[x,(x-1)^2]` →
   "parametric curves need a parameter range"; `vector(x^2-bx+1,b,-3,3,.5)` → "cannot plot vector"; `m.v` →
   "cannot plot a matrix"; `r=sin(5/6x)` → the same parametric message (polar is not planned). ADR 0012 lists
   parametric curves for v1, so this is also the biggest open v1 item.
2. **Complex-part functions `re`, `im`, `conj`, `phase`/`arg` (closed 2026-12-14, ADR 0048).** They were not built-in
   names, so in character mode `re(3+4i)` was `r*e*(3+4i)` with no error. They are built in now, with the aliases `arg` and
   `conjugate`. The silent misparse remains for every other Appendix A name that is not known (finding 9).
3. **`(3+4i)/(1-2i)` is not rationalised by Simplify (closed 2026-12-14, ADR 0048).** Derive → `-1+2*#i` (check 81); Simplify and
   Expand now give `2*i - 1`, a symbolic numerator or denominator gives its real and imaginary parts, and `abs(x+i)` gives
   `sqrt(x^2 + 1)`. `sqrt(i)` (check 87) is still unevaluated, on purpose.
4. **Inequalities (✗, no plan step).** Chapter 12 opens with them. Out of v1 on purpose (ADR 0027), so a replay of
   Chapter 12 will always stop here (check 84).
5. **`∫xⁿdx` (✗, new).** symplex returns a `Piecewise`; the adapter keeps it as an opaque node and refuses it:
   the same adapter loss as `zoo`/`nan` (ADR 0046). Derive returns one expression valid for every `n`,
   `(x^(n+1)-1)/(n+1)` (check 83), so the book's limit n→-1 → `ln x` works there. Closing it needs a decision:
   a `piecewise` head, or map the engine's answer to Derive's form.
6. **Symbolic linear systems (✗, new).** `solve [a*x+b*y=c,d*x+g*y=f]` → "expression is not polynomial in the
   given variables" with `vars=[x,y]`, and "infinitely many solutions" without `vars`. (With the book's `e` as a
   coefficient it fails differently: `e` is Euler's number, always, by decision N5. That is a deliberate
   difference, not a bug.) Numeric systems work, including the 3×3 of Chapter 6.
7. **Trig expand (✗, P11.9).** Known: `expand sin(2x)` → unchanged. Blocks `sin(x+30deg)`, `vector(sin(nx),n,4)`,
   and `sin 2x = cos 3x`.
8. **Session precision and `Options Precision Approximate` (✗, P11.10).** Chapter 4 factors `x²-7x+5` in
   approximate mode; the MCP `factor` has no such switch.
9. **Appendix A names that are not built in.** Each of these is read as a product of letters in character mode,
   so some answer wrongly instead of failing (`asec(2)` → `a/cos(2)`, `acsc(2)` → `a/sin(2)`,
   `step(2)` → `2*e*p*s*t`, `factorial(5)` → `5*c*f*l*o*r*t*a^2*i`, `trace(M)` → each cell times letters,
   `dimension([1,2,3])` → a list of garbage):
   - complex: `re`, `im`, `conj`, `phase`
   - piecewise: `step`, `chi`
   - inverse trigonometric and hyperbolic: `asec`, `acsc`, `asech`, `acsch`, `acoth` (with `atan(y,x)` taking two
     arguments)
   - discrete: `perm`, `factorial` (`5!` works)
   - vector and matrix: `dimension`, `element`, `cross`, `outer`, `identity_matrix`, `trace`, `charpoly`, and
     `row_reduce(A,B)` with two arguments
   - vector calculus: `grad`, `div`, `curl`, `laplacian`, `potential`, `jacobian`
   - statistics and finance: `average`, `rms`, `var`, `stdev`, `fit`, `normal`, `erfc`, `pval` and the other
     financial functions (statistics are outside v1, ADR 0012)
   - names spelled differently in AkinoCAS: `dif` (`diff`), `product` (`prod`)

   Names that exist but do not compute: `gcd(12,18)`, `lcm(4,6)`, `mod(17,5)` and `comb(5,2)` stay unevaluated
   under Simplify, and `approximate` says "cannot evaluate function 'gcd'" (and `'comb'`).
10. **Manage Branch Real (✗, new).** `int(1/(x-1)^(2/3),x,0,3)` → `3*2^(1/3) - 3/2 - 3*sqrt(3)*i/2`; the book fixes it
    with Manage Branch Real (the real cube root).
11. **Solution counts of `solve sin(x)=1/2`.** AkinoCAS 2, Derive 3 (check 82), as for check 13: a policy
    difference in the interval of solutions, not an error.
12. **`?` as an element** (`[y, tangent(y,x,1), ?]`) is a lexer error; ADR 0046 records it as backlog.

What does work, beyond Chapters 1–2: factor with every amount; `sum` with symbolic bounds and `inf`;
`simplify`/`solve` of relations (the Build steps); systems of 2 and 3 numeric equations; quadratic with symbolic
coefficients; `iterates`; powers of `i`; `(1+i)^n`; `sin(30deg)`; `declare` positive/negative/integer and then `abs`;
word mode for `force=mass*acceleration`; `taylor`; limits from one side; tables of values at 12 digits;
`vector` tables of differences; `m.v`; composed functions and `y=…` plots.

## Suggested order for the next replays

1. **Chapters 4, 5, 6, 7, 14** (short, algebraic, almost all ✓): one session each, same method as Chapters 1–2;
   expected outcome: the symbolic system, Options Precision and `i`-as-parameter findings above.
2. **Chapters 8, 11** after `re`/`im`/`conj`/`phase` and complex division exist; **9, 12 (second half), 16** after
   P11.9 and P11.8.
3. **Chapters 3 and 10** need screenshots read by a person or an image model: do them in one pass after P11.8, and
   look at `screenshot {"target":"plot"}` for each plot rather than expect a text answer.
4. **Chapter 13** is out of scope (3D). **Chapter 15** only as a prose check; Chapter 16's `tangent` needs the
   book's utility files, which are not in the book directory.

## What to close first, if the goal is "replicate the book"

By how much of the book each gap touches (not counted box by box): plots of points, parametric curves and lists
(P11.8) appear in every chapter from 3 to 16 and are the largest; then the complex functions and division
(Chapter 8), trig expand (Chapters 9 and 12), inequalities (Chapter 12), `∫xⁿ` (Chapter 12) and symbolic linear
systems (Chapter 6). The Appendix A names are the long tail; the silent misparse of unknown names (finding 9)
deserves its own look, because a Derive user typing `asec(2)` gets a wrong answer instead of an error.
