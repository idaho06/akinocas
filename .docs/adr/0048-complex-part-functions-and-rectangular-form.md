# ADR 0048 — Complex-part functions `re`, `im`, `conj`, `phase` and the rectangular form of complex quotients

- **Status:** Decided (the owner approved the plan on 2026-12-14 and chose the aliases `arg` and `conjugate`; drafted
  by Claude).
- **Date:** 2026-12-14

## Context

*Exploring Derive* chapter 8 takes real and imaginary parts, divides complex numbers and plots `[re(i^n), im(i^n)]`.
AkinoCAS has neither the functions nor the division:

- `re`, `im`, `conj`, `phase` are not built-in names, so in character mode `re(3+4i)` is `r·e·(3+4i)` and no error is
  raised (`simplify [re(i^n), im(i^n)]` gives `[e*r*i^n, m*i^(n + 1)]`).
- `simplify (3+4i)/(1-2i)` and `1/(1+i)` are returned as typed, `(1+i)(3-i)/(2+i)` becomes
  `2*i/(2 + i) + 4/(2 + i)`, `abs(x+i)` stays. `approximate` gives `-1 + 2*i`, and positive integer powers of a
  numeric complex base are already evaluated by the adapter.

Derive 3.14 (checks 81 and 85–87 of [research/derive-reference.md](../research/derive-reference.md) §2j; variables are
real unless declared otherwise): `RE(3+4#i)` → `3`, `IM` → `4`, `CONJ(3+4#i)` → `3-4*#i`, `PHASE(1+#i)` → `pi/4`,
`PHASE(-1)` → `pi`, `RE(x)` → `x`, `RE(x+#i*y)` → `x`, `CONJ(x+#i*y)` → `x-#i*y`, `ABS(x+#i)` → `SQRT(x^2+1)`,
`RE(#i^n)` → `COS(pi*n/2)`; `(3+4#i)/(1-2#i)` → `-1+2*#i`, `(x+#i)/(1-2#i)` → `x/5-2/5+#i*(2*x/5+1/5)`,
`1/(1+#i)` → `1/2-#i/2`: a quotient comes out in rectangular form, each part simplified.

The symplex engine already does the mathematics: `re`, `im`, `conjugate` and `arg` of an expression whose variables are
declared real, `as_real_imag()` (the two parts of a quotient: `(x+i)/(1-2i)` gives `x/5 - 2/5` and `2x/5 + 1/5`) and
`is_real_valued()`. Its serializable tree has the nodes `Re`, `Im`, `Conjugate` and `Arg`, which the adapter writes as
the unknown calls `Re`, `Im`, `Conjugate`, `Arg` and reads back as plain `Apply` nodes. Nothing needs to change in
symplex.

## Decision

1. **Four built-in one-argument functions:** `re`, `im`, `conj`, `phase` (Derive's names), with the accepted aliases
   `arg` for `phase` and `conjugate` for `conj`. Aliases are normalized in the parser, as the constant aliases of
   [ADR 0046](0046-undefined-and-infinite-values.md) are: the AST, the canonical text and every reply hold only the
   canonical name. The six names are reserved (they cannot be defined, declared or used as parameters) and are known
   names in character mode, so `conjugate` is not `c·o·n·j·…`.
2. **Mapping.** The adapter maps the four canonical names to the symplex nodes `Re`, `Im`, `Conjugate` and `Arg` in both
   directions; simplify, approximate, check, derivative and integrate then work through the existing paths.
3. **Rectangular form.** One pass in the adapter, run by Simplify and Expand before symplex's own simplification, rewrites:
   - a quotient, or a negative integer power, whose denominator (base) contains `i` and is not provably real, to
     `re + im·i` with each part simplified;
   - `abs(a)` where `a` contains `i` and is not provably real, to `sqrt(re² + im²)` simplified.

   Parts come from symplex's `as_real_imag()` on the node converted without the degree-to-radian scaling of trig
   arguments (so nothing is scaled twice). If a part still contains `re`, `im` or `conj` (a variable that is not real,
   in the complex domain) the node is left alone, except a quotient with a numeric denominator: it becomes the
   expanded numerator times the conjugate of the denominator, over the real `|d|²`, so no complex denominator remains.
   Factor, Solve and Approximate do not run the pass. Expressions without `i` are untouched.
4. **Display.** LaTeX `\operatorname{Re}`, `\operatorname{Im}`, `\overline{z}` for `conj`, `\arg` for `phase`; MathML
   likewise. Canonical text stays `re(z)`, `im(z)`, `conj(z)`, `phase(z)`.
5. **Plot.** The f64 plot evaluator refuses the four functions by name (`cannot plot re`): a curve is real-valued. A curve such as
   `[re(i^n), im(i^n)]` plots once simplified to `cos` and `sin`.
   Superseded by [ADR 0049](0049-plot-points-lists-and-complex-values.md) §6: the evaluator now evaluates `re`, `im`, `conj`,
   `phase` and `abs` of a complex expression in complex f64; a curve stays real.
6. **Costs, as in Derive.** A word-mode variable named `phase`, `arg`, `conj`, `conjugate`, `re` or `im` stops working;
   in character mode the products `r·e` and `i·m` typed as `re` and `im` are now function names that need an argument
   (`r*e`, `i*m` and `r e` still work).

## Out of scope

- `sqrt(i)` and other principal roots of complex numbers: Derive gives `sqrt(2)/2 + sqrt(2)*i/2` (check 87), AkinoCAS
  leaves `sqrt(i)`.
- Plotting complex-valued functions (`re(asin(x))` beyond ±1): done by ADR 0049.
- `phase` in the session's angle unit: it answers in radians in degree mode, like the inverse trigonometric functions
  (see [ADR 0047](0047-angle-unit-constants.md), out of scope).
- The remaining Appendix A names of the book (see the feasibility note).

## Tests

`acas-expr`: parsing in both input modes, aliases, reserved names, argument counts, canonical round trip, LaTeX and
MathML. `acas-symplex`: the mapping both ways, exact and numeric results, `check`; the rectangular pass (numeric and
symbolic quotients, negative powers, `abs`, the complex-domain fallback, degree mode, `expand`, a matrix entry, real
quotients unchanged). `acas-plot`: the refusal. `acas-app`: the chapter 8 problems.
