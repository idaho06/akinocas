# ADR 0054 — Reserved bound variables are refused; `vector`/`iterates` evaluate inner binders first

- **Status:** Decisions 1 and 2 are **Decided** (the owner, 2026-12-15, from the fresh replay of *Exploring Derive* ch1–14,
  [research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md](../research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md)).
  Decision 5 is **Decided** (the owner, 2026-12-15). Decisions 3 and 4 are **Proposed** (Claude, 2026-12-15; confirm before relying on them).
- **Date:** 2026-12-15
- **Implementation:** done 2026-12-15 (plan Phase 12a and its step P12a.4, [plans/phase-12a-wrong-results.md](../plans/phase-12a-wrong-results.md)); `just ci`, `just doc` (no new warning) and `just mcp-smoke` are green and the replay of the 41 scenario files changed only the intended lines; the Windows VM run is the owner's.

## Context

Two results are wrong without any error:

1. `sum(i^2,i,1,4)` gives `-4` (Derive: `30`), `prod(i,i,1,4)` gives `1` (Derive: `24`) and
   `lim(sum(i,i,1,n)/n^2,n,inf)` gives `0`. `acas-symplex` converts the body's `Sym("i")` to the imaginary unit, while the
   calculus operations declare the bound variable as a plain symbol named `i`; the two never meet, so the index is a constant
   (derive-reference check 103). `vector(i^2,i,1,5)` works only because `ops/lists.rs` substitutes on `Sym`.
2. `iterates(x-(x^3-3x)/diff(x^3-3x,x),x,2,3)` gives a rational function of `x` instead of numbers. `acas_expr::substitute`
   keeps `x` bound inside the inner `diff` node, so the inner `diff` never sees the previous term (check 104).

The same capture exists for a user function: `g(x) := diff(x^3,x)`, `simplify g(2)` gives `3*x^2`. Derive gives `DIF(2^3,2)`
(check 105).

## Decision

1. **Every binder refuses a reserved name as its variable.** `sum`, `prod`, `lim`, `taylor`, `diff`, `int`, `vector` and
   `iterates` with a variable in `CONSTANTS` (`i`, `e`, `pi`, `inf`, `zoo`, `nan`, `deg`, `rad`) is an error, not a number.
   *Decided.*
2. **`vector` and `iterates` evaluate an inner binder first** (Derive, check 104): before a generator substitutes its value,
   each binder node inside its body whose variable is the generator's variable is replaced by its simplification. A binder that
   cannot be evaluated stays as it is. *Decided.*
3. **Where the rule applies.** The parser refuses author input with `ParseErrorKind::ReservedName` at the variable's span and a
   new `Hint::ReservedConstant { name, meaning }` ("`i` is the imaginary unit"); `parse_canonical` does not, so a saved file with
   `sum(i^2,i,1,4)` still opens. The engine refuses such an expression when a command runs on it (`EngineError::Unsupported`,
   checked after the definitions are expanded, over the whole tree), which also covers the GUI forms. The MCP server refuses a
   calculus request whose variable is reserved before any job runs, so no entry is appended. *Proposed.*
4. **The constant-meaning wording is shared:** `constant_meaning` moves from `acas-commands` to `acas_expr::names`. *Proposed.*
5. **A function call pastes its argument into the whole body, as Derive does** (check 105, 106). With `g(x) := diff(x^3, x)`,
   `g(y)` is `3*y^2` and `g(2)` stays `diff(8, 2)` (Derive: `DIF(2^3,2)`; AkinoCAS simplifies the body); the same for `sum`,
   `prod`, `int`, `lim`, `taylor`, `vector` and `iterates` whose variable is the parameter. A parameter used only in a bound
   or a point is replaced as before. Three parts: `acas_expr::substitute_text` (the rules of `substitute` without the protection of binders,
   which `substitute` keeps for the Substitute command),
   `Env::expand` uses it for calls, and a `sum`/`prod` whose index is not a name stays unevaluated (symplex summed the body
   over a number: `sum(5^2,5,1,3)` was 75). *Decided* (the owner, 2026-12-15, option 1 of the `g(2)` question); the form
   difference above is *Proposed*.

## Consequences

- No test, fixture or snapshot in the workspace uses `i`, `e` or `pi` as an index (a grep over `crates` found none).
- A field-level error in the GUI forms (the variable box turning red) is a follow-up; until then the error shows in the entries
  pane.
- `g(i)`, `g(e)`, `g(pi)` with a binder in `g`'s body give the reserved-variable error of decision 3 (Derive leaves the call
  unevaluated); only the imaginary unit and the other constants are affected.
- `x^n`/`r^n` as a real `Piecewise` node is a later phase and does not depend on this ADR.
