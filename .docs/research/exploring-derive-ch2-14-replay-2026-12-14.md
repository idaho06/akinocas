# Exploring Derive, chapters 2, 4–9, 11 and 14: replay through `akinocas --mcp` (HEAD c94ca68)

Status: **Unverified** (a research note, not a decision). It turns the feasibility pass in
[exploring-derive-ch3-16-feasibility-2026-12-14.md](exploring-derive-ch3-16-feasibility-2026-12-14.md) into a replay of
the exercises of chapters 2, 4, 5, 6, 7, 8, 9, 11 and 14, with the book's answers compared one by one.

**Method.** The `akinocas` MCP tools were not mounted in the Claude session, so the debug build
(`target/debug/acas-app --mcp --headless`) was driven over stdio JSON-RPC (`initialize` instructions and `acas://syntax`
read first). The book text is the OCR (`Assembly_djvu.txt`); the keystrokes were translated with the table of the chapter
1–2 report. The scenarios are `exploring-derive-replay/r2-*.txt` (run with `drive.py FILE` from the repo root; entry
numbers `#n` in them depend on the session state, so the few that fail with "no entry" are the scenario's own drift, not
findings). **Headless only; one plot picture was looked at**, the other plot checks are "succeeds / fails with this
message". Where the Derive answer was unclear, Derive 3.14 was run with `just derive` (results in the last section).
Chapters 3, 10, 12, 13, 15 and 16 were not replayed here.

Result key: ✓ same answer as the book; ~ same value, different form; ✗ blocked.

## Verdict per chapter

| Ch | Verdict | Notes |
|---|---|---|
| 2 Calculating | ✓ | mental-arithmetic checks, `38*42=`, pattern checks, 80-digit `1/7`, `37/99`; the 2x−1 family plots. `Options Precision` has no session equivalent (the `digits` argument per call) ~ |
| 4 Factoring | ✓ ~ | every exercise factors; factor order and the radical form differ in places; Precision Approximate + Factor Radical (numeric factors) ✗; `x^105−1` shows the coefficient −2 ✓ |
| 5 Sums | ✓ | all five "opportunities", the harmonic sums (6.48547 ✓; the book's 12-digit `…566` is old rounding, the exact value is `…055`), symbolic `n`, `n^7`, Factor of the result (printed `(k+1)^2*(…)*(k^2/24)` ~) |
| 6 Linear equations | ✓ ✗ | the three methods ✓ (Substitute, Build as relation arithmetic, Solve); numeric 2×2 and 3×3 ✓; **symbolic 2×2 ✗, dependent system ✗, the check of the general solution ✗** |
| 7 Quadratic, seven ways | ✓ | `iterates` ✓ (the 3.03932 of the book is the 8th term from 35); quadratic formula and substitution ✓; `iterate` (nth term) ✗, `iterates` without a count ✗, plots of the two hyperbolas ✓ |
| 8 Complex numbers | ✓ ✗ | powers of `i`, `(1+i)^n`, `re`/`im`, `asin(2)` ✓; **every plot ✗** (parametric, `re`/`im`/`abs` in `plot`) |
| 9 Trigonometry | ✓ ✗ | `sin(30deg)` table, identities, `check` of the "true or false" list ✓; **Trigonometry Expand ✗**; `sin(x+pi)` not reduced ~; unit-circle plots ✗ |
| 11 Trig equations | ✓ ✗ | `solve` and `sin(x deg)` ✓ (two roots, Derive three: check 82); `solve(sin x=1/2,x)` typed as an expression ✗; the `[x,sin x]` plots ✗ |
| 14 Calculus | ✓ ✗ | tangent function, slope tables at 12 digits, left limit −4/3, derivative, all areas ✓; `line(g,h,i,j)` (decided: `i` is the imaginary unit); **improper integrals that diverge ✗**; `x^b` with `b` declared only as "positive" ✓, `1/x^b` with `b>1` ✗ |

## Update (2026-12-14, after ADR 0049)

Gap 1 below is closed over MCP (and in the GUI, pending the owner's live check): the plots of chapters 8, 9 and 11 draw as
typed — `[re(i^n),im(i^n)]` over `t_min 0`, `t_max 4`; the unit circle as 13 dots (`points` 13); `[x,sin(x)]` and `[x,1/2]`;
`re(asin(x))`/`im(asin(x))` with the book's flat parts and opposite signs; `vector(…)` families; `[[2,3],[-1,1]]`. The
pictures were read as PNG from `screenshot plot`. Gaps 2–11 are unchanged.

## Update (2026-12-14, after ADR 0050)

Gaps 2 and 3 below are closed too: quotients cancel over all variables and symbolic, parametric and dependent linear systems solve
(`@1`, `@2`, … for the free unknowns). See the windowed replay note for the answers. Gaps 4–11 are unchanged.

## Gaps (by how much of the book each blocks)

1. **Plot: parametric curves, points, and `re`/`im`/`abs` of complex expressions (P11.8, known).** `plot ["[cos(t),sin(t)]"]`,
   `[re(i^n),im(i^n)]`, `[x,sin(x)]`, `[cos(x deg),sin(x deg)]` → "parametric curves need a parameter range"; `[2,3]` →
   "cannot plot a point"; `vector([cos(n deg),sin(n deg)],n,0,360,30)` → "cannot plot vector"; `re(x+i)`,
   `re(asin(x))`, `im(sin(x+x*i))` → "cannot plot re"; `abs(x+i)` → "cannot plot i". Blocks the plots of chapters 8, 9, 11
   (and 3, 10, 16).
2. **Rational simplification with symbolic denominators (new).** `simplify (a*c*g-b*c*d)/(a*g-b*d)` splits into two
   fractions; Derive gives `c`. `factor c*(a*g-b*d)/(a*g-b*d)` stays as it is. Derive checks the book's general 2×2
   solution as `[c=c,f=f]`; AkinoCAS leaves `[a*c*g/(a*g-b*d) - b*c*d/(a*g-b*d) = c, …]`. (`a/(x+1)+b/(x+1)` and
   `(x^2-1)/(x-1)` do work.)
3. **Symbolic linear systems (new).** `solve [a*x+b*y=c,d*x+g*y=f]` → "expression is not polynomial in the given
   variables"; Derive → `[x=(c*e-b*f)/(a*e-b*d),y=(a*f-c*d)/(a*e-b*d)]`. Dependent `[x+y=27,2x+2y=54]` → error "infinitely many
   solutions"; Derive → `[x=@1,y=27-@1]`; `3x+1=3x+1` → error; Derive → `x=@1`. (`e` is Euler's number here, decision N5, so
   the book's coefficient `e` needs another letter.)
4. **Trigonometry Expand (P11.9, known).** `expand sin(x+30deg)`, `sin(x+y)`, `sin(2x)`, `vector(sin(n*x),n,4)` unchanged.
   Simplify misses `sin(x+pi)` → `-sin(x)` (Derive does it; `cos(x+2pi)` works) and prints `cot x` as `1/tan(x)`
   (Derive keeps `COT(x)` and turns `COS(x)/SIN(x)` into `COT(x)`).
5. **Session precision (P11.10, known).** No `digits` setting. Also `approximate` does not fold numbers next to a
   variable: `x + 2.692582404 - 3.5`, `x + (-2.5 - 0.8660254038*i)`; Derive prints `x-0.807…`.
6. **Divergent improper integrals (new).** `integrate 1/x` from 1 to `inf` and `1/sqrt(x)` stay `int(…)`; Derive → `inf`.
7. **`declare` takes only a class (new).** `positive`, `real`, …; no interval, so "b real and bigger than 1" cannot be
   stated and `1/x^b` from 1 to `inf` stays unevaluated. `∫x^b dx`, `Σr^n` (to `m`) and `∫x^n dx` hit the opaque
   `Piecewise` node (ADR 0046 adapter loss).
8. **Names of Derive's function list (new for `iterate` and `solve(…)`).** `iterate(f,x,x0,n)` → "unexpected token";
   `iterates(f,x,x0)` → "iterates cannot take 3 argument(s)"; `solve(sin x=1/2,x)` as an expression → "unexpected token"
   (character mode reads the letters as a product and fails at the comma; the message does not name the cause).
9. **MCP argument hygiene (new).** `factor` with `amount:"bogus"` or `"approximate"` falls back silently to the default;
   `solve` ignores an unknown `interval` argument.
10. **Forms that differ (cosmetic).** Factor order `(x+7)*(x+5)` vs Derive `(x+5)*(x+7)` (and `x^2-12x+35` gives the
    ascending order, so the rule is inconsistent); `(k+1)^2*(…)*(k^2/24)` vs `k^2*(k+1)^2*(…)/24`; `-(8*i)`,
    `-(sqrt(3)/2)`, `-(x/sqrt(1-x^2))` vs `-8*i`, `-sqrt(3)/2`, `-x/sqrt(1-x^2)`; `- -5` unparenthesised; `ln(1/2)` vs
    `-LN(2)`; `sin(i)` unevaluated vs `#i*(#e/2-#e^-1/2)`; `check` rejects a list of relations; `2*i - 2` vs `-2+2#i`
    (accepted by the owner for chapter 1).
11. **Decided differences.** two roots of `sin x=1/2`, `cos(x deg)=1/2` → `60, -60` (Derive `60, 300`); `i` cannot be a
    function parameter; `tan(90deg)` → `zoo` (Derive `±inf`).

## Derive 3.14 checks of this replay (`just derive`; to be numbered in derive-reference.md §2j when a test pins them)

- `SOLVE([a*x+b*y=c,d*x+e*y=f])` → `[x=(c*e-b*f)/(a*e-b*d),y=(a*f-c*d)/(a*e-b*d)]`.
- `SOLVE([x+y=27,2*x+2*y=54])` → `[x=@1,y=27-@1]`; `SOLVE(3*x+1=3*x+1)` → `x=@1`.
- Simplify of the substituted general solution → `[c=c,f=f]`; Simplify of `a*c*g/(a*g-b*d)-b*c*d/(a*g-b*d)` → `c`.
- Factor Rational: `x^2+12*x+35` → `(x+5)*(x+7)`; `x^2+21*x+20` → `(x+1)*(x+20)`; `9*x^2+10*x+1` → `(x+1)*(9*x+1)`;
  `x^2-12*x+35` → `(x-5)*(x-7)`; `k^2*(k+1)^2*(3*k^4+6*k^3-k^2-4*k+2)/24` is returned as typed.
- Simplify: `SIN(x+pi)` → `-SIN(x)`; `COT(x)` → `COT(x)`; `COS(x)/SIN(x)` → `COT(x)`; `SEC(x)` → `1/COS(x)`;
  `SIN(3)<SIN(2)` unchanged; `TAN(90 deg)` → `"+-"inf`; `SIN(#i)` → `#i*(#e/2-#e^(-1)/2)`; `LN(1/2)` → `-LN(2)`;
  `INT(1/x,x,1,inf)` and `INT(1/SQRT(x),x,1,inf)` → `inf`; `SUM(x^n,n,0,inf)` → `?`.
- Not run: the factor of `25*y^2-16*x^2` (the run printed nothing).
