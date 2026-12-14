# ADR 0050 — Rational cancellation and symbolic, dependent linear systems

- **Status:** Proposed (drafted by Claude 2026-12-14 from the windowed replay in
  [research/exploring-derive-ch1-14-windowed-replay-2026-12-14.md](../research/exploring-derive-ch1-14-windowed-replay-2026-12-14.md);
  the owner approved the plan on 2026-12-14; confirm this ADR before relying on it, in particular the input rule of §4).
  It refines [ADR 0025](0025-relations-inside-vectors.md) (systems) and the Simplify presentation rules of
  [ADR 0024](0024-phase-4-engine-decisions.md).
- **Date:** 2026-12-14
- **Implementation:** done 2026-12-14 (plan P11.14 rational pass, P11.15 linear systems and `@n` names); the phase check
  (`just ci`, `just doc`, `just mcp-smoke`, `just test-slow`) is green and the windowed replay shows no other change.

## Context

Chapter 6 of *Exploring Derive* solves `a x + b y = c, d x + e y = f` with symbols for the coefficients, a dependent system, and
checks the general solution by substitution; chapters 1, 4, 5 and 7 print quotients that Derive reduces. AkinoCAS fails on
all of it: `solve` answers "expression is not polynomial in the given variables" (symplex's `solve_system_ex` takes numeric
coefficients), a dependent system is an error, and Simplify does not cancel a common factor over several variables
(`(x^2-y^2)/(x-y)` is unchanged, `4*(3x+2)/(4*(2x+1))` becomes `(12*x+8)/(8*x+4)`). Derive's answers are in
[derive-reference.md](../research/derive-reference.md) §2j, checks 89–96.

## Decision (Proposed)

1. **Rational pass in Simplify** (`acas-symplex`, `ops/rational.rs`, after `simplify()`; Factor Rational inherits it). On the
   simplified expression, top level only:
   - the terms of a sum are split into numerator and denominator; terms with an equal denominator are summed into one
     fraction; fractions with different denominators are **not** combined (check 92: `1/x+1/y` stays);
   - each fraction is cancelled over all variables with symplex's `ratsimp`; a lone term is replaced only when its denominator
     changed, so `a*(b+c)/d`, `1/x` and `x/(x+1)` keep their forms;
   - a common factor of the terms of the numerator is pulled out in our AST (check 91: `c*(a*g-b*d)/(a*g-b*e)`);
   - a `ratsimp` failure or an oversized result leaves the term unchanged.
   Differences kept: Derive's `1/(a*b)+1/(a*c)` → `(1/b+1/c)/a` (check 92), and cancelling inside powers or function arguments.
2. **Linear systems with `linsolve`** (`ops/solve.rs`). A system is first solved by `symplex::polysys::linsolve`, with the unknowns
   passed **in reverse order** so that the first unknowns are the free ones (check 94). The answer is the generic solution, as in
   Derive (check 95). Unique → `[x = v1, y = v2, …]` with each value through the rational pass; parametric → the free unknowns
   become arbitrary constants `@1`, `@2`, … numbered in the order of the unknowns; inconsistent → "No solutions found". A
   nonlinear system, or an undecided pivot, takes the existing `solve_system_ex` path unchanged. A single equation that is an
   identity (`3x+1=3x+1`) gives `x = @1`.
3. **Unknowns.** With `vars` given, they are the unknowns. Without `vars`, the unknowns are all free names as today; a system with
   more free names than equations answers "name the unknowns: the system has more variables than equations (use vars)" instead
   of the misleading "infinitely many solutions". Derive's one-argument `SOLVE` does not evaluate (check 93), so no default is
   guessed.
4. **Arbitrary constants are names** (input-syntax N8): `@` followed by ASCII digits is one name, never split, in both input
   modes. A result `x = @1` then re-enters, saves and reopens like any entry. This extends the input language (derive-reference
   §4: Derive's always-names `x_`, `@123`).

## Consequences

- Existing Simplify goldens may change form where a quotient now cancels; each changed row is compared with Derive, not accepted
  blindly.
- No new crate: `linsolve`, `ratsimp`, `as_numer_denom` are in symplex 0.60.1, already a dependency.
- `solve` of numeric linear systems keeps its answers (`[x = 16, y = 11]`); the route changes, the golden rows do not.
- The replay's chapter 6 closes: the general 2×2 solution, its check by substitution (`[c = c, f = f]`) and the dependent system.

## Open

- Factor Rational of a several-variable quotient was not read in Derive (check 96); AkinoCAS answers the cancelled quotient.
- `ratsimp`'s sign convention already gives Derive's `(c*h - b*f)/(a*h - b*d)`; no normalisation was needed.
- Factor Rational puts a combined quotient in lowest terms with `ratsimp` (a finding of the replay test: `factor iterates(1+1/x,x,1+1/x,5)`
  carried `4*(3*x + 2)/(4*(2*x + 1))`).
