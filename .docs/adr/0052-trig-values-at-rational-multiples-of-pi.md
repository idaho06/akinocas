# ADR 0052 — Simplify evaluates trig at rational multiples of pi

- **Status:** Proposed (drafted by Claude 2026-12-15 from the walkthrough of *Exploring Derive* ch1–14 through `akinocas --mcp`
  ([research/book-walkthrough-gaps.md](../research/book-walkthrough-gaps.md), item 1); the owner approved the plan and accepted
  mathematical equivalence for the written forms on 2026-12-15; confirm before relying on it). Refines
  [ADR 0047](0047-angle-unit-constants.md) and [ADR 0051](0051-trigonometry-expand-to-a-fixed-point.md) §3–§4.
- **Date:** 2026-12-15
- **Implementation:** done 2026-12-15 (plan P11.16); `just ci`, `just doc` (no new warning) and `just mcp-smoke` are green, and a windowed-server replay of the chapter 1 and 9 angle items gave the exact values (checks 100–101).

## Context

`simplify sin(pi/12)`, `cos(pi/12)`, `sin(pi/8)`, `cos(pi/5)`, `sin(pi/10)` and `sin(15deg)` stay as typed, while `tan(pi/8)` and the
multiples of pi/6 and pi/4 evaluate. Derive 3.14 evaluates `SIN`, `COS` and `TAN` at `k*pi/n` for `n` = 5, 8, 10 and 12 and leaves
every other denominator alone (derive-reference checks 100–102).

symplex 0.60.1 has the values (`transforms/eval/trig_radicals.rs`, for `n` = 5, 8, 10, 12, 15, 20, 24, 30, 40, 60, 120, and `tan`/`cot`
also 16, 48, 80, 240), but `Ex::simplify()` reaches them only for `tan` and the classical denominators; `Ex::eval()` evaluates them, and
`eval().simplify()` also tidies the products and powers that follow (`sin(pi/12)^2` is `1/2 - sqrt(3)/4`).

## Decision

1. **Simplify evaluates the trig calls of rational multiples of pi.** A call of `sin`, `cos`, `tan`, `cot`, `sec` or `csc` whose argument is
   a rational multiple of pi (`deg` arrives as `pi/180`, so `sin(15deg)` is covered) with a reduced denominator in the set
   {5, 8, 10, 12} is replaced by its value in radicals, through symplex `eval().simplify()` of that call alone, in all three
   Trigonometry modes. A whole-expression `eval()` is not used: it reaches beyond trig.
2. **The set is Derive's, not symplex's.** Denominators 15, 20, 24, 30, 40, 60, 120 and 16 evaluate in symplex but not in Derive, and
   their values are large nested radicals; the set is a named constant, so extending it is one line.
3. **The Trigonometry Expand fold uses the same evaluation** for the trig calls of numbers it creates, so `sin(x + pi/12)` expands to
   radical coefficients.
4. **The written forms are symplex's, by decision.** `sin(pi/12)`, `cos(pi/12)`, `cos(5*pi/12)`, `tan(pi/12)`, `cos(pi/5)`, `sin(pi/10)`,
   `cos(pi/8)` match Derive's text; `sin(pi/8)` and `sin(2*pi/5)` come as `a/(b*sqrt(c))` where Derive writes the square root of a
   difference. The acceptance is mathematical equivalence (a numeric check over the whole set) plus AkinoCAS's own golden forms.

## Consequences

- `sin(pi/7)`, `sin(pi/16)`, `sin(1)` and every other argument stay as typed.
- The unit-circle tables of chapters 1 and 9 with 15° steps come out exact; 10° steps keep `sin(pi/18)` as Derive does.
- Hyperbolic functions at `i*k*pi/n` and a denesting pass for the sine of a half angle are not part of this decision.
