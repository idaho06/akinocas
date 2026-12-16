# ADR 0061 — `declare` with an interval: bounds in the declaration, a sign class for the engine, a shifted retry for integrals

- **Status:** **Decided** for the engine approach (owner, 2026-12-16: "sign class, plus a shifted retry for integrals"); the syntax, storage and surfaces below are **Proposed** until the owner confirms them in the window. Implemented in Phase 19 (2026-12-16).
- **Date:** 2026-12-16
- **Source:** [research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md](../research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md) gap 3 (`Declare Variable` with an interval); chapter 14's area-to-infinity family; derive-reference checks 124–126.

## Context

The book asks for "`b` real and bigger than 1" before `∫₁^∞ 1/x^b dx`. Derive reads `b :∈ Real (1, ∞)` and answers `1/(b-1)`; with `b :∈ Real (-1, ∞)`, `∫₀¹ x^b dx` is `1/(b+1)`.
AkinoCAS offers five intervals only (All, Positive, Negative, Non-positive, Non-negative; [ADR 0031](0031-phase-9-polish-and-release.md) §7), so `b` positive leaves `1/x^b` over `(1,∞)` echoed.

symplex 0.60.1 has sign classes (`Context::symbol_with`: real, positive, negative, non-negative, non-positive, integer) and **no interval bounds**. The engine cannot be told `b > 1`. Two ways to use the bound exist without changing symplex:
the sign class it implies (sound everywhere, weak), and a change of variable `b = 1 + β` with `β` positive (strong, but only valid where the shifted problem is solved and unshifted again).

## Decision

1. **Syntax.** `b :∈ Real (1, inf)`, `Real [1, inf)`, `Real (-inf, 5]`, `Real (0, 1)`, `Real (-1/2, 3)`, `Integer [1, inf)`, with `∞` for `inf`, `:epsilon` as the ASCII spelling and Derive's linear `b:epsilonReal (1,inf)`.
   A bound is exact: an integer, a decimal or a fraction `p/q`, each with an optional minus, or `inf` / `-inf`. The left bound is less than the right bound, an infinite end is always open (`[1, inf]` is refused), and Complex takes none.
   A bad bound (`(1, 0)`, `(1, 1)`, `(a, 2)`, `Complex (1, 2)`) is `BadDeclaration` spanning the whole input, as the other bad shapes.
2. **Storage keeps the existing nodes.** `(0, inf)`, `[0, inf)`, `(-inf, 0)` and `(-inf, 0]` stay the words `positive`, `nonnegative`, `negative`, `nonpositive`, so existing `.acas` files and printed forms do not change; `(-inf, inf)` is read as `all` (it prints `x :∈ Real`).
   Any other interval is the word `range` with two more children, `[Sym(name), Sym(domain), Sym(range), Lower, Upper]`, each end a call node over the bound expression: `open(1)`, `closed(1/2)`, `open(inf)`, `open(-inf)` (the bound stays the parsed expression: the normal form has no `Rational` from the parser).
   `acas-expr` hides the shape behind `Expr::declaration_interval()`, a typed `Interval { lower, upper }` with `Bound { value: Option<BigRational>, closed: bool }` (`None` for an infinite end); `Expr::declaration()` keeps returning `(name, domain, interval word)`, `range` for these.
   `free_variables` and `substitute` already skip every child after the declared name, so the bounds are never variables and never substituted. Rule 4 of the normal form checks the shape.
3. **Printing.** The canonical text is the input form (`b :∈ Real (1, inf)`, an exact round trip through the `.acas` file); LaTeX and MathML print `(1, ∞)` like the four existing intervals, and the domain as its double-struck letter (`ℝ`, `ℤ`, `ℂ`; `\mathbb{R}` in LaTeX) in the entry and the preview; the canonical text and the file keep the word (owner request, 2026-12-16).
4. **Engine mapping.** `Session::assumptions()` emits one string per finite end: `b > 1`, `b >= 1/2`, `b < 5`, `b <= -2` (two for a two-sided interval). `Assumption::parse` reads a rational constant after the operator; `VarDomain` gains bound variants and stops being `Copy`.
   `acas-symplex` maps the bounds to the **sign class** they imply: a lower end above 0 (or at 0, closed → non-negative) gives positive, an upper end below 0 (or at 0, closed → non-positive) gives negative, anything else real. Sound, and weaker than the bound.
5. **A shifted retry for integrals.** When an integral is still unevaluated after the Phase 18 retry and a free symbol of its integrand has a finite, nonzero declared end, `eval_integral` retries once with that symbol shifted: lower end `L`: `b = L + β` with `β` declared positive (open end) or non-negative (closed);
   upper end `U`: `b = U − β`. The answer is unshifted (`β → b − L`, `β → U − b`), simplified once and **accepted only when no calculus node is left**. One symbol is shifted (the first); a two-sided interval shifts by its lower end when that is finite and not 0, else by its upper end, and still carries the sign class of both.
   A closed end is shifted with `β` non-negative, and the answer is accepted only if it also holds at `β = 0`, so `b >= 1` leaves `∫₁^∞ 1/x^b` an echo (`b = 1` diverges).
   Rows the tests pin: `b > 1`: `∫₁^∞ 1/x^b` is `1/(b - 1)`; `b > -1`: `∫₀¹ x^b` is `1/(b + 1)`; `b < -1`: `∫₁^∞ x^b` is `-1/(b + 1)`. The shift is local to the integral because it is the one place the retry's answer can be checked
   (no calculus node, same integrand); a shift inside `abs`, `sqrt` or Solve would not be sound.
6. **Surfaces.** Declare ▸ Variable… gets the choice **Range** (`r`) in the Interval field and a text field **Bounds** (default `(0, inf)`), read by the same interval parser (error `an interval like (1, inf)`) and used only when Interval is Range, as `value` is used only for the Value domain.
   The form fills both from the name's current declaration. The MCP `declare` tool gets an optional `interval` argument, `"(1, inf)"`, parsed by the same function; the tool description and the instructions name it.

## Consequences

- With `b :∈ Real (1, ∞)`, the book's `int(1/x^b, x, 1, inf)` answers `1/(b - 1)`, as Derive does. `b` only positive still echoes (Derive answers `?`).
- `1/x^b` over `(0,1)` with `b ∈ (0,1)` answers `1/(1 - b)` as Derive does (the upper end shifts because the lower end is 0).
- Decided differences from Derive: the shift covers integrals, not limits, sums or Solve (they see the sign class); Derive's `?` rows stay echoes; symplex spells some quotients its own way (`1/(-b - 1)` for `-1/(b + 1)`, `-(1/(1 - b))` for `1/(b - 1)` with a closed end), equal in value.
- The five old intervals, the `.acas` text of existing files and the Declare form's other choices do not change.
- Bounds are exact numbers, not expressions (`b :∈ Real (a, inf)` is refused); Complex takes none; Phase 15's `F(b) - F(a)` fallback still excludes infinite bounds.

## Alternatives rejected

- **Sign class only:** sound but leaves `b > 1` echoing, so the book's example does not run.
- **A shift in every operation (limits, sums, Solve, Simplify):** unsound across `abs`, `sqrt` and branch cuts, and it changes answers that already work.
- **A new `Head::Interval`:** touches every exhaustive match for no gain; the `open`/`closed` children sit behind `declaration_interval()`.
- **Bounds as a settings field apart from the entries:** declarations live only in entries (ADR 0031 §7), so undo, delete and reload keep working only if the bound is in the entry.
