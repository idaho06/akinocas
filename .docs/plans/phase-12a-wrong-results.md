# PLAN A — Phase 12a: the two silent wrong results

> Source and rules: `.docs/research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md` (the owner commits it, with
> `exploring-derive-replay/r4-*.txt`, first). Project rules in `CLAUDE.md`: Claude writes the tests first (`test:` commit), vibe
> implements (`feat:`/`fix:`), then a vibe `simplify` pass; Claude reviews `vibe_result(diff=true)`, applies and runs the tests;
> **no commits by Claude** (stage, suggest a one-line message, stop). Vibe specs name the base commit. Acceptance of every step:
> `just test <crate>`, `just lint`, plus the step's own check. Owner decisions made: every binder refuses reserved names
> (`i`, `e`, `pi`, …); inner binders in `vector`/`iterates` evaluate first (Derive); `x^n`/`r^n` get a real `Piecewise` node
> (later phase).

## Context

The replay found two results that are wrong without any error:
1. `sum(i^2,i,1,4)` gives `-4` (Derive: 30); `prod(i,i,1,4)` gives 1; `limit(sum(i,i,1,n)/n^2,n,inf)` gives 0.
   Cause: `acas-symplex/src/to_tree.rs:68` converts the body's `Sym("i")` to `ImaginaryUnit`, while
   `ops/calculus.rs` (`eval_sum_or_product`, `eval_limit`, …) declares the bound variable as a plain symbol named `i`;
   they never meet, so the index is a constant. `vector(i^2,i,1,5)` works only because `ops/lists.rs` substitutes on `Sym`.
2. `iterates(x-(x^3-3x)/diff(x^3-3x,x),x,2,3)` returns a rational function of `x` instead of numbers (Derive:
   `[2, 16/9, 8192/4725, 1099511627776/634802412825]`). Cause: `ops/lists.rs` `eval_iterates`/`eval_vector` call
   `acas_expr::substitute`, which keeps `x` bound inside the `diff` node, so the inner `diff` never sees the previous term.
   The same capture exists for user functions: `g(x) := diff(x^3,x)`, `simplify g(2)` gives `3*x^2`
   (`acas-engine/src/env.rs` `Env::expand`).

## Steps

### P12a.0 Docs (Claude only)
- `just derive` (one to three Simplify keys per run, `-n` and a screenshot): `g(x):=DIF(x^3,x)` then Simplify `g(2)` and
  `g(y)`; `SUM(i^2,i,1,4)`=30; the Newton `ITERATES` above. Record as checks 103+ in `.docs/research/derive-reference.md` §2j.
- ADR 0054 (reserved bound variable; inner-binder evaluation in `vector`/`iterates`): the two owner answers **Decided**, the
  rest **Proposed**. Add Phase 12 to `.docs/implementation-plan.md` and the ADR to `.docs/README.md`. Owner confirms.

### P12a.1 Reserved bound variable is an error
- **Scope:** `acas-expr` (`parser.rs`, `error.rs`, `names.rs`), `acas-symplex` (`engine.rs`), `acas-commands` (`mcp.rs:863-882`).
- **Where the rule applies:** saved files load through `parse_canonical` (`acas-expr/src/serde_impl.rs`), so an old file with
  `sum(i^2,i,1,4)` must still open. The parser check runs for author input only (not `parse_canonical`); the engine guard
  catches such an entry when a command runs on it (an error, never a wrong number). The GUI forms
  (`acas-commands/src/build.rs` builds `Sum`/`Diff`/… with `sym(var)`) are covered by the engine guard; the error shows in
  the entries pane. A field-level form error is a follow-up.
- **Tests first:** `acas-expr/tests/parse_errors.rs`: `sum(i,i,1,3)`, `diff(x,e)`, `vector(pi,pi,3)`, `iterates(i,i,1,2)` are
  refused at the variable's span with a reason ("`i` is the imaginary unit"); `sum(k,k,1,3)` parses; `parse_canonical` of
  the same text succeeds. `acas-symplex/tests/calculus_sum_prod.rs`: a node built with `Sym("i")` as the variable gives
  `EngineError::Unsupported` for `Sum`, `Product`, `Limit`, `Taylor`, `Diff`, `Integral`, `vector`, `iterates`.
  `acas-mcp/tests/tools.rs`: `sum` with `var:"i"` is `isError`, no entry appended. `acas-session`: a file holding the entry
  opens. A gap test in `acas-app/tests/exploring_derive.rs`.
- **Implementation:** helper `acas_expr::names::reserved_bound_variable(&Expr) -> Option<&Name>` using
  `Expr::bound_variable()` (`ast.rs`) and `CONSTANTS` (`names.rs:56`). Parser: reuse `ParseErrorKind::ReservedName` with the
  variable's span (see `check_reserved`, `parser.rs:556`), carrying the reason in the hint if `Hint` can hold text, else one
  new kind. Engine: one call in `SymplexEngine::run` after `expand_op`. Move the constant-meaning wording from
  `acas-commands/src/mcp.rs` into `acas-expr` so both sides share it.
- **Note:** a grep over `crates` found no test, fixture or snapshot using `i`, `e` or `pi` as an index.
- **Done when:** `just test acas-expr acas-symplex acas-commands acas-mcp acas-session`; `sum(i^2,i,1,4)` errors over MCP;
  `sum(k^2,k,1,4)` = 30.

### P12a.2 `vector`/`iterates` evaluate inner binders first
- **Scope:** `acas-symplex/src/ops/lists.rs`; the user-function part below only after the P12a.0 Derive check.
- **Tests first** (`acas-symplex/tests/lists.rs`, plus a replay test): the Newton list above; `iterates(x+diff(x^2,x),x,3,2)` →
  `[3, 9, 27]`; `vector(x+diff(x^2,x),x,3)` → `[3, 6, 9]`; `vector(k+diff(x^2,x),k,3)` unchanged; an inner node that cannot
  be evaluated stays as it is.
- **Implementation:** before the substitution, replace each inner binder node (`Head::is_binder`) whose `bound_variable()`
  equals the generator's variable by `simplify_one(node)` (already in `lists.rs`), bottom-up; then `substitute`.
- **User functions:** if Derive answers 12 for `g(2)`, `Env::expand` must evaluate inner binders on the parameter before it
  substitutes, which needs the engine (the expansion runs before it); that is a separate design step, probably simplifying
  such a body inside `SymplexEngine::run`. If Derive does not, document the behaviour and stop.
- **Done when:** `just test acas-symplex`; the Derive check matches text for text.

### P12a.3 Phase check (Claude)
`just ci`, `just doc`, `just mcp-smoke`; replay `r4-ch5-6.txt`, `r4-ch14.txt`, `r4-large-and-index-i.txt`,
`r4-undefined-f-newton.txt` and the 32 old scenario files; only the intended lines change. Update the replay note and the plan
status. Owner: Windows VM `just ci`.

## Order
P12a.0 → P12a.1 and P12a.2 in parallel (disjoint files) → P12a.3.
