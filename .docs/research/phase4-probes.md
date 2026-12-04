# Phase 4 probes — symplex behaviour the engine steps rely on

Short exploratory tests Claude ran before a Phase 4 step's tests (implementation-plan, Phase 4:
"probe step"). Each section stays **Unverified** until a committed test pins it; the step that pins
it updates the label.

## P4.5 Big integers (2026-12-04)

**Status:** pinned by P4.5's tests (`crates/acas-symplex/tests/bigint.rs`; the runaway test in
`crates/acas-app/tests/worker.rs`), 2026-12-04. Both caps are `usize::MAX` in
`crates/acas-symplex/src/context.rs`. Through the worker, `9^9^9` with a 2 s limit gives `Timeout`
after 2.0 s, and the next request works.

**Where the caps are.** symplex 0.60.1 `symplex::config::EvalConfig`, given once per context with
`Context::with_config(EvalConfig { .. })` (`Context::new()` uses the defaults):

| Field | Default | What it stops |
|---|---|---|
| `max_pow_exponent` | 1000 | a numeric power with a larger integer exponent stays `Pow` |
| `max_result_digits` | 5000 | a numeric result with more digits stays unevaluated; this is also the factorial limit (there is no separate one) |
| `max_evalf_precision` | 10,000 bits | numeric evaluation (P4.14, not changed here) |

**Measured** (simplify through our `to_tree` → `simplify` → `from_tree`, release build, Linux):

| Input | Defaults | Both caps `usize::MAX` |
|---|---|---|
| `1000!` (2568 digits) | exact, 3 ms | exact, 3 ms |
| `2^1001` | stays `2^1001` | exact, 302 digits |
| `2^5000`, `10^5001` | stay unevaluated | exact |
| `2^1000000` (301,030 digits) | — | exact, 0.27 s |
| `100000!` (456,574 digits) | stays `100000!` | exact, **7 s** |
| `9^9^9` = `9^387420489` | stays `9^387420489` | **not finished after 20 s** |

**Conclusions (confirmed by the owner in P4.5's commits):**

- Set `max_pow_exponent` and `max_result_digits` to `usize::MAX` in the one place every op gets its
  context. Every integer result is then exact, as in Derive (derive-reference §2a item 6: `1000!`
  in full).
- A runaway like `9^9^9` is stopped by the worker's time limit (P4.3), as ADR 0021 §5 intends.
  `100000!` fits the worker's 1,000,000-character result cap, so it passes.
- Tests use `1000!` and `2^1001` only. `100000!` takes seconds even in release and much longer in
  the debug test build, so it stays out of the normal test run (P4.21's slow tests may add it).

## P4.8 Domain, assumptions and angle unit (2026-12-04)

**Status:** pinned by P4.8's tests (`crates/acas-symplex/tests/settings.rs`), 2026-12-05.
Implemented in `crates/acas-symplex/src/context.rs` (`declare`, `to_radians`). The degrees rule
stays **Unverified** against Derive (check 5).

**Mechanism.** `Context::symbol_with(name, &[Assumption])` declares a symbol by name in a
context, and `Context::from_tree` interns names in the same table, so declaring each free variable
before converting applies the declaration (S6 §2). An undeclared symbol behaves as complex.
Constants (`pi`, `e`, `i`, `inf`) become `ExprTree` constants in `to_tree` and are not symbols.

**Measured** (simplify through our pipeline):

| Input | Undeclared | Real | Positive | Complex |
|---|---|---|---|---|
| `sqrt(x^2)` | `sqrt(x^2)` | `abs(x)` | `x` | `sqrt(x^2)` |
| `ln(exp(x))` | `ln(e^x)` | `x` | `x` | `ln(e^x)` |
| `abs(x)^2` | `abs(x)^2` | `x^2` | `x^2` | `abs(x)^2` |
| `x/abs(x)` | `x/abs(x)` | `x/abs(x)` | `1` | `x/abs(x)` |
| `ln(a*b)` | `ln(a*b)` | `ln(a*b)` | `ln(a*b)` (expanding needs P4.10) | `ln(a*b)` |
| `sin(30*pi/180)` | `1/2` | `1/2` | `1/2` | `1/2` |

- With every free variable real, no Simplify golden row (P2.5b, 38 rows) changes through the
  engine, which works on each side of a relation separately.
- Degrees (P, still **Unverified** against Derive, derive-reference §2b check 5): multiplying each
  trig argument by `pi/180` before converting gives exact values (`sin(30)` → `1/2`). Inverse trig
  results in degrees are not converted back (left for the Derive check).
