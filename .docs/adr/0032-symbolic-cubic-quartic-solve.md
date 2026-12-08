# ADR 0032 — Solve cubics and quartics with symbolic coefficients

- **Status:** Decided (owner, 2026-12-08). The helper's details in implementation-plan P9.10 are
  Proposed.
- **Date:** 2026-12-08
- **Departs from:** [ADR 0020](0020-derive-behaviour-by-default.md) (the result's form is not Derive's; see
  Decision 2)

## Context

symplex 0.60.1 refuses `a·x³ + b·x² + c·x + d = 0` and every cubic or quartic whose coefficients
are not numbers in ℚ(√p…, i): symbols (`x³ + p·x + q`) and constants such as π or ln 2
(`x³ + x + π`). Its `solve` takes symbolic coefficients only up to degree 2, the binomial
`a·xⁿ + b` and polynomials that factor. A product with such a factor, `(x − a)·(x³ + x + a)`, is
refused as a whole, so even `x = a` is lost. Derive answers all of these (derive-reference §2i,
checks 51–53).

symplex has a solver for these polynomials, `parametric_radical_roots` (Cardano and Ferrari in
SymPy's form, `domains/matrix/eigen.rs`), but only its eigenvalue code calls it. It is private;
the public `eigenvalues` reaches it.

A spike (derive-reference §2i, check 55) checked candidate roots numerically through our own
Approximate:

- **Derive's formulas** (checks 51 and 52), built with symplex: the Real-domain formula gives wrong
  roots in 5 of 9 real cubics (every case with b² − 3ac > 0 and one real root gets the roots of the
  mirrored cubic). Derive's formula is right only under Derive's own branch conventions for
  `atan`, `√` and `^(3/2)`. The Complex-domain formula was right in both cases tried.
- **symplex's own formulas**, reached as the eigenvalues of the companion matrix: right in all 9
  real cubics, both complex cubics and 3 of 4 quartics. The fourth, `x⁴ − 5x² + 4`, divides by zero
  in the general formula, as Derive's cubic does at its own degenerate points.

## Decision

1. **Solve tries where Derive tries.** When symplex's `solve` refuses a polynomial equation
   (`ComputationFailed`), the adapter factors the polynomial in the unknown and solves each factor:
   degree ≤ 2 by symplex's `solve`, degree 3 and 4 by symplex's parametric Cardano and Ferrari,
   reached through `eigenvalues` of the factor's companion matrix. If any factor stays unsolved,
   the original error stands: no partial list of roots.
2. **The roots have symplex's form, not Derive's**, in both domains: cube roots (`(…)^(1/3)`) and
   the cube roots of unity, not Derive's `sin(atan(…))`. A Derive form that is wrong under our
   branch conventions is not mimicked (ADR 0020 asks for Derive's behaviour, and correct roots come
   first). One form for both domains keeps one shape per equation.
3. **Factor is unchanged for now.** This decision is about Solve. Derive's Factor raDical does
   split `x³ + p·x + q` in `x` into linear factors (derive-reference §2i check 57); AkinoCAS
   returns it unchanged. Using these roots in Factor is a separate step.
4. **Out of scope:** equations that symplex turns into a cubic internally (`sin(x)³ + a·sin(x) + 1`,
   `e^(3x) + a·eˣ + 1`), `x⁶ + p·x³ + q` (symplex returns 2 of its 6 roots) and the `RootSum` that
   symplex returns for `∫ 1/(x³ + x + a) dx`. Each needs a symplex change (an upstream report,
   later).

## Consequences

- `x³ + p·x + q`, `x³ + x + π`, `x⁴ + p·x + q` and `(x − a)·(x³ + x + a)` get their roots.
- The roots are long. A general quartic's root is about 7700 characters of canonical text, and
  it is built in about 1.5 s. The engine's time limit and cancellation (ADR 0011) bound a slow
  case.
- At degenerate points of the general formulas (a double root, a biquadratic quartic that did not
  factor) a substituted root evaluates to 0/0. Derive's formulas have the same flaw.
- If symplex's `solve` later uses its parametric solver itself, the adapter's fallback goes away,
  and the golden tests show any change of form.
