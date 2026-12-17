# Exploring Derive, chapters 1, 2, 4–9, 11, 14: fifth pass at HEAD `c3294a5`

Status: **Unverified** (a research note, not a decision). Date: 2026-12-17.

This is a **delta** over the four earlier passes ([walkthrough gaps](book-walkthrough-gaps.md),
[fresh replay](exploring-derive-ch1-14-fresh-replay-2026-12-15.md),
[book walkthrough](exploring-derive-ch1-14-book-walkthrough-2026-12-15.md),
[windowed replay](exploring-derive-ch1-14-windowed-replay-2026-12-14.md)). I did not read them before
starting, so most of what I found turned out to be known; this note keeps only what is still open at
HEAD, tags each item, and lists what is new.

**Method.** `acas-app --mcp` (release build of HEAD, windowed on Wayland, live mirror checked with
two `screenshot`s) driven over stdio through a small bridge. About 300 calls: every chapter
exercise with a computational core, translated as Author → `append`/typed expression, Factor →
`factor(amount)`, soLve → `solve`, Calculus → `derivative`/`integrate`/`limit`/`sum`, Manage
Substitute → `substitute`, Manage Trig Expand → `simplify(trig=expand)`, approXimate →
`approximate(digits)`, Declare → `declare*`, Options Input Word → `set_setting`, Build → arithmetic on
an equation (`(3x+5=21)-5`), graphs → `plot` + `set_view`. Derive 3.14 (`just derive`) was run on
`sin x=1/2`, `sin x=cos x`, `x²-5x+6=0`, `x²-23x+132=0`, `x²=25`, `x³-6x²+11x-6=0`,
`2cos²x+cos x-1=0`. Chapters 3, 10, 12, 13, 15, 16 and Appendix A were probed afterwards (see the last section).
Interactive-only keystrokes (marker reading, F9/F10, Center, Ticks) have no MCP equivalent.

Tags: **K** known and still open · **P** in the plan or an ADR · **D** decided difference · **N** new.

## Verdict

Every exercise of the ten chapters runs and gives Derive's value (or an equal form), including the
items the earlier notes listed as gaps and later phases closed: divergent improper integrals (`inf`),
`declare b real (1, inf)` with `1/x^b` to `inf` (`1/(b-1)`), complex arguments (`sqrt(i)`,
`re/im(sin(x+x i))`, `asin(2)`), `mod`/`gcd`, `factor 2^64-1`, `solve` as an expression, `iterates`
without a count when the sequence repeats, symbolic and dependent linear systems (`@1`), `x^105-1`,
word mode. The live window mirrored every call.

## Still open at HEAD (reproduced)

| Tag | Item | What I saw |
|---|---|---|
| P (P11.10), K | **Session `digits`/precision and radix** | **Done in Phase 24** (see the section at the end). Was: `set_setting radix` → "unknown setting"; ch1 #23 (radix) and ch4 (Precision Mixed/Approximate + Factor) could not be done. |
| D | Trig `solve` roots | Derive (checks 72, 82; confirmed again) gives 3 roots for `sin x=1/2` and `sin x=cos x`, and 5 for `2cos²x+cos x-1=0` (`pi, -pi, pi/3, -pi/3, 5pi/3`); AkinoCAS gives 2, 2 and 4 (it lacks `5pi/3`). Decided difference, but ch11's whole story is the extra root. |
| K | `solve` root order | AkinoCAS: `x=12, x=11`, `x=3, x=2`, cubic `3, 2, 1`. Derive (new data): `11, 12`; `2, 3`; `1, 2, 3` for factorable polynomials, but `x²=25` → `5, -5`, which AkinoCAS matches. A cheap rule "real roots of a polynomial ascending" would fix the first three without touching `x²=25`. |
| K | `factor` of an equation | `factor(7x+21z-35y = 7(x+3z-5y))` factors both sides; the inline workaround does not help: `simplify "factor(lhs) = rhs"` returns `7x-35y+21z = 7x-35y+21z` (the whole relation is simplified). Ch4's "record a guess" needs a part/`path` argument or work on the left side as its own entry (which works). |
| K | `solve sin(x)^3=1/8` | Real domain, but lists `asin(sqrt(3)*i/4 - 1/4)` roots. |
| K | `approximate` printing | `(x - 2.5 + (-0.8660254038*i))` for a factored quadratic. |
| K | Sines-only trig expand | `simplify sin(4x) trig=expand` has no "sines" form (`(4 sin x - 8 sin³x) cos x`). |
| D | `i` as a variable | `vector(i^2, i, 1, 5)`, `declare_function line(g,h,i,j)` refused with "reserved constant" (decided: `i` is the unit; the message is clear now). |

## New (not found in the earlier notes)

1. **`approximate iterates(cos(x), x, 0.3)` (no count) hits the 60 s limit**, while
   `approximate iterates(5-6/x, x, 1.8)` stops after 61 terms (a repeated value at 10 digits). The
   cosine iteration converges to `0.7390851332` as well, so the approximate path should stop on a
   repeat at the working precision like Derive does; it seems to nest the exact tree 1000 deep.
   `approximate iterate(cos(x), x, 0.3, 200)` also takes about 3 s.
2. **`derivative` of a relation leaks an internal error**: `derivative "x = 12"` →
   `internal engine error: cannot read request: a relation cannot be used here at bytes 5..13 at line 1
   column 66`. The other tools give the clean `a relation cannot be used here at bytes …`.
3. **The `plot` reply numbers are not entry numbers.** After 12 entries, `plot ["x","x^2","x^3"]`
   replies `curves #1, #2, #3` but the entries and the window legend are `#13, #14, #15`; a client
   that follows with `simplify #1` hits the wrong entry. (ADR 0053 gives the reply as `curves #n`.)
4. **No MCP way to clear the plot pane.** Curves of the whole session accumulate in the legend
   (the family `vector(n x, n, -4, 4, 1/4)` adds 33 legend lines) until `reset`; Derive has `Delete
   All`. `transient` covers a scratch plot only if chosen up front.
5. **The book's literal `Alt-i` (`ⅈ`, U+2148) is not the imaginary unit**: `(1+ⅈ)^2` stays as a
   variable power. Derive prints it as `#i`. Only matters for text pasted from Derive; low priority.
6. **Character mode `solve force=mass*acceleration` for `mass`** answers `No solutions found`
   (`mass` is `m*a*s*s`, not a variable). Correct in character mode, but a hint "use word input
   mode" would save the lookup (ADR 0044's misleading error is gone; this is the remaining wording).

I retracted two claims I had drafted: a 33-entry plot (one `plot` call is one entry) and a cryptic
"matrices have no symplex tree" error for the word-mode example (it came from my own earlier
`m`/`p` matrix definitions in the same session; after `reset` the answer is the one above).

## What I would implement next

1. **P11.10: session `digits` + `set_option`/`get_options`, then radix** (ch1 and ch4; the only item
   that blocks exercises rather than polishing them). Decided already; start from ADR 0044.
2. **Numeric `iterates` stop-on-repeat and `derivative`-on-relation error** (new 1, 2): small,
   bug-shaped, one commit each.
3. **Root order** for real polynomial roots (K) and the `plot` reply/`clear` ergonomics (new 3, 4).
4. Leave the trig root count (D) and `i` (D) for an owner decision; the book's chapter 11 text would
   read better with Derive's third root, but ADR 0018 chose the principal pair.

I did not add the new Derive results (ordering of `11, 12` / `1, 2, 3` / `5, -5`; five roots of
`2cos²x+cos x-1=0`) to `derive-reference.md` §2b; they need check numbers when a test pins them.

## The remaining chapters (3, 10, 12, 13, 15, 16, Appendix A), probed at HEAD

Supersedes the table of [the 2026-12-14 feasibility note](exploring-derive-ch3-16-feasibility-2026-12-14.md),
whose blockers are mostly closed. Probed through the live session (about 130 calls: plots with a
screenshot, then every Appendix A name in word mode). Chapters 3 and 10 are plots, so they were checked
by tool reply and two screenshots, not picture by picture. Tags as above.

**Now working** (listed as blocked in the old note): plots of points, lists, parametric curves,
`vector` families and `piecewise`; `1/sin x`, `(x-1)/(x²-1)`; trig expand; `solve 2x<12` → `x < 6`;
`int(x^n, x)` as a `piecewise` and its limit n→-1 → `ln(x)`; Taylor; symbolic difference tables with
`f(x):=a x²+b x+c`; `1/x²` split across 0 (`inf`); `solve(…)`/`lim(…)`/`taylor(…)` as expressions;
`mod`/`gcd`/`lcm`/`comb`, `det`, `eigenvalues`, `row_reduce`, `gamma`, `max`/`min`/`sign`.

**Missing, by how much of the book each blocks:**

| Tag | Chapter | Gap | What I saw |
|---|---|---|---|
| D (ADR 0012), P (`plotting.md`) | 13 (all) | 3D plots | `plot x^2-y^2` → "cannot plot a surface". A custom `acas-plot3d` is planned after v1. |
| N | 16 | **Polar plots** | `plot r=sin(5/6 x)` is drawn as the Cartesian curve `y=sin(5x/6)` and labelled `r = …` (screenshot): a wrong picture with no error. `plotting.md` lists polar as planned. |
| N | 15, 16 | **`tangent(y,x,x0)`** | Not built in (parse error), so "the parabola drawn from its tangents" and `[y, tangent(y,x,1), ?]` cannot be done. In the book it comes from Derive's utility files. |
| N | 16 | **`if(cond, a, b)`** | `plot if(x>0,x,0)` → parse error; `piecewise(x, x>0, 0)` plots the same curve. |
| N | 16 | **`?` as a list element** | Lexer error (ADR 0046 backlog); the book plots `[y, tangent(...), ?]` to force a non-parametric list. |
| N | 15, 16 | **`.mth` loader** | `open` takes `.acas` only; Derive's `Transfer Load` of utility files has no equivalent. |
| fixed 2026-12-17 (Phase 22) | 12, 16 | **Manage Branch Real on the MCP** | `simplify` takes `branch` (`principal`/`real`/`any`) and `log` (`auto`/`expand`/`collect`); `derivative`, `integrate`, `limit`, `sum`, `prod`, `taylor` take `branch`. Checked live: `(-8)^(1/3)` → `-2`; `int(1/(x-1)^(2/3), x, 0, 3)` → `3*2^(1/3) + 3` (6.78), as Derive 3.14 (checks 142–143). The engine and the GUI form already had the options; only the MCP plumbing was missing. `plot x^(1/3)` already drew both halves. |
| D | 11, 12 | Trig root counts | `sin(2x)=cos(3x)` → six roots (four as `atan` forms); the book gets a short list after Trig Expand. |
| D | 14 | `i` as a variable | See the table above. |

**Appendix A names.** The book's function list, tested one by one in word mode:

- *Parse but do not evaluate (silent wrong answer, the worst case):* `asec(2)` → `2*asec`, `acsc`,
  `asech`, `acsch`, `acoth`, `step(2)` → `2*step`, `trace(M)` → every cell times `trace`,
  `dimension(v)` → a list of products, `identity_matrix(3)` → `3*identity_matrix`, `fit`.
  An unknown name followed by parentheses becomes a product instead of an error.
- *Not built in (error `unexpected token ','`):* `chi`, `perm`, `element`, `cross`, `outer`,
  `charpoly`, `grad`, `div`, `curl`, `laplacian`, `potential`, `jacobian`, `vector_potential`.
- *Spelled differently or missing a form:* `dif`/`product` (we have `diff`/`prod`); two-argument
  `atan(y,x)`; antidifference `sum(u,n)`; `solve(u,x,a,b)` with an interval.
- *Outside v1 (statistics, finance):* `average`, `rms`, `var`, `stdev`, `normal`, `pmt`, `pval`,
  `fval`, `nper`; `erfc` stays unevaluated (`erf(1)` too).

**Not checkable by MCP:** cursor/marker, zoom, Ticks, the 3D Eye, windows (ch3, 10, 13).

### Next, for the remaining chapters

1. Make an unknown function name followed by parentheses an **error** instead of a product, then add
   the cheap names: `asec`/`acsc`/`asech`/`acsch`/`acoth`, `step`, `chi`, `if`, `trace`, `dimension`,
   `element`, `identity_matrix`, `cross`, `outer`, `charpoly`, `tangent`.
2. Polar plots: at least an error for `r=…`, then real support (`plotting.md`).
3. ~~Add a `branch` argument to the MCP `simplify` and calculus tools~~ — done in Phase 22 (with `log` on `simplify`).
4. 3D plots stay after v1; vector calculus (`grad`, `div`, `curl`, …) and the `.mth` loader need an
   owner decision on scope.

## After Phase 23 (2026-12-17, HEAD `2a89029`): the Appendix A silent products

[ADR 0064](../adr/0064-reserved-derive-built-ins.md). The source of the list is `DERIVE.HLP` of Derive 3.14 (checks 144–148), not the probes above. Replay `r13-reserved-builtins.txt`; the other 62 scenario files give the
same results as before the phase, apart from the lines that used a name of the list.

**Now evaluated** (were silent products or errors): `sech`, `csch`, `asec`, `acsc`, `acoth`, `asech`, `acsch`, `step`, `chi`, `if`, `perm`, `trace`, `dimension`, `element`, `identity_matrix`, `cross`, and the spellings
`dif`, `product`, `erfc` (`erfc(0)` is `1`). In character mode `step(2)` is `1` (it was `2*e*p*s*t`) and `asec(2)` is `pi/3` (it was `a·sec(2)`).

**Now an error that names the function** (`` `charpoly` is a Derive function that AkinoCAS does not implement ``): `charpoly`, `grad`, `div`, `laplacian`, `curl`, `potential`, `vector_potential`, `random`, `prime`,
`next_prime`, `mods`, `numerator`, `denominator`, `quotient`, `remainder`, `poly_gcd`, `terms`, `factors`, `variables`, `lhs`, `rhs`, `append`, `delete_element`, `insert_element`, `replace_element`,
`reverse_vector`, `select`, `approx`. A reserved name is also refused as a variable or a definition target, and in character mode it takes part in the longest match (`curlx` is `curl` then `x`).

**Still a silent product** (out of scope by the owner's decision): statistics (`average rms var stdev fit normal`), finance (`pval fval pmt nper rate`), the Boolean operators and the utility-file functions
(`tangent`, `outer`, `jacobian`). `average([1,2,3])` is `[e^2*a^2*g*r*v, …]` in character mode.

**Differences from Derive:** `asec(x)` prints `acos(1/x)` (Derive `pi/2-asin(1/x)`); `acoth(2)`, `asech(1/2)`, `acsch(1)` print `atanh(1/2)`, `acosh(2)`, `asinh(1)` where Derive gives `ln(3)/2` (the engine does not fold
`atanh(1/2)`); `step(0)` is `1/2` (Derive leaves it undefined); `if` of an undecidable condition prints as the `piecewise` it is.

**Still open from the list above:** polar plots, `tangent`, `?` as a list element, the `.mth` loader, 3D plots, trig root counts and order, the numeric `iterates` stop on repeat.

## After Phase 24 (2026-12-17): session precision and radix

[ADR 0065](../adr/0065-session-precision-and-radix.md); Derive checks 149–154; replay `r14-precision-radix.txt`.

**Now possible:** the session `digits` (`Options Precision 33`, `80`, `12`, back to the default) in the window (Session ▸ Precision…) and over MCP (`set_setting digits`); the precision modes Exact, Mixed and Approximate for Simplify, Expand, Factor and Solve (ch4: Factor of `x^2-5x+7` with Approximate gives
`(x - 2.5 + 0.866025*i)*(x - 2.5 - 0.866025*i)`); the output base 2–36 (ch1 #23: `32` is `100000`, `x^4-1` factors as `(x + 1)*(x - 1)*(x^10 + 1)`, `1/3` approximated is `0.0101010`) in the window, in Copy as LaTeX/MathML, in the LaTeX export and as a `base N:` line in every MCP reply; the input base (`0ff` is 255 in hex, `10.8` is 16.5).

**Differences from Derive:** a precision mode rounds where Derive truncates (`sin(1)` is `0.841471`, Derive `0.841470`) and works on AkinoCAS's exact result, so a sum is shown as AkinoCAS factors it (`x*(x + 4.24264)/3`, Derive `0.333333*x^2+1.41421*x` in Approximate); `step`-style hangs of Derive aside, Factor under Mixed is unverified;
settings are not worksheet entries (Derive inserts `OutputBase := Binary`); an old entry is shown in the current base, Derive keeps the base an entry was shown in; no `Notation` (scientific/engineering) setting.

**Still open:** polar plots, `tangent`, `?` as a list element, the `.mth` loader, 3D plots, trig root counts and order, `derivative` on a relation.
