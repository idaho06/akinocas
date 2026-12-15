# PLAN B — Phase 12b: cheap evaluation gaps (start after Plan A is committed: shares `engine.rs`, `names.rs`)

> Source and rules: `.docs/research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md` (the owner commits it, with
> `exploring-derive-replay/r4-*.txt`, first). Project rules in `CLAUDE.md`: Claude writes the tests first (`test:` commit), vibe
> implements (`feat:`/`fix:`), then a vibe `simplify` pass; Claude reviews `vibe_result(diff=true)`, applies and runs the tests;
> **no commits by Claude** (stage, suggest a one-line message, stop). Vibe specs name the base commit. Acceptance of every step:
> `just test <crate>`, `just lint`, plus the step's own check. Owner decisions made: every binder refuses reserved names
> (`i`, `e`, `pi`, …); inner binders in `vector`/`iterates` evaluate first (Derive); `x^n`/`r^n` get a real `Piecewise` node
> (later phase).

## Context

Five small gaps where Derive evaluates and AkinoCAS leaves the input as it was:
- `mod(17,5)`, `gcd(84,36)`, `lcm(4,6)`, `comb(10,3)` parse and print but never evaluate (`acas-expr/src/names.rs` lists them;
  `to_tree.rs` `fn_node` sends unknown names to symplex as `Apply`).
- `factor 2^11-1` stays (Derive `23*89`): `ops/factor.rs` `one()` only factors a literal `Expr::Int`.
- `solve abs(x-1)=3` echoes `abs(x - 1) - 3 = 0` (Derive `[x=-2, x=4]`): `ops/solve.rs` `solve_equation` hands it to symplex.
- The adapter prints 14 names the input cannot read back (`from_tree.rs`): `Beta`, `Ci`, `Digamma`, `DiracDelta`, `Ei`,
  `Erfc`, `Heaviside`, `KroneckerDelta`, `LambertW`, `Li`, `LogGamma`, `Polygamma`, `Si`, `Zeta`. Typing `Zeta(3)` reads
  `Z*e*t*a*3`.
- `[[1,2],[3,4]]^-1 . [5,6]` is a "malformed number" (`lexer.rs` `dot_is_product` refuses a dot after a number).

## Steps

### P12b.0 Docs (Claude only) — done 2026-12-15, awaiting the owner's confirmation of ADR 0055
The Derive checks are 107–110 of `derive-reference.md` §2j; ADR 0055 is written (**Proposed**). Original brief:
`just derive` checks, recorded as the next checks of §2j: `MOD(-7,3)`=2 and `MOD(7,-3)`=-2 (done), `GCD(12,18,30)`=6,
`LCM(4,6)`=12, `COMB(10,3)`=120 (done); still to run: `COMB(5,7)`, `COMB(5,-1)`, `MOD(5,0)`, `GCD(0,5)`, `GCD(-4,6)`,
`LCM(0,3)`, `LCM(4,6,10)`, `SOLVE(ABS(x)=x-2,x)` (extraneous root), `SOLVE(ABS(x)=-1,x)`, `SOLVE(ABS(x-a)=3,x)`,
`FACTOR(2^64-1)`, `[[1,2],[3,4]]^-1 . [5,6]` and `2.5 . [1,2]` as typed. ADR 0055 (**Proposed**): integer functions on exact
integers; `solve` of one absolute value; the printed names read back; the dot after a number and a space. Owner confirms.

### P12b.1 `mod`, `gcd`, `lcm`, `comb` on exact integers
- **Executor:** Claude spike (does symplex already evaluate `Apply{gcd|binomial}`?) → tests → vibe → `simplify`.
  **Scope:** new `acas-symplex/src/ops/integers.rs`, `ops/simplify.rs`, `engine.rs`.
- **Wiring:** the pass runs inside Simplify's bottom-up walk (so `vector(mod(k,3),k,6)`, simplified per element in `lists.rs`,
  and `Check` see it) and as a pre-pass next to `evaluate_lists` for Expand, Factor, Approximate, Solve and Check. Only exact
  integer arguments change, so that is safe. Test both placements.
- **Tests first** (`acas-symplex/tests/integers.rs`): floor `mod` with the sign of the divisor, n-ary `gcd`/`lcm`, `comb(10,3)`=120, `comb(-3,2)`=6, `comb(1/2,2)`=-1/8, `comb(5,7)`=0, `comb(-3,-1)`=0,
  the Derive edge cases, symbolic arguments unchanged (`mod(x,3)`), reducing arguments (`mod(2^10,7)`), a cap on `comb`
  (like `vector`'s 1 000), `vector(mod(k,3),k,6)`, `check gcd(84,36)=12` → true.
- **Implementation:** bottom-up walk like `lists::walk`, reusing `reduce_number`/`numeric_value`; non-integers stay.

### P12b.2 `factor` of a constant expression
- **Scope:** `acas-symplex/src/ops/factor.rs` `one()` (~line 66). **Parallel** with P12b.3 and P12b.5.
- **Tests first:** `factor 2^11-1` → `23*89`; `factor 2^64-1` → `3*5*17*257*641*65537*6700417`; `factor 10!`; a relation side by
  side; an expression with a variable unchanged.
- **Implementation:** with no free variables and no `vars`, simplify first (`simplify::run`, default options); an integer ≥ 2
  goes to `factor_integer`.

### P12b.3 `solve` of one absolute value
- **Executor:** Claude spike (about an hour) → tests → vibe. **Scope:** `acas-symplex/src/ops/solve.rs` (maybe `ops/solve_abs.rs`).
- **Spike:** `solve_equation` declares the unknown complex, and over the complex numbers `abs(x-1)=3` is a circle, which may be
  why symplex fails. Try the unknown declared real; decide and record what `domain = complex` should answer.
- **Tests first:** `abs(x-1)=3`; `abs(2x+1)=5`; `abs(x)=x-2` (every candidate fails → `[]`; Derive echoes `[ABS(x)-x=-2]`, a deliberate difference, ADR 0055 §3); `abs(x)=-1` → no solutions; compare the roots as a set (Derive's order is `[x=2,x=-3]` for `abs(2x+1)=5` but `[x=-2,x=4]` for `abs(x-1)=3`);
  `abs(x-a)=3` → two symbolic roots; two abs terms and `abs(x)=x` stay an echo (never a wrong answer).
- **Implementation if the spike finds no one-liner:** exactly one `abs(u)` mentioning the unknown: solve with it replaced by `u`
  and `-u`, union, verify fully numeric roots against the original equation, drop failures; an identity branch or a
  parameter-dependent condition falls back to the echo.

### P12b.4 Names the adapter prints read back as input
- **Scope:** `acas-expr/src/names.rs` (and the parser's known-name path), `acas-symplex/src/to_tree.rs`.
- Keep the 14 names exactly as printed and make them known, case-sensitive function names in every mode (no lower-case alias,
  so no collision with `s·i`, `e·i`, `l·i`; `zeta` stays a Greek name, `names.rs:129`). Arity 1 except `Beta`,
  `KroneckerDelta`, `Polygamma` (2).
- **Tests first:** each name parses to one `Fn` in both input modes and prints back identically; `simplify
  sum(1/n^3,n,1,inf)` prints `Zeta(3)`, which parses to the same tree; `approximate Zeta(3)` = 1.202056903; `Si`, `Zeta` map to
  their `ExprTree` variants, the rest to `Apply`; a guard test compares the names `from_tree.rs` can emit with the known names.

### P12b.5 Dot product after a number and a space
- **Scope:** `acas-expr/src/lexer.rs` `dot_is_product` (`lexer.rs:152-157`). **Parallel** with P12b.2 and P12b.3.
- **Tests first** (`parse_dot.rs`): `[[1,2],[3,4]]^-1 . [5,6]` → `[-4, 9/2]`; `2 . [1,2]` → `[2,4]`; `2.5 . [1,2]` → `[5/2, 5]`; `2.[1,2]` and `2.5.[1,2]` stay errors (Derive refuses both); `1.5`, `.5`
  unchanged. **Implementation:** a `.` after a number token with whitespace before it and no digit after it is the product (the
  rule stays a guess until the P12b.0 Derive check on how Derive reads it).

### P12b.6 Phase check (Claude)
`just ci`, `just doc`, `just mcp-smoke`, `just test-slow`; replay `r4-ch1-2-4.txt`, `r4-ch5-6.txt`, `r4-ch6-7.txt`,
`r4-special-names.txt` and the old scenario files; only the intended lines change. Update the replay note and the plan status.

## Status (2026-12-15)
All steps done: P12b.1 `ops/integers.rs`; P12b.2 `constant_integer` in `ops/factor.rs`; P12b.3 the spike found that declaring the unknown real
makes symplex solve one `abs` (the complex declaration made it a circle), so `solve_equation` keeps the unknown real for exactly one `abs` in the
real domain and checks each root against the equation (a numeric root that fails is dropped, any other failure is an echo); P12b.4 `SPECIAL_FUNCTIONS`
and all 14 names map to their `ExprTree` variants in `to_tree.rs` (the plan's "the rest to `Apply`" was not needed: the variants evaluate);
P12b.5 `dot_is_product` takes the dot's leading whitespace. Replay and docs: see the research note's Phase 12b follow-up.

## Order
P12b.0 → P12b.1 (first: shares `engine.rs`) → P12b.4; P12b.2, P12b.3, P12b.5 in parallel with them (disjoint files) → P12b.6.

## Later (no plan yet)

Phase 13 book blockers (session `digits`, large-number printing, improper integrals, `Piecewise` for `x^n`/`r^n`, `declare`
intervals, `solve(…)`/`iterate` forms, numeric roots) and Phase 14 (complex elementary functions, inverse-trig compositions).
