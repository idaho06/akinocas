# ADR 0058 — A definite integral with symbolic bounds falls back to F(b) − F(a), with a warning

- **Status:** **Decided** (owner, 2026-12-16: follow Derive and take the antiderivative at the bounds, but warn in the status bar, in yellow, and hint `declare`; no numeric sample check yet). Implemented in Phase 15 (2026-12-16).
- **Date:** 2026-12-16
- **Source:** [research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md](../research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md), follow-up of
  [ADR 0057](0057-piecewise-values.md) (`integrate(x^n,x,a,b)` was the one echo left).

## Context

`integrate(x^n, x, a, b)` echoes `int(x^n, x, a, b)`; Derive 3.14 answers `(b^(n+1)-a^(n+1))/(n+1)` (derive-reference checks 118 and 120–123).
symplex's `integrate_definite` refuses instead of guessing: it cannot decide where the integrand is singular relative to the bounds when the sign of `n`, `a` or `b` is unknown
(`ComputationFailed`). It answers at once when the symbols are declared positive. Derive makes no such assumption and applies the antiderivative at the bounds.

## Decision

1. **Fallback.** When a definite integral stays unevaluated after symplex, and the integral has a free symbol besides the variable (in the body or a bound) and both bounds are finite,
   the answer is `F(hi) − F(lo)` with `F` the indefinite answer (so the `piecewise` case split and the x = 1 anchoring of ADR 0057 carry over). A `piecewise` antiderivative stays one `piecewise`:
   every value is replaced by its difference, the conditions stay. A numeric integral keeps symplex's verdict, so a proven divergence is never turned into a number.
2. **Guards (structural only).** The candidate is simplified once; it is rejected, and the integral echoes as before, when it contains `zoo`, `nan`, `inf`, or a power with the literal base `0`.
   These are Derive's `?` cases (`x^n` over `(0,b)` and `(0,1)`). A bound containing `inf`, `zoo` or `nan` is not eligible (improper integrals are another step).
3. **Warning.** The fallback sets a *warning*: `Integral taken as F(b) - F(a) with no check for singularities between the bounds; declare the symbols (e.g. a positive) for a checked answer`.
   `EngineOutput` gets `warning: Option<String>` next to `note`; the status line shows it in the warning colour (yellow); the MCP reply adds a `warning: …` line (compact) or a `"warning"` field (json).
   With the symbols declared, symplex answers itself and there is no warning.
4. **Differences from Derive.** `ln(abs(b))` where Derive prints `LN(b)`; the case split of ADR 0057; `1/(x^2+k)` comes out as symplex's complex-logarithm form (equal in value to Derive's `atan`).
   An interval that crosses a singularity is answered the way Derive does it, which is what the warning says.

## Consequences

- Rejected: a numeric sample check against quadrature (can follow if a wrong answer turns up), declaring the symbols positive behind the user's back (silently unsound), echo plus hint only.
- Improper integrals, Derive's `?` for a bound at a pole and a real `atan` form of `1/(x^2+k)` stay open.

## Tests

`acas-symplex`: the rows of checks 120–123 through `integrate`, numeric agreement with `approximate`, the echo rows, the warning present only for the fallback. `acas-engine`, `acas-commands`,
`acas-mcp`: the `warning` field, its status line kind, the chain, the reply. `acas-app` (`exploring_derive.rs`): `integrate x^n` over `a..b` through the MCP tools.
