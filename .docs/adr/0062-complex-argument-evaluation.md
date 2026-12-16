# ADR 0062 — Simplify evaluates functions of a complex constant: one post-pass that splits them into `re + im*i`

- **Status:** **Decided** for the spelling (owner, 2026-12-16: hyperbolic parts as `cosh`/`sinh`, not Derive's exponentials) and the scope (the core functions plus `asin`/`acos`); the rules below are implemented in Phase 20 (2026-12-16) and **Proposed** until the owner's window check.
- **Date:** 2026-12-16
- **Source:** [research/book-walkthrough-gaps.md](../research/book-walkthrough-gaps.md) gap 5 (complex-argument evaluation); derive-reference checks 127–135.

## Context

`simplify sin(3+4i)` and `simplify re(asin(2))` echo their input, while `approximate` evaluates them and `re(sin(3+4i))` already gives `sin(3)*cosh(4)`. Derive splits a function of a complex constant into a real and an imaginary part
(`SIN(3+4#i)` → `(#e^4/2+#e^(-4)/2)*SIN(3)+#i*(#e^4/2-#e^(-4)/2)*COS(3)`), and the book plots `re(asin x)` and `im(asin x)`.

What the engine can do (symplex 0.60.1, `Ex::as_real_imag`): it splits `exp`, `sin`, `cos`, `tan`, `sinh`, `cosh`, `tanh`, `ln`, integer powers, the principal square root of an exact complex number, a complex base with a real exponent and a positive
real base with a complex exponent. It leaves `asin`, `acos`, `atan`, a complex base with a complex exponent (`i^i`) and any symbol not known real opaque. `sin(3+4i)^2 + cos(3+4i)^2` already simplifies to `1`, so splitting before symplex's own
simplification would make that worse.

Derive writes every hyperbolic function as exponentials (`SINH(x)` → `#e^x/2-#e^(-x)/2`, `COSH(4)` → `#e^4/2+#e^(-4)/2`), also outside complex results (derive-reference check 134). AkinoCAS keeps `sinh` and `cosh`.

## Decision

1. **One post-pass.** After `simplify_one` (`crates/acas-symplex/src/ops/simplify.rs`) has converted the simplified value back, a new module `ops/complex_args.rs` walks the result bottom-up and rewrites each target node as `re + im*i`, reusing
   the helpers of `ops/complex.rs` (`real_imag_parts`, `rectangular_sum`, `has_part_call`). When it changed something the result is simplified once more. The rewritten nodes have real arguments, so the pass cannot trigger itself. The pass sees the
   expression in radians, so the Angle setting needs no handling. Branch does not matter (derive-reference check 134).
2. **Targets.**
   - `sin`, `cos`, `tan`, `sinh`, `cosh`, `tanh` of an argument that contains `i` and is provably not real, when neither part holds a `re`/`im` call. Variables are real unless declared otherwise, so `sin(x+i*y)` splits; a variable declared Complex keeps the call.
   - `exp(a+b*i)` only when neither part holds a `sin` or `cos` call: `exp(i*pi/3)` → `1/2 + sqrt(3)*i/2`, while `exp(1+i)` stays as typed (derive-reference check 128).
   - `ln` of a constant that is not real or is negative: `ln(1+i)` → `ln(2)/2 + pi*i/4`, `ln(-2)` → `ln(2) + pi*i`. An opaque `arg(...)` or `Atan2(...)` in the result refuses the rewrite.
   - A power of constants with a non-real base and a non-integer exponent: a real exponent goes to the engine's split (`sqrt(i)`, `(3+4i)^(1/2)` → `2 + i`); a non-real exponent is rewritten as `exp(w*ln(z))` and split (`i^i` → `e^(-pi/2)`). A real base with a non-real exponent (`2^(1+i)`, `e^i`) stays, as `exp(1+i)` does (derive-reference check 135).
   - `asin` and `acos` of an exact rational `c` with `|c| > 1`: `asin(c) = pi/2 - ln(c + sqrt(c^2-1))*i` for `c > 1` and `-pi/2 + ln(-c + sqrt(c^2-1))*i` for `c < -1`; `acos(c) = pi/2 - asin(c)`. Of a pure imaginary `b*i` with rational `b`:
     `asin(b*i) = ln(b + sqrt(b^2+1))*i`, `acos(b*i) = pi/2 - asin(b*i)`; and `atan(b*i) = ln((1+b)/(1-b))/2*i` for `|b| < 1`.
3. **Spelling.** The hyperbolic parts stay `cosh` and `sinh`: `sin(3+4i)` → `sin(3)*cosh(4) + cos(3)*sinh(4)*i`. The result equals Derive's in value; the spelling differs (a recorded difference, as for `sinh(x)` alone). A logarithm is whatever symplex prints
   for the simplified part (`ln(2 + sqrt(3))` against Derive's `LN(2)-2*LN(SQRT(3)+1)`), so tests compare by value.
4. **Left as typed:** `atan` of a pure imaginary beyond the unit disc (`atan(2i)`: Derive answers `-pi/2 + ln(3)*i/2`, the C99 and mpmath value is `+pi/2`), `acosh(2)`, a symbolic real argument of `asin`/`acos` (`re(asin(x))` is a piecewise; plots already draw it), a variable declared Complex, a real base with a complex exponent. Expand, Factor and Approximate do not change.
   The reciprocal functions are not targets, but symplex rewrites them as quotients (`sec(3+4i)` → `1/cos(3+4i)`), so the function inside splits and the complex-quotient pass rationalizes the denominator.
5. **Nothing else changes:** no change to `acas-expr`, the session, the engine settings, the forms, the MCP schema or the `.acas` format.

## Consequences

- `sin(3+4i)`, `cos`, `tan`, the hyperbolics, `ln` of a complex constant, `i^i`, `sqrt(i)` and `asin(2)` evaluate in Simplify and in everything that simplifies first (`re`, `im`, `abs` of them already evaluated).
- A second `simplify()` runs only on an expression that had a target, so the cost is paid by the expressions this phase is about.
- `exp(1+i)` still echoes (Derive keeps it too). A quotient with a complex denominator is spelled by the existing rectangular-quotient pass (`1/tan(1+i)`, `cot(1+i)` print a nested quotient); the value is right and the spelling is not tidied.
- `atan`, `asin` and `acos` of a negative imaginary or real number are the negative of the form of the absolute value, so a result has `ln(3)`, not `ln(1/3)`.

## Alternatives rejected

- **Derive's exponential spelling for the hyperbolic parts:** equal in value, longer, and `sinh(x)` alone would still differ; the owner chose `cosh`/`sinh`.
- **A pre-pass before symplex:** it would split `sin(3+4i)^2 + cos(3+4i)^2` into a sum that has to be simplified back to `1`.
- **Splitting `exp(1+i)` too:** Derive keeps `#e^(1+#i)`, and `cos(1)*e + sin(1)*e*i` is not simpler.
- **Waiting for symplex to decompose `asin`/`acos`/`atan`:** the adapter can write their closed forms for the rational cases now; symplex's own split would also cover symbolic arguments, but it is not released.
