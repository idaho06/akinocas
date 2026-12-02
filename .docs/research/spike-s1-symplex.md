# Spike S1 — symplex round trip and capability matrix

- **Date:** 2026-12-02
- **symplex version:** `=0.60.1` (newest on crates.io on 2026-12-02), MSRV 1.93; toolchain 1.100.0.
- **Code:** `spikes/s1-symplex/` — run with `just spike s1-symplex` (release build). The full output is
  reproduced in the appendix.
- **Verdict: PASS.** The AST round trip works through `ExprTree`, and every v1 command has a working
  symplex call (all 17 command families in the table below, 100%). ADR 0002 stands.

## 1. How to talk to symplex (corrects earlier research)

- `ExprNode` is **not** a supported public type: it lives in a `pub(crate)` module and is reachable only
  through the hidden `__macro_support` path; `ExprId`/`NumId`/`SymbolId` cannot be named from outside.
  The research note (§1.2 "public node enum") and ADR 0002 were wrong on this; both are corrected.
- The supported interchange is **`symplex::tree::ExprTree`**: `Ex::to_tree()` and
  `Context::from_tree(&ExprTree) -> Ex` (for any sort: relations and sets too). It has named variants,
  functions as `Apply { name, args }`, numbers as `Num { numer, denom }` strings, symbols as
  `Symbol { name }`, unevaluated `Derivative`, `Integral`, `DefiniteIntegral`, `Limit`, `Sum`,
  `Product_`, `Series`, relations `Eq_`/`Ne`/`Gt`/`Ge`, and serde support. `Ex: PartialEq`.
- **`acas-symplex` converts our AST ↔ `ExprTree`**; it never needs symplex internals.
- Matrices are a separate type (`symplex::matrix::Matrix`), not expression nodes.

## 2. Round trip (section 1 of the output)

Method: our normal-form AST → `ExprTree` → `Ex` → `ExprTree` → our AST, then once more to `Ex`;
**pass** = the second `Ex` equals the first (fixpoint).

| result | count | notes |
|---|---|---|
| exact (same AST back) | 15 | |
| canonicalized (fixpoint holds, different AST) | 28 | see below |
| matrices, exact entrywise | 3 | |
| unsupported by design | 3 | one-sided limit node, scalar × matrix, `:=` definition |
| lossy | 0 | |

Symplex results → our AST → `Ex` (direction A, every probe result in §3 including matrix entries): all
equal, except two results whose variants the spike converter did not map (`RootOf`, `Si`) — a
converter gap, not a symplex limit.

The plan's text fallback (print symplex result → our parser) is **not needed** (the structural route
works) and **not viable as-is**: symplex `Display` uses its own syntax (`==`, `oo`, `I`, `cbrt(x)`,
`Sum(f, k=1..oo)`, `Derivative(…)`), not our canonical syntax.

What `from_tree` does on the way in (it **evaluates eagerly**):

- Reorders and flattens sums/products; `a−b` → `a + (−1)·b`; `a/b` → `a·b⁻¹`; `sqrt(x)` → `x^(1/2)`;
  `x < 3` → `3 > x`, `x ≤ y` → `y ≥ x` (no `Lt`/`Le` in symplex).
- Folds trivial values: `e^x` → `exp(x)`, `ln(e)` → `1`, `i^2` → `−1`, `0.1+0.2` → `3/10`.
- Decimals become exact rationals (`1.5` → `3/2`); there is no float node.
- `diff(f, x, 2)` is nested `Derivative`s (no order field).

## 3. Capability matrix (sections 2–2b)

Spot-checked by hand against known answers: ∫x·eˣ, ∫1/(x²+1), ∫e^(−x²), ∫₀¹x², Gaussian integral,
lim sin x/x, lim (1+1/x)ˣ, ±∞ one-sided limits of 1/x, Σ1/k² = π²/6, Σk², ∏k = n!, ∏(1+1/k) = n+1,
roots of x²−5x+6, 3×3 determinant (−3), 2×2 symbolic inverse, eigenvalues/vectors of [[2,1],[1,2]],
rref, [[1,1],[0,1]]³. No wrong answer found. Timings: release build, one thread per probe.

| v1 command | symplex call | result shape | status |
|---|---|---|---|
| simplify | `Ex::simplify()` | `Ex` | works; weak on some rational forms (`(1/x+1/y)/(x+y)`, `((x+1)^12−(x−1)^12)/x` unchanged) |
| expand | `Ex::expand()` | `Ex` | works |
| factor | `factor(&var)`, `factor_all()` | `Ex` | works |
| solve | `solve(&var)` (expression = 0) | `Result<Vec<Ex>>` | works; degree ≥ 5 gives `RootOf(p, k)`; trig gives principal solutions only (`sin x = 1/2` → π/6, 5π/6) |
| solve system | `polysys::solve_system_ex(&eqs, &vars)` | `Result<Vec<Vec<Ex>>>` | works |
| substitute | `subs(&old, &new)`, `subs_map` | `Ex` | works (simultaneous, one pass) |
| approximate | `eval_decimal(digits)` | `Result<String>` | works, incl. complex (`a + b*i`) and exponent form (`10^40+1/7` → `1e40`); free symbols → `Err`. Also `eval_f64()` |
| differentiate | `diff(&var)`, `diff_n(&var, n)` | `Ex` | works, partial derivatives too |
| integrate | `integrate(&var)`, `try_integrate` | `Ex` / `Result<Ex>` | works (incl. `erf`, `Si`); no closed form → `integrate` returns the unevaluated `Integral(x^x, x)` node (the honest result the architecture expects), `try_integrate` returns `Err("…unevaluated forms")` |
| integrate (def.) | `integrate_definite(&var, &lo, &hi)` | `Ex` | works, incl. infinite bounds |
| limit | `limit`, `limit_left`, `limit_right`, `try_limit` | `Ex` | works; a two-sided limit that does not exist stays `Limit(…)` unevaluated |
| Taylor | `series(&var, &point, order)` | `Ex` | works; **`order` is exclusive**: terms with exponent `< order` (remainder `O((x−p)^order)`), so `series(x, 0, 5)` of eˣ ends at x⁴. Our `Taylor [f, x, p, n]` (degree n) maps to `order = n + 1` |
| sum | `summation(&k, &lo, &hi)` | `Ex` | works, incl. ∞ |
| product | `product_over(&k, &lo, &hi)` | `Ex` | works |
| det / inverse / transpose | `Matrix::{det, inv, transpose}` | `Result<Ex>`, `Result<Matrix>`, `Matrix` | works, symbolic too; singular → `Err` |
| eigenvalues / eigenvectors | `Matrix::{eigenvals, eigenvects}` | `Result<Vec<Ex>>`, `Result<Vec<(Ex, usize, Vec<Matrix>)>>` | works |
| rref | `Matrix::rref` | `(Matrix, Vec<usize>)` | works |
| matrix arithmetic | `Matrix::{add, matmul, scale, powi}` (also `+`/`*` operators) | `Result<Matrix>` / `Matrix` | works; shape mismatch → `Err` |

## 4. Time limits and cancellation (section 3)

- Checked in symplex's API snapshot (`api/public.txt`): `symplex::Budget` is public, but its only
  public consumers are `linprog::LpProblem::with_budget` and the `certificates` options; **no**
  simplify/integrate/solve/limit call accepts one. The only other knobs are work caps, not time
  limits: `SimplifyOpts::max_iterations`, `EvalConfig::{max_evalf_precision, max_pow_exponent,
  max_result_digits}`. Per the source, the calculus engines have fixed internal caps and return
  `SymplexError::BudgetExhausted`; **this error was not observed at runtime** in the spike. There is no
  cancellation mechanism (no cancel flag in the source).
- No probe came close to the 5 s timeout: the slowest was expanding `(x+y+z+1)^25` (3,276 terms) in
  54 ms; a hard Gruntz limit took 17 ms. The whole spike runs in ~0.2 s.
- Consequence for ADR 0011: the only cancel routes are abandoning the worker thread or running the
  engine in a child process. S2 must construct genuinely slow inputs (none found here) and measure.

## 5. Definitions (section 4)

- Variables (`a := 3`): `subs`/`subs_map`. Chained definitions (`a := b+1`, `b := 2`) need repeated
  substitution until a fixpoint (one `subs_map` pass leaves `b`).
- User functions (`f(x) := x^2+1`): symplex's `subs` only matches the literal node `f(2y+1)`, not the
  pattern `f(x)`. **Expand user-function calls in our own AST** (substitute parameters into the body,
  recursively, latest definition wins), then convert. Works for nested definitions (`g` using `f`);
  undefined functions stay as `Apply` nodes (`h(x)`).
- Recursion guard needed (`f(x) := f(x)+1`) — not probed; P (adapter): depth limit + error.

## 6. Implications

For **P1.1 (`Head` set and numbers)** — Proposed:

- Keep `Int(BigInt)`, `Rational(BigRational)`, and **`Decimal`** for approximate results
  (`eval_decimal` returns decimal strings, possibly in exponent form `1e40`; complex results come as
  `a + b*i` text to be parsed).
- `Builtin` must cover more than the typed functions: results contain `erf`, `Si`, `RootOf(p, k)`,
  `Gamma`, `LambertW`, … → `Builtin(name)` with arbitrary arity (children kept), not a closed enum, or
  `Opaque` must keep its children. Unknown variants must never drop arguments.
- `Lt`/`Le` stay ours (symplex returns `Gt`/`Ge` with swapped sides — the adapter can swap back for
  display); `Sub`/`Div`/`Sqrt` stay ours for presentation.
- `Diff` order, `Limit` direction and `Taylor` degree live in our AST; the adapter maps order →
  nested derivatives (or `diff_n`), direction → `limit_left/right`, degree n → `series(…, n + 1)`.

For **`acas-symplex` (Phase 2/4)**:

- Convert at command time only (from_tree simplifies eagerly; never use it to display typed input).
- A **presentation pass** on results: `a + (−1)·b` → `a − b`, `a·b⁻¹` → `a/b`, `x^(1/2)` → `sqrt(x)`,
  `3 > x` → `x < 3`, nested derivatives → `Diff(f, x, n)`, sensible term order.
- Commands map to the calls in §3; `EngineResponse` needs shapes: single expression, list of solutions,
  list of solution tuples, matrix, (matrix, pivots), eigen triples, decimal text, error.
- Matrices: scalar × matrix and matrix arithmetic must be done by the adapter with symplex `Matrix`
  ops (`add`, `matmul`, `scale`, `powi` — probed, they work), not by converting a mixed AST.

Other:

- License check: `cargo deny check` on the spike with our `deny.toml` passes (one warning: three `syn`
  versions).
- Clean release build of the spike (symplex + deps): **1 min 30 s** on the dev machine (S4 measures
  properly).

## Appendix — spike output

### Output: Spike S1 — symplex 0.60.1 (release build)

#### 1. Round trip: our AST -> ExprTree -> Ex -> ExprTree -> our AST

| group | input | symplex Display | back to our AST | from_tree canon.? | class |
|---|---|---|---|---|---|
| poly | `x^2 + 2*x + 1` | `x^2 + 2*x + 1` | `Add(1, Pow(x, 2), Mul(2, x))` | yes | **canonicalized** |
| poly | `3*x*y - y^3` | `-y^3 + 3*x*y` | `Add(Mul(Neg(1), Pow(y, 3)), Mul(3, x, y))` | yes | **canonicalized** |
| poly | `(x + 1)*(x - 1)` | `(x - 1)*(x + 1)` | `Mul(Add(Neg(1), x), Add(1, x))` | yes | **canonicalized** |
| poly | `-x + 5` | `-x + 5` | `Add(5, Mul(Neg(1), x))` | yes | **canonicalized** |
| poly | `a*x^2 + b*x + c` | `a*x^2 + b*x + c` | `Add(c, Mul(a, Pow(x, 2)), Mul(b, x))` | yes | **canonicalized** |
| number | `1/2*x` | `1/2*x` | `Mul(1/2, x)` | yes | **canonicalized** |
| number | `3/4 (rational literal)` | `3/4` | `3/4` | no | **exact** |
| number | `-7` | `-7` | `Neg(7)` | yes | **exact** |
| number | `2^100 literal` | `1267650600228229401496703205376` | `1267650600228229401496703205376` | no | **exact** |
| number | `1.5 (decimal)` | `3/2` | `3/2` | no | **canonicalized** |
| number | `0.1 + 0.2` | `3/10` | `3/10` | yes | **canonicalized** |
| rational | `1/(x + 1)` | `1/(x + 1)` | `Pow(Add(1, x), Neg(1))` | yes | **canonicalized** |
| rational | `(x^2 - 1)/(x - 1)` | `(x^2 - 1)/(x - 1)` | `Mul(Pow(Add(Neg(1), x), Neg(1)), Add(Neg(1), Pow(x, 2)))` | yes | **canonicalized** |
| rational | `x/y/2` | `x/(2*y)` | `Mul(1/2, x, Pow(y, Neg(1)))` | yes | **canonicalized** |
| trig | `sin(x)^2 + cos(x)^2` | `sin(x)^2 + cos(x)^2` | `Add(Pow(sin(x), 2), Pow(cos(x), 2))` | no | **exact** |
| trig | `tan(2*x)` | `tan(2*x)` | `tan(Mul(2, x))` | no | **exact** |
| trig | `atan(1/x)` | `atan(1/x)` | `atan(Pow(x, Neg(1)))` | yes | **canonicalized** |
| explog | `exp(x)*ln(x)` | `exp(x)*ln(x)` | `Mul(exp(x), ln(x))` | no | **exact** |
| explog | `e^x` | `exp(x)` | `exp(x)` | yes | **canonicalized** |
| explog | `ln(e)` | `1` | `1` | yes | **canonicalized** |
| radical | `sqrt(2)` | `sqrt(2)` | `Pow(2, 1/2)` | yes | **canonicalized** |
| radical | `sqrt(x^2 + 1)` | `sqrt(x^2 + 1)` | `Pow(Add(1, Pow(x, 2)), 1/2)` | yes | **canonicalized** |
| radical | `x^(1/3)` | `cbrt(x)` | `Pow(x, 1/3)` | yes | **canonicalized** |
| misc | `abs(x - 3)` | `abs(x - 3)` | `abs(Add(Neg(3), x))` | yes | **canonicalized** |
| misc | `n!` | `n!` | `Factorial(n)` | no | **exact** |
| const | `pi/2` | `1/2*pi` | `Mul(1/2, pi)` | yes | **canonicalized** |
| const | `i^2` | `-1` | `Neg(1)` | yes | **canonicalized** |
| const | `inf` | `oo` | `inf` | no | **exact** |
| relation | `x^2 = 4` | `x^2 == 4` | `Eq(Pow(x, 2), 4)` | no | **exact** |
| relation | `x < 3` | `3 > x` | `Gt(3, x)` | no | **canonicalized** |
| relation | `x <= y` | `y >= x` | `Ge(y, x)` | no | **canonicalized** |
| relation | `x != 0` | `x != 0` | `Ne(x, 0)` | no | **exact** |
| relation | `(x = 1) + 2  (relation inside expr)` | `(x == 1) + 2` | `Add(2, Eq(x, 1))` | yes | **canonicalized** |
| call | `f(x)` | `f(x)` | `call:f(x)` | no | **exact** |
| call | `g(x, y) + f(2*x)` | `f(2*x) + g(x, y)` | `Add(call:f(Mul(2, x)), call:g(x, y))` | yes | **canonicalized** |
| calculus | `diff(x^3, x, 1)` | `Derivative(x^3, x)` | `Diff(Pow(x, 3), x, 1)` | no | **exact** |
| calculus | `diff(sin(x), x, 2)` | `Derivative(Derivative(sin(x), x), x)` | `Diff(Diff(sin(x), x, 1), x, 1)` | no | **canonicalized** |
| calculus | `int(x*e^x, x)` | `Integral(x*exp(x), x)` | `Integral(Mul(x, exp(x)), x)` | yes | **canonicalized** |
| calculus | `int(x^2, x, 0, 1)` | `Integral(x^2, x, 0, 1)` | `Integral(Pow(x, 2), x, 0, 1)` | no | **exact** |
| calculus | `lim(sin(x)/x, x, 0)` | `Limit(sin(x)/x, x, 0)` | `Limit(Mul(Pow(x, Neg(1)), sin(x)), x, 0)` | yes | **canonicalized** |
| calculus | `lim(1/x, x, 0, right)` | `—` | `one-sided Limit node (no direction in ExprTree)` | - | **unsupported** |
| calculus | `sum(1/k^2, k, 1, inf)` | `Sum(k^(-2), k=1..oo)` | `Sum(Pow(k, Neg(2)), k, 1, inf)` | yes | **canonicalized** |
| calculus | `product(k, k, 1, n)` | `Product(k, k=1..n)` | `Product(k, k, 1, n)` | no | **exact** |
| calculus | `taylor(exp(x), x, 0, 5)` | `Series(exp(x), x, 0, 5)` | `Taylor(exp(x), x, 0, 5)` | no | **exact** |
| matrix | `[[1, 2], [3, 4]]` | `[ [1, 2], [3, 4] ]` | `(matrix)` | - | **exact (entrywise)** |
| matrix | `[[a, b], [c, d]]` | `[ [a, b], [c, d] ]` | `(matrix)` | - | **exact (entrywise)** |
| matrix | `[x, y, 1] (vector)` | `[[x, y, 1]]` | `(matrix)` | - | **exact (entrywise)** |
| matrix | `2*[[1, 0], [0, 1]] (scalar × matrix)` | `—` | `matrix/vector inside an expression` | - | **unsupported** |
| define | `f(x) := x^2 + 1` | `—` | `Define is handled by the adapter` | - | **unsupported** |

Summary: {"canonicalized": 28, "exact": 15, "exact (entrywise)": 3, "unsupported": 3}

#### 1b. symplex-produced expressions -> our AST -> Ex

| symplex input | Ex | our AST | Ex equal after trip? |
|---|---|---|---|
| `x^2 - 2*x/3 + 1` | `x^2 - 2/3*x + 1` | `Add(1, Pow(x, 2), Mul(Neg(2/3), x))` | yes |
| `sin(x)/cos(x)` | `sin(x)/cos(x)` | `Mul(Pow(cos(x), Neg(1)), sin(x))` | yes |
| `sqrt(8)*x` | `2*x*sqrt(2)` | `Mul(2, x, Pow(2, 1/2))` | yes |
| `exp(-x^2)` | `exp(-x^2)` | `exp(Mul(Neg(1), Pow(x, 2)))` | yes |
| `(a+b)^(-2)` | `(a + b)^(-2)` | `Pow(Add(a, b), Neg(2))` | yes |
| `2*pi*I` | `2*pi*I` | `Mul(2, pi, i)` | yes |
| `x - y - z` | `x - y - z` | `Add(x, Mul(Neg(1), y), Mul(Neg(1), z))` | yes |
| `1/(1+1/x)` | `1/(1/x + 1)` | `Pow(Add(1, Pow(x, Neg(1))), Neg(1))` | yes |

#### 2. Capability matrix (v1 commands, ADR 0012)

Each probe: own thread, own Context, 5s timeout.

| command | call | input | result shape | output | A-trip | ms |
|---|---|---|---|---|---|---|
| simplify | `simplify()` | `(x^2-1)/(x-1)` | Ex | `x + 1` | ok | 2 |
| simplify | `simplify()` | `sin(x)^2+cos(x)^2` | Ex | `1` | ok | 5 |
| simplify | `simplify()` | `(1/x + 1/y)/(x+y)` | Ex | `(1/x + 1/y)/(x + y)` | ok | 2 |
| expand | `expand()` | `(x+1)^3` | Ex | `x^3 + 3*x^2 + 3*x + 1` | ok | 0 |
| expand | `expand()` | `(x+y)*(x-y)*sin(x+y)` | Ex | `x^2*sin(x + y) - y^2*sin(x + y)` | ok | 0 |
| factor | `factor(&x)` | `x^2-5x+6` | Ex | `(x - 2)*(x - 3)` | ok | 0 |
| factor | `factor_all()` | `x^2*y - y` | Ex | `y*(x - 1)*(x + 1)` | ok | 0 |
| factor | `factor_all()` | `x^4-4` | Ex | `(x^2 - 2)*(x^2 + 2)` | ok | 0 |
| solve | `solve(&x)` | `x^2-5x+6 (=0)` | Result<Vec<Ex>> | `[3, 2]` | ok | 0 |
| solve | `solve(&x)` | `x^2+1 (=0)` | Result<Vec<Ex>> | `[I, -I]` | ok | 0 |
| solve | `solve(&x)` | `x^5-x-1 (=0)` | Result<Vec<Ex>> | `[RootOf(x^5 - x - 1, 0), RootOf(x^5 - x - 1, 1), RootOf(x^5 - x - 1, 2), RootOf(x^5 - x - 1, 3), RootOf(x^5 - x - 1, 4)]` | opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf() | 0 |
| solve | `solve(&x)` | `sin(x)-1/2 (=0)` | Result<Vec<Ex>> | `[1/6*pi, 5/6*pi]` | ok | 1 |
| solve | `solve(&x)` | `a*x+b (=0)` | Result<Vec<Ex>> | `[-b/a]` | ok | 0 |
| solve system | `polysys::solve_system_ex` | `x+y-3, x-y-1 in x,y` | Result<Vec<Vec<Ex>>> | `["2", "1"]` | ok | 0 |
| substitute | `subs(&x, &3)` | `x^2+y` | Ex | `y + 9` | ok | 0 |
| substitute | `subs_map` | `x*y with x->a+1, y->2` | Ex | `2*a + 2` | ok | 0 |
| diff | `diff(&x)` | `x^3*sin(x)` | Ex | `x^3*cos(x) + 3*x^2*sin(x)` | ok | 0 |
| diff | `diff_n(&x, 3)` | `exp(2x)` | Ex | `8*exp(2*x)` | ok | 0 |
| diff | `diff(&y)` | `x^2*y^3 (partial)` | Ex | `3*x^2*y^2` | ok | 0 |
| integrate | `integrate(&x)` | `x*exp(x)` | Ex | `x*exp(x) - exp(x)` | ok | 0 |
| integrate | `integrate(&x)` | `1/(x^2+1)` | Ex | `atan(x)` | ok | 1 |
| integrate | `integrate(&x)` | `exp(-x^2)` | Ex | `1/2*sqrt(pi)*erf(x)` | ok | 1 |
| integrate | `integrate(&x)` | `sin(x)/x` | Ex | `Si(x)` | opaque opaque:Si() | 2 |
| integrate | `try_integrate(&x)` | `x^x (no closed form)` | Result<Ex> | `Err: integrate could not be computed: integral contains unevaluated forms` | - | 11 |
| integrate | `integrate(&x) (no try_)` | `x^x (no closed form)` | Ex | `Integral(x^x, x)` | ok | 11 |
| integrate (def.) | `integrate_definite` | `x^2, 0..1` | Ex | `1/3` | ok | 0 |
| integrate (def.) | `integrate_definite` | `exp(-x^2), -oo..oo` | Ex | `sqrt(pi)` | ok | 0 |
| limit | `limit(&x, &0)` | `sin(x)/x` | Ex | `1` | ok | 1 |
| limit | `limit(&x, &oo)` | `(1+1/x)^x` | Ex | `E` | ok | 0 |
| limit | `limit_right(&x, &0)` | `1/x` | Ex | `oo` | ok | 0 |
| limit | `limit_left(&x, &0)` | `1/x` | Ex | `-oo` | ok | 0 |
| limit | `limit(&x, &0)` | `1/x (two-sided)` | Ex | `Limit(1/x, x, 0)` | ok | 0 |
| taylor | `series(&x, &0, 5)` | `exp(x)` | Ex | `1/24*x^4 + 1/6*x^3 + 1/2*x^2 + x + 1` | ok | 0 |
| taylor | `series(&x, &1, 3)` | `ln(x)` | Ex | `x - 1/2*(x - 1)^2 - 1` | ok | 0 |
| sum | `summation(&k, &1, &oo)` | `1/k^2` | Ex | `1/6*pi^2` | ok | 0 |
| sum | `summation(&k, &1, &n)` | `k^2` | Ex | `1/3*n^3 + 1/2*n^2 + 1/6*n` | ok | 0 |
| product | `product_over(&k, &1, &n)` | `k` | Ex | `n!` | ok | 0 |
| product | `product_over(&k, &1, &n)` | `1+1/k` | Ex | `n + 1` | ok | 0 |
| matrix det | `Matrix::det` | `[[1,2,3],[4,5,6],[7,8,10]]` | Result<Ex> | `-3` | ok | 0 |
| matrix det | `Matrix::det` | `[[a,b],[c,d]]` | Result<Ex> | `a*d - b*c` | ok | 0 |
| matrix inverse | `Matrix::inv` | `[[a,b],[c,d]]` | Result<Matrix> | `[d/(a*d - b*c), -b/(a*d - b*c)] [-c/(a*d - b*c), a/(a*d - b*c)]` | ok | 0 |
| matrix inverse | `Matrix::inv` | `[[1,2],[2,4]] (singular)` | Result<Matrix> | `Err: inv could not be computed: matrix is singular (determinant is zero)` | - | 0 |
| matrix transpose | `Matrix::transpose` | `[[1,x],[y,2]]` | Matrix | `[1, y] [x, 2]` | ok | 0 |
| eigenvalues | `Matrix::eigenvals` | `[[2,1],[1,2]]` | Result<Vec<Ex>> | `[3, 1]` | ok | 0 |
| eigenvalues | `Matrix::eigenvals` | `[[0,-1],[1,0]]` | Result<Vec<Ex>> | `[I, -I]` | ok | 0 |
| eigenvectors | `Matrix::eigenvects` | `[[2,1],[1,2]]` | Result<Vec<(Ex, usize, Vec<Matrix>)>> | `(3, mult 1, [1] [1]); (1, mult 1, [-1] [1])` | ok | 0 |
| rref | `Matrix::rref` | `[[1,2,3],[4,5,6],[7,8,9]]` | (Matrix, Vec<usize>) | `[1, 0, -1] [0, 1, 2] [0, 0, 0] pivots [0, 1]` | ok | 0 |
| matrix add | `Matrix::add` | `[[1,x],[0,1]] + [[a,0],[0,b]]` | Result<Matrix> | `[a + 1, x] [0, b + 1]` | ok | 0 |
| matrix add | `Matrix::add` | `2x2 + 3x3 (shape error)` | Result<Matrix> | `Err: add: invalid argument: cannot add matrices with shapes (2, 2) and (3, 3)` | - | 0 |
| matrix product | `Matrix::matmul` | `[[1,2],[3,4]] · [[x],[y]]` | Result<Matrix> | `[x + 2*y] [3*x + 4*y]` | ok | 0 |
| scalar × matrix | `Matrix::scale` | `k · [[1,2],[3,4]]` | Matrix | `[k, 2*k] [3*k, 4*k]` | ok | 0 |
| matrix power | `Matrix::powi(3)` | `[[1,1],[0,1]]^3` | Result<Matrix> | `[1, 3] [0, 1]` | ok | 0 |

#### 2b. Numeric approximation (eval_decimal(30)) — what an approximate result looks like

| command | call | input | result shape | output | A-trip | ms |
|---|---|---|---|---|---|---|
| approximate | `eval_decimal(30)` | `sqrt(2)` | Result<String> | `1.41421356237309504880168872421` | - | 0 |
| approximate | `eval_decimal(30)` | `pi` | Result<String> | `3.14159265358979323846264338328` | - | 0 |
| approximate | `eval_decimal(30)` | `exp(1)` | Result<String> | `2.71828182845904523536028747135` | - | 0 |
| approximate | `eval_decimal(30)` | `1/3` | Result<String> | `0.333333333333333333333333333333` | - | 0 |
| approximate | `eval_decimal(30)` | `(1+I)^(1/3)` | Result<String> | `1.08421508149135118187966600826 + 0.290514555507251444503813188625*i` | - | 2 |
| approximate | `eval_decimal(30)` | `x+1` | Result<String> | `Err: expression contains free symbol 'x'` | - | 0 |
| approximate | `eval_decimal(30)` | `10^40+1/7` | Result<String> | `1e40` | - | 0 |
| approximate | `eval_f64()` | `sqrt(2)` | ? | `Ok(1.4142135623730951)` | - | 0 |

#### 3. Hard inputs: internal caps (BudgetExhausted) vs time

| command | call | input | result shape | output | A-trip | ms |
|---|---|---|---|---|---|---|
| integrate | `try_integrate(&x)` | `sqrt(1+x^5)` | Result<Ex> | `Err: integrate could not be computed: integral contains unevaluated forms` | - | 0 |
| integrate | `try_integrate(&x)` | `exp(sin(x))*cos(x)^3` | Result<Ex> | `-2*exp(sin(x)) + 2*sin(x)*exp(sin(x)) + (-sin(x)^2 + 1)*exp(sin(x))` | ok | 11 |
| expand | `expand()` | `(x+y+z+1)^25 (term count)` | Ex | `3276 terms` | - | 49 |
| simplify | `simplify()` | `((x+1)^12-(x-1)^12)/x` | Ex | `((x + 1)^12 - (x - 1)^12)/x` | ok | 4 |
| limit | `try_limit(&x, &0)` | `(sin(tan(x))-tan(sin(x)))/x^7` | Result<Ex> | `-1/30` | ok | 16 |
| solve | `solve(&x)` | `x^7 - 3x + 1` | Result<Vec<Ex>> | `[RootOf(x^7 - 3*x + 1, 0), RootOf(x^7 - 3*x + 1, 1), RootOf(x^7 - 3*x + 1, 2), RootOf(x^7 - 3*x + 1, 3), RootOf(x^7 - 3*x + 1, 4), RootOf(x^7 - 3*x + 1, 5), RootOf(x^7 - 3*x + 1, 6)]` | opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf(); opaque opaque:RootOf() | 0 |

#### 4. Definitions

| case | approach | input | output | ms |
|---|---|---|---|---|
| variable a := 3 | symplex subs | `a*x + a^2` | `3*x + 9` | 0 |
| a := b+1, b := 2 (chained) | subs_map once | `a*b` | `2*b + 2` | 0 |
| a := b+1, b := 2 (chained) | subs repeated to fixpoint | `a*b` | `6` | 0 |
| f(x) := x^2+1 | symplex subs on the applied node f(2y+1) | `f(2*y+1)` | `f(2*y + 1) -> (2*y + 1)^2 + 1` | 0 |
| f(x) := x^2+1 | symplex subs of f(x) pattern (expect no match) | `f(2*y+1)` | `f(2*y + 1)` | 0 |
| f(x) := x^2+1, g(x,y) := f(x)*y | our AST: expand calls, then symplex | `f(2y+1)` | `Add(Pow(Add(Mul(2, y), 1), 2), 1)  =>  4*y^2 + 4*y + 2` | 0 |
| f(x) := x^2+1, g(x,y) := f(x)*y | our AST: expand calls, then symplex | `g(t, 3) (g uses f)` | `Mul(Add(Pow(t, 2), 1), 3)  =>  3*t^2 + 3` | 0 |
| f(x) := x^2+1, g(x,y) := f(x)*y | our AST: expand calls, then symplex | `h(x) (undefined)` | `call:h(x)  =>  h(x)` | 0 |
