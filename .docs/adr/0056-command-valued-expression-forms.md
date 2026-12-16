# ADR 0056 — Command-valued expression forms: `iterate`, `iterates` without a count, `solve(…)`, `factor(…)`, `expand(…)`, and the empty list

- **Status:** **Decided** (owner, 2026-12-15: no solutions gives the empty list `[]`; `factor(…)` and `expand(…)` are in scope; `approx` is not added; the unknown of `solve` is required;
  the empty `vector` range becoming `[]` is a follow-up). Implemented in Phase 13 (2026-12-16).
- **Date:** 2026-12-15
- **Source:** [research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md](../research/exploring-derive-ch1-14-book-walkthrough-2026-12-15.md), gap 1.
  Extends [ADR 0043](0043-list-generators-and-elementwise-commands.md).

## Context

Chapter 11 of the book is "Author `solve(sinx=1/2,x)`, Simplify, approXimate"; chapter 7 asks for `iterate` and for `iterates` with no count. Today:

- `solve(…)` is a parse error that points at the `solve` tool (`COMMAND_TOOLS` in `acas-commands`), so the entry cannot be simplified, approximated or referenced as `#n`;
- `iterates` takes exactly four arguments (`builtin_accepts`) and `iterate` is not a name (character mode splits it into letters);
- `factor(…)` and `expand(…)` in word mode multiply (`factor*(x^2-1)`), in character mode split into letters.

Derive 3.14 evaluates all of these inside an expression (`just derive`, 2026-12-15):

- `SOLVE(SIN(x)=1/2,x)` Simplify → `[x=pi/6,x=5*pi/6,x=-7*pi/6]`; `SOLVE(x=x+1,x)` → `[]`; `SOLVE(x^2-1=0)` with no unknown stays unevaluated; a system gives its solution vector.
- `ITERATE(5-6/x,x,1.8,6)` approX → `473/115`, the nth term.
- `ITERATES(f,x,x0)` with no count runs until a value repeats an earlier one and ends with that repeat: `ITERATES(5-6/x,x,2)` Simplify → `[2,2]`; `ITERATES(5-6/x,x,1.8)` approX ends `…,3,3`;
  `ITERATES(COS(x),x,0.3)` approX ends in a cycle. Under approX the terms are rounded to the working precision, so the repeat is found at that precision.
- `FACTOR(x^2-1)` → `(x+1)*(x-1)` and `EXPAND((x+1)^3)` → `x^3+3*x^2+3*x+1` under Simplify.
- `APPROX(1/3)` and `APPROX(1/3,20)` return `1/3` under both Simplify and Approximate: Derive 3.14's `APPROX` is not an approximation.

## Decision

1. **The forms are built-in functions evaluated by the list-generator pass** (`acas-symplex` `ops::lists`, run before Simplify, Expand, Factor and Approximate, bottom-up). No new head: the names are
   parsed as built-in functions in every input mode, and `iterate`, `iterates` and `solve` are binders in the ADR 0043 sense (child 0 the body, child 1 the bound or unknown variable).
2. **`iterate(f, x, x0, n)`** is the `n`th term (`n ≥ 0`, `n = 0` is `x0`), each term simplified; the 1 000-step cap of `iterates` applies.
3. **`iterates(f, x, x0)`** (three arguments; the four-argument form is unchanged) lists the terms until one equals an earlier one and includes that repeat. Under Simplify, Expand and Factor the terms are
   compared exactly; under Approximate each term is rounded to one significant digit beyond `digits` and the roundings are compared, so the repeat is decided past the displayed precision (`iterates(5-6/x,x,1.8)` ends `3, 3`). After 1 000 terms without a repeat it is an error that says to give a count (Derive would run on).
4. **`solve(eq, x)`, `solve(eq, [x, y])`, `solve([eq1, eq2], [x, y])`** take the unknown(s) (required, as in Derive) and evaluate through the Solve operation. One equation gives the list of its solutions
   (`[x = a, x = b]`, a single root is still a list); a system gives its solution vector, or a list of vectors when there are several; **no solution gives `[]`** (owner, 2026-12-15).
   The roots are the ones the `solve` tool gives (ADR 0018 differences stay).
5. **`factor(u)` and `expand(u)`** take one argument and give the Factor (Rational) and Expand (all variables) result of `u`. A second argument is an error until a use for it shows up.
6. **The empty list `[]`** is a value: the parser reads it, the printers write it (`[]`), and the operations map over it to `[]` without calling the engine.
7. **`approx(…)` is not added.** Derive 3.14 returns its argument unchanged, so mimicking Derive means no approximation; an AkinoCAS-only meaning would be a deliberate difference. The MCP pointer
   "use the `approximate` tool" stays for `approx(…)`, `approximate(…)` and `simplify(…)`. Decided by the owner: left out.
8. **MCP:** the pointer for `solve(…)`, `factor(…)` and `expand(…)` goes away; the server instructions, the `acas://syntax` text and the tool descriptions list the forms. `plot` of an `iterate`, `iterates`
   or `solve` call answers a clear refusal, as `iterates` does now.

## Consequences

- `acas-expr` gains the names, their arities (`iterate` 4, `iterates` 3 or 4, `solve` 2, `factor` and `expand` 1), a bound-variable role for a vector of unknowns in `solve`, and the empty vector in the parser and printers.
- `acas-symplex` gains an evaluation mode (exact or approximate with `digits`) for the pass, and the empty-list shortcut; the symplex tree still never sees an empty vector.
- ADR 0043 says a range that never reaches its bound is the empty list "as in Derive" (`VECTOR(k,k,5,1)` → `[]`, Derive check 61). With `[]` as a value the engine now answers `[]` for it (follow-up of this ADR, owner 2026-12-15, done 2026-12-16) instead of an error.
- A variable called `solve`, `factor` or `expand` can no longer be typed (as for every built-in function name).
- `factor x^2 - 7x + 5` typed without parentheses is the ambiguous-argument error that `sin x^2` gives (it used to read as the product of the letters `f a c t o r`).
- Chapters 7 and 11 of the book run as typed.

## Tests

`acas-expr`: parse and print of each form in both input modes, arity errors, free variables and substitution (`solve(eq,[x,y])` keeps its unknowns), `[]`.
`acas-symplex`: the Derive values above (`473/115`, `[2,2]`, `…,3,3` approximated, `[x = pi/6, x = 5*pi/6]`, `[]`, the systems, `factor`, `expand`, nesting), the 1 000-term error, the ADR 0043 rows unchanged.
`acas-mcp`: the same calls through the tools and the changed pointer hints; `just mcp-smoke`.
