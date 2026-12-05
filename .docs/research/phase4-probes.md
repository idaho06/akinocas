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

## P4.11, P4.13, P4.19 fallback probes (2026-12-05)

**Status:** **Unverified** until the steps' tests pin it. These are symplex 0.60.1 calls on
`Ex` values built directly, not yet through our pipeline.

### Expand with respect to chosen variables (P4.11)

symplex has no "expand with respect to" call. `ExpandOpts` (`expand_with`) chooses *which
rewrites* run (mul, multinomial, power base/exp, log, trig), not which variables. Measured on
`(a + b)^2·(x + 1)`:

| Call | Result |
|---|---|
| `expand()` | `2*a*b*x + x*a^2 + x*b^2 + a^2 + 2*a*b + b^2` |
| `expand().collect(x)` | `a^2 + 2*a*b + b^2 + x*(a^2 + 2*a*b + b^2)` |
| `expand_with(none().with_mul(true))` | `x*(a + b)^2 + (a + b)^2` |

Derive's exact behaviour with a variable chosen is not in derive-reference.md (only "Enter means
all"). **Conclusion:** take the plan's fallback. Expand ignores `vars` and expands fully, and
the capability notes it. A Derive check (Expand `(a + b)^2·(x + 1)`, choosing `x`) can settle it
later.

### Factor raDical / Complex from the roots (P4.13)

`Ex::factor_extension(&var, &[ext…])` works when the extension is the radicals in the roots, plus
`i_unit()` for Complex. The variable must be undeclared or complex for `solve` to return complex
roots. With the variable real, `x^2 + 2` has no roots.

| Input | Roots (complex variable) | Extension | Result |
|---|---|---|---|
| `x^2 − 2` | `±sqrt(2)` | `[√2]` | `(x + sqrt(2))*(x - sqrt(2))` |
| `x^2 + 2` | `±sqrt(2)*I` | `[√2]` / `[√2, i]` | unchanged / `(x - sqrt(2)*I)*(x + sqrt(2)*I)` |
| `x^4 − 4` | `±√2`, `±√2·i` | `[√2]` / `[√2, i]` | `(x^2 + 2)(x + √2)(x − √2)` / fully split |
| `x^4 + 1` | four `±½√2 ± ½√2·i` | `[√2]` / `[√2, i]` | `(x^2 − x√2 + 1)(x^2 + x√2 + 1)` / `1/16*(2x + √2 − √2·I)*…` (4 factors) |
| `x^2 − x − 1` | `½ ± ½√5` | `[√5]` | `1/4*(2*x + sqrt(5) - 1)*(2*x - sqrt(5) - 1)` |
| `x^3 − 2` | `cbrt 2`, two complex | `[∛2]` / `[∛2, √3, i]` | `(x − ∛2)(x^2 + x∛2 + 2^(2/3))` / **unchanged** (field degree 12 > symplex's limit of 8) |
| `x^5 − x − 1` | `RootOf(…)` | any | unchanged (echo, as Derive) |

**Conclusions:**
- Both amounts are feasible, so the plan's main path holds.
- For each irreducible factor, P4.13 declares the variable complex for `solve` and collects the
  `sqrt(n)` subterms of the roots, plus `I` for Complex.
- Cube and higher roots go only into a Radical extension. Past the field-degree limit symplex
  echoes, which is the honest result.
- Open for P4.13's test commit (owner): symplex pulls a rational content in front
  (`1/4*(2x + √5 − 1)(…)`, `1/16*…`). Derive's form for these rows is unknown, so either we keep
  it or we propose monic factors.

### Branch Any (P4.19)

Forced power denesting `Ex::powdenest(true)` gives Any's `√(x²)` → `x`, but **only on an
undeclared (complex) symbol**. With the symbol declared real, the conversion already makes
`abs(x)`, and forcing keeps `abs(x)`.

| Input (undeclared symbols) | `simplify()` | `powdenest(true)` |
|---|---|---|
| `sqrt(x^2)` | `sqrt(x^2)` | `x` |
| `(x^3)^(1/3)` | `cbrt(x^3)` | `x` |
| `sqrt(x^2*y^2)` | `sqrt(x^2*y^2)` | `x*y` |
| `sqrt(4*x^2)` | `sqrt(4*x^2)` | `2*x` |
| `ln(exp(x))` | `ln(exp(x))` | `ln(exp(x))` (not a power) |

Numbers: `(−8)^(1/3)` stays `cbrt(-8)` under both `simplify` and `powdenest(true)`.
`Ex::real_root(3)` on `−8` gives `−2`, as Real does.

**Conclusions:** Any is feasible, so P4.19 is a test and feat step, not docs only. Any runs
`powdenest(true)` in a context where the variables are not yet declared. It converts back to our
AST, then runs the normal declared Simplify, and uses Real's `real_root` for numeric radicals
(check 4: `(−8)^(1/3)` → `−2`, `√(x²)` → `x`).
