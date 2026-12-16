# ADR 0060 — A proven divergent definite integral is `inf` or `-inf`

- **Status:** **Decided** (owner, 2026-12-16: approved the Phase 18 plan, which follows Derive's `inf` answers for the divergent rows of derive-reference checks 124–125). Implemented in Phase 18 (2026-12-16).
- **Date:** 2026-12-16
- **Source:** [research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md](../research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md) gap 2 (improper integrals), chapter 14's area-to-infinity family.

## Context

symplex answers most improper integrals with numeric bounds (`e^-x` over `(0,∞)` is `1`, `1/(1+x²)` over `(-∞,∞)` is `π`). A divergent one echoes: `1/x` and `1/√x` over `(1,∞)`, `1/x` over `(0,1)`.
Derive answers `inf` (and `-inf` for a negative integrand), derive-reference check 124. symplex distinguishes a **proven** divergence (`SymplexError::Divergent`: a non-integrable pole, or an antiderivative with an infinite
one-sided limit) from "no closed form without guessing" (`ComputationFailed`); the adapter turned both into an echo. Separately, `1/x^(t+1)` with `t` positive echoes although the equal `x^(-t-1)` integrates:
the engine is handed the quotient form unnormalized.

## Decision

1. **Divergence is `inf` or `-inf`.** When `integrate_definite` returns `Divergent` for a definite integral with numeric bounds (finite or `±inf`) that do not cross 0, the integrand is tested with the variable declared
   positive (both bounds ≥ 0) or negative (both ≤ 0), the other symbols carrying the session's declarations: provably positive gives `inf`, provably negative `-inf`. Reversed bounds are not handled here: symplex answers them as the negated integral over the swapped bounds, which stays unevaluated.
   A proven divergence of a positive integrand is `+∞`, so the answer is a proof, and there is no warning.
2. **Everything else stays an echo:** bounds across 0 (`1/x` over `(-1,1)`), an integrand of unknown sign, an oscillating integrand (`sin x` over `(0,∞)`, which symplex does not prove divergent), Derive's `?` rows (a parameter of undecided sign).
3. **The quotient shape.** An integral that stays unevaluated is retried once with its body simplified by symplex first, so `1/x^(t+1)` reaches the engine as `x^(-t-1)`.

## Consequences

- Decided differences from Derive: `e^(-a*x)` over `(0,∞)` with `a` positive answers `1/a` (Derive `?`); `1/(x^2+k)` over `(0,∞)` echoes until `k` is declared positive (Derive answers without a check);
  `sin(x)` over `(0,∞)` echoes (Derive `SIN(inf)+1`).
- The `F(b) - F(a)` fallback of [ADR 0058](0058-definite-integral-fallback.md) still excludes infinite bounds.
- Intervals for `declare` (`b > 1`) are Phase 19 and ADR 0061.
- The retry simplifies the integrand and then denests its powers (`simplify()` keeps `(x^(t+1))^-1` nested, which the integrator does not recognise).
