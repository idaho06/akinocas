# ADR 0059 — A `piecewise` plots pointwise, and a plot line is cut at a jump

- **Status:** **Decided** (owner, 2026-12-16: plot the cases of a `piecewise`; at a jump between two cases the line is cut, no vertical segment)). Implemented in Phase 16 (2026-12-16).
- **Date:** 2026-12-16
- **Source:** [ADR 0057](0057-piecewise-values.md) §7 (`plot` refused a `piecewise`), Derive's `IF(test, then, else)` plots
  ([research/derive-reference.md](../research/derive-reference.md) §8, D29).

## Context

`sum(r^n,n,1,m)`, `integrate x^n` and the definite-integral fallback of [ADR 0058](0058-definite-integral-fallback.md) answer a `piecewise(v1, c1, v2, c2, …[else])`.
`plot` answered `cannot plot piecewise`. Plots use the f64 evaluator of `acas-plot` (ADR 0028 §1), with definitions expanded and no engine round trip, so a `piecewise` needs
an evaluator node and no help from symplex.

## Decision

1. **Pointwise evaluation.** `piecewise` compiles to one evaluator node. At a point the first case whose condition holds gives the value, and only that value is evaluated, so a `NaN` in an
   unchosen case (`ln(x)` for `x < 0`) does not leak. With no case holding, the final `else` value is used when there is one; otherwise the value is `NaN`, a gap in the curve.
2. **Conditions** are the six relations (`= /= < <= > >=`) on f64 values of the two sides; a `NaN` side makes the condition false and `=` is an exact comparison. A condition that is not a
   relation is refused (`cannot plot a condition`). Conditions may mention the plot variable or only constants (a defined parameter expands into them).
3. **Variables.** The conditions count as free variables: `piecewise(x^2, x < 0, x)` is a curve in `x`. Parameters such as `m`, `a`, `b`, `n` must be defined in the session, as for any plot; with
   one left free the plot is refused as before (`not a plot variable`, or a surface).
4. **Jumps.** The adaptive sampler cuts the polyline where the curve jumps, as it does at a gap or a pole: when the bisection of an interval reaches its depth limit and the two ends are still more
   than a few pixels apart, the line ends and a new one starts. This applies to every explicit and parametric curve, so `floor`, `ceil`, `sign` and `mod` draw steps without vertical bars too.
5. `iterate`, `iterates` and `solve` stay refused; `piecewise` is no longer one of them.

## Consequences

- Known limits: a lone `r = 1` case is one sample and never shows by itself (the geometric sum is continuous through it, so nothing is lost); a jump has no open or closed circles at its ends;
  an implicit curve whose function is a `piecewise` can show a spurious contour where the function jumps across zero.
- Derive's drawing of an `IF` jump (joined or not) is **Unverified**: Derive's plot windows cannot be captured headless. The cut follows the owner's choice and the way a pole is drawn.
- Rejected: one curve per case restricted to the interval where its condition holds (needs the conditions solved into intervals, and loses the pointwise meaning of Derive's `IF`);
  plotting through symplex's own compiler (a second evaluator, and an engine round trip on every view change).
