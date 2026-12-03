# Spike S6 — symplex: relations, zero test and command options

- **Date:** 2026-12-03
- **symplex version:** `=0.60.1`; toolchain 1.100.
- **Code:** `spikes/s6-relations/` — run with `just spike s6-relations` (release build). It reuses
  the S1 AST and converter through `#[path]` modules. The full output is in the appendix.
- **Verdict: PASS.** Item 1 works with a workaround in `acas-symplex` (split the sides in our AST).
  Item 2 works with no unsound answer in 37 pairs. Item 3 gives the option subset in §4.

## 1. Simplify on a relation keeps it as typed (ADR 0018 item 2)

The relations were built in our AST, as `acas-expr` hands them over, so nothing was evaluated
before the probe.

- **The whole relation in symplex collapses.** `from_tree` already evaluates each side
  (`38*42 = 1596` → `1596 == 1596`), and `Ex::simplify` (also `BoolEx::simplify` after `parse_bool`)
  then decides it: `True` or `False`. This happens for every relation it can decide (9 of 12 rows).
  `from_tree` also turns `x <= x+1` into `x + 1 >= x` (S1).
- **Workaround (decided by the data, Proposed for the owner):** `acas-symplex` never sends a
  relation to Simplify. It takes the two sides from our AST, converts and simplifies each one, and
  rebuilds the relation with the head the user typed. Results: `1596 = 1596`, `1596 = 1600`,
  `1596 < 1600`, `x <= x + 1`, `1 = 1`; every simplified side converts back to our AST exactly.
- `symplex::eq::Equation::simplify` does the same for `=` only, so the adapter does not need it.
- The same rule applies to the other side-wise commands (Expand, Factor, Approximate on a relation).

## 2. Zero test for Check (ADR 0018 item 3)

symplex has a three-valued test, which is what ADR 0018 asks for:

- `Ex::equals(&Ex) -> Option<bool>`: `Some(true)` proved equal, `Some(false)` proved different
  wherever both are defined, `None` unknown.
- `Equation::is_identity() -> Option<bool>`: like `equals`, but also answers `Some(false)` when the
  equation fails at a test point (six fixed points in the symbols' declared domains).
- `(l − r).simplify().is_zero()` gave the same answer as `equals` in every row, so it adds nothing.

**Verdict rule (Proposed):**

| symplex | Check verdict |
|---|---|
| `equals` or `is_identity` is `Some(true)` | **true** (for free variables: "true for all values") |
| `equals` is `Some(false)` | **false**; the entry shows both simplified sides |
| `is_identity` is `Some(false)` | **unknown: depends on x** (not true for every value) |
| otherwise | **unknown: could not decide** |

Results on 37 pairs (numbers, polynomials, rationals, trig, log/exp, radicals, with and without
assumptions):

- **35 as expected, 0 unsound.**
- `1/x = 1/(x+1)` (never true) gives "depends on x": weaker than "false", still true.
- `(1/x + 1/y)/(x + y) = 1/(x*y)` gives "could not decide" (the simplifier weakness S1 found).
- Assumptions work: `ln(a*b) = ln a + ln b` is "depends on a, b" by default and **true** with
  `a, b` positive; `sqrt(x^2) = |x|` is true with `x` real; `ln(exp x) = x` likewise.
  A symbol declared with `Context::symbol_with` is picked up by a later `parse` in the same context,
  so the adapter declares the session's variable declarations first, then converts.
- `(-8)^(1/3) = -2` is **false**: symplex uses the principal (complex) cube root. Correct, but a
  surprise for a school user; see the branch option below.
- Time: 0–56 ms per pair (`gamma(1/3)*gamma(2/3)` is the slowest).

## 3. Other findings

- `parse_bool("38*42 < 1600").simplify()` gives `True`, as in §1: symplex decides relations whenever
  it can, so Check could also use it for inequalities between numbers. Not needed for v1.
- `trig_combine` on `sin x cos y + cos x sin y` returns `1/2*sin(x - y) + 1/2*sin(-x + y) +
  sin(x + y)`: correct, not tidied. Phase 4 should check whether a following `simplify` cleans it.
- Partial fractions print `-1/2*x^(-2)`: the presentation pass (S1 §6) turns this into `-1/(2x^2)`.

## 4. Command options symplex can back (ADR 0019)

| Command option | Value | symplex call | Result |
|---|---|---|---|
| Factor level | trivial | `factor_terms()` | works (`7x + 21z − 35y` → `7·(x − 5y + 3z)`) |
| | squarefree | `sqf_list(x)` | works (`(x^2 − 4)·(x^2 − 1)^2`) |
| | rational | `factor(x)`, `factor_all()` | works (`x^4 − 4` → `(x^2 − 2)(x^2 + 2)`) |
| | radical | `factor_extension(x, &[sqrt 2])` | works **only with the extension given**: with `[]` it does not find `sqrt 2` itself |
| | complex | `factor_extension(x, &[i·sqrt 2])` | same: `[I]` alone does not split `x^2 + 2`; `[I]` splits `x^2 + 1` |
| Expand | all | `expand()` | works, also `exp(a+b)` → `exp(a)exp(b)` |
| | trig | `expand_trig()` | works (`sin 2x`, `sin(x+y)`) |
| | log | `expand_log()` | only with positive symbols; `expand_log_with(true)` forces it |
| Simplify trig form | auto | `simplify()` | keeps `sin(2x)`; turns `2 sin x cos x` into `sin(2x)` |
| | expand | `expand_trig()` | works |
| | collect | `trig_combine()` | works, result sometimes untidy (§3) |
| Approximate | digits | `eval_decimal(n)` | works (S1) |
| Branch | principal | default; exact form via `expand_complex()` | `(-8)^(1/3)` → `1 + sqrt(3)*I` (plain `simplify()` leaves `cbrt(-8)`); `x^3 + 8 = 0` gives `−2, 1 ± √3·i`, as Derive does |
| | real | `real_root(n)`, `real_roots(x)`, or solve with `x` declared real | works: `-2`, `[-2]`, `[-2]` |
| Partial fractions | — | `partial_fractions(x)` | works over the rationals (`1/(x^2+1)` unchanged) |
| Solve inequality | — | `BoolEx::solve_for(x)` | works for `|3x+2| > 5` and `x^2 − 4 < 0`; **fails** for `k·x < 12`, even with `k` declared positive |

## 5. Implications

For **`acas-symplex` (Phase 2/4)** — Proposed:

- Relations: per-side commands split the relation in our AST (§1); Check uses the verdict rule of §2.
- Declare the session's variable declarations with `symbol_with` before converting.
- Factor levels radical and complex need the adapter to supply the extension. A simple way: find the
  roots of each irreducible rational factor (`solve`) and pass the radicals they contain. Phase 4
  probes this (start with quadratic factors).
- Branch: Simplify must call `expand_complex()` on roots of negative numbers to show Derive's exact
  principal value; Real uses `real_root` and real symbols in Solve.
- Solving inequalities with a parameter is out of reach for v1; the solve form reports symplex's
  error. Equation arithmetic already refuses multiplying an inequality by a symbol (ADR 0018).

## 6. Owner decisions (2026-12-03)

General rule: mimic Derive's behaviour as much as possible (ADR 0020).

1. Simplify on a relation works side by side, as proposed in §1.
2. Check appends a Derive-style entry: `true`, `false`, or the relation echoed unchanged. The
   reason goes to the status line.
3. Factor offers Derive's five amounts (Trivial, Squarefree, Rational, raDical, Complex), default
   **Rational**. The probes for Trivial and Squarefree were added to the spike after this decision.
4. The default branch is **Principal**, as Derive shows: `(-8)^(1/3)` → `1 + √3·î` and `x^3 = −8`
   → `−2, 1 ± √3·î` (the owner's screenshot of a real Derive).

## Appendix — spike output

### Output: Spike S6 — symplex 0.60.1 relations, zero test, options (release build)

#### 1. Simplify on a relation (ADR 0018 item 2)

| typed | A: from_tree(relation) | B: A.simplify() | C: per side, rebuilt by us | sides trip back | D: Equation::simplify | ms |
|---|---|---|---|---|---|---|
| `38*42 = 1596` | `1596 == 1596` (relation) | `True` (**collapsed**) | `1596 = 1596` | ok | `1596 = 1596` | 0 |
| `38*42 = 1600` | `1596 == 1600` (relation) | `False` (**collapsed**) | `1596 = 1600` | ok | `1596 = 1600` | 0 |
| `2+3 = 7` | `5 == 7` (relation) | `False` (**collapsed**) | `5 = 7` | ok | `5 = 7` | 0 |
| `x+x = 2x` | `2*x == 2*x` (relation) | `True` (**collapsed**) | `2*x = 2*x` | ok | `2*x = 2*x` | 0 |
| `x^2-1 = (x-1)(x+1)` | `x^2 - 1 == (x - 1)*(x + 1)` (relation) | `True` (**collapsed**) | `x^2 - 1 = x^2 - 1` | ok | `x^2 - 1 = x^2 - 1` | 2 |
| `2x+3 = 11` | `2*x + 3 == 11` (relation) | `2*x + 3 == 11` (relation) | `2*x + 3 = 11` | ok | `2*x + 3 = 11` | 1 |
| `38*42 < 1600` | `1600 > 1596` (relation) | `True` (**collapsed**) | `1596 < 1600` | ok | - | 0 |
| `38*42 > 1600` | `1596 > 1600` (relation) | `False` (**collapsed**) | `1596 > 1600` | ok | - | 0 |
| `x <= x+1` | `x + 1 >= x` (relation) | `x + 1 >= x` (relation) | `x <= x + 1` | ok | - | 0 |
| `x != 0` | `x != 0` (relation) | `x != 0` (relation) | `x != 0` | ok | - | 0 |
| `sqrt(8) >= 2` | `2*sqrt(2) >= 2` (relation) | `True` (**collapsed**) | `2*sqrt(2) >= 2` | ok | - | 1 |
| `sin(x)^2+cos(x)^2 = 1` | `sin(x)^2 + cos(x)^2 == 1` (relation) | `True` (**collapsed**) | `1 = 1` | ok | `1 = 1` | 5 |

#### 2. Zero test for Check (ADR 0018 item 3)

| group | lhs | rhs | assumptions | equals | is_identity | is_zero(simplify(l−r)) | verdict | expected | judgement | ms |
|---|---|---|---|---|---|---|---|---|---|---|
| number | `38*42` | `1596` |  | T | T | T | true | true | ok | 0 |
| number | `38*42` | `1600` |  | F | F | F | false | false | ok | 0 |
| number | `175` | `615` |  | F | F | F | false | false | ok | 0 |
| number | `1/3 + 1/6` | `1/2` |  | T | T | T | true | true | ok | 0 |
| number | `pi` | `22/7` |  | F | F | F | false | false | ok | 0 |
| number | `sqrt(8)` | `2*sqrt(2)` |  | T | T | T | true | true | ok | 0 |
| number | `sqrt(2) + sqrt(3)` | `sqrt(5 + 2*sqrt(6))` |  | T | T | T | true | true | ok | 1 |
| number | `exp(I*pi)` | `-1` |  | T | T | T | true | true | ok | 0 |
| number | `gamma(1/3)*gamma(2/3)` | `2*pi/sqrt(3)` |  | T | T | T | true | true | ok | 22 |
| number | `(-8)^(1/3)` | `-2` |  | F | F | F | false | false | ok | 1 |
| poly | `(x+1)^2` | `x^2 + 2*x + 1` |  | T | T | T | true | true | ok | 0 |
| poly | `(a+b)^3` | `a^3 + 3*a^2*b + 3*a*b^2 + b^3` |  | T | T | T | true | true | ok | 1 |
| poly | `(x+1)^2` | `x^2 + 1` |  | ? | F | ? | not always | not always | ok | 3 |
| poly | `x` | `x + 1` |  | F | F | F | false | false | ok | 0 |
| poly | `2*x + 3` | `11` |  | ? | F | ? | not always | not always | ok | 1 |
| rational | `(x^2 - 1)/(x - 1)` | `x + 1` |  | T | T | T | true | true | ok | 3 |
| rational | `(1/x + 1/y)/(x + y)` | `1/(x*y)` |  | ? | ? | ? | unknown | true | weak | 9 |
| rational | `1/(x-1) - 1/(x+1)` | `2/(x^2 - 1)` |  | T | T | T | true | true | ok | 8 |
| rational | `1/x` | `1/(x+1)` |  | ? | F | ? | not always | false | ok (weaker) | 12 |
| trig | `sin(x)^2 + cos(x)^2` | `1` |  | T | T | T | true | true | ok | 17 |
| trig | `sin(2*x)` | `2*sin(x)*cos(x)` |  | T | T | T | true | true | ok | 15 |
| trig | `tan(x)` | `sin(x)/cos(x)` |  | T | T | T | true | true | ok | 22 |
| trig | `cos(2*x)` | `1 - 2*sin(x)^2` |  | T | T | T | true | true | ok | 20 |
| trig | `sin(x + y)` | `sin(x)*cos(y) + cos(x)*sin(y)` |  | T | T | T | true | true | ok | 20 |
| trig | `sin(x)` | `cos(x)` |  | ? | F | ? | not always | not always | ok | 10 |
| trig | `sin(x)^2` | `1` |  | ? | F | ? | not always | not always | ok | 21 |
| log | `ln(a*b)` | `ln(a) + ln(b)` |  | ? | F | ? | not always | not always | ok | 15 |
| log | `ln(a*b)` | `ln(a) + ln(b)` | a Positive, b Positive | T | T | T | true | true | ok | 7 |
| log | `exp(a + b)` | `exp(a)*exp(b)` |  | T | T | T | true | true | ok | 2 |
| log | `exp(ln(x))` | `x` |  | T | T | T | true | true | ok | 1 |
| log | `ln(exp(x))` | `x` |  | ? | F | ? | not always | not always | ok | 5 |
| log | `ln(exp(x))` | `x` | x Real | T | T | T | true | true | ok | 0 |
| radical | `sqrt(x^2)` | `x` |  | ? | F | ? | not always | not always | ok | 4 |
| radical | `sqrt(x^2)` | `abs(x)` |  | ? | F | ? | not always | not always | ok | 5 |
| radical | `sqrt(x^2)` | `abs(x)` | x Real | T | T | T | true | true | ok | 0 |
| radical | `sqrt(x)*sqrt(y)` | `sqrt(x*y)` |  | ? | F | ? | not always | not always | ok | 7 |
| radical | `sqrt(x)*sqrt(y)` | `sqrt(x*y)` | x Positive, y Positive | T | T | T | true | true | ok | 2 |

Summary: {"ok": 35, "ok (weaker)": 1, "weak": 1}

#### 3. Option probes (ADR 0019)

| option | input | call | result | ms |
|---|---|---|---|---|
| factor | `x^2 - 2` | `factor(x)` | `x^2 - 2` | 0 |
| factor | `x^2 - 2` | `factor_extension(x, [])` | `x^2 - 2` | 0 |
| factor | `x^2 - 2` | `factor_extension(x, [sqrt 2])` | `(x + sqrt(2))*(x - sqrt(2))` | 3 |
| factor | `x^2 + 2` | `factor(x)` | `x^2 + 2` | 0 |
| factor | `x^2 + 2` | `factor_extension(x, [I])` | `x^2 + 2` | 1 |
| factor | `x^2 + 2` | `factor_extension(x, [I*sqrt 2])` | `(x - sqrt(2)*I)*(x + sqrt(2)*I)` | 3 |
| factor | `x^2 + 1` | `factor_extension(x, [I])` | `(x - I)*(x + I)` | 1 |
| factor | `x^4 - 4` | `factor(x)` | `(x^2 - 2)*(x^2 + 2)` | 0 |
| factor | `x^4 - 4` | `factor_extension(x, [sqrt 2])` | `(x^2 + 2)*(x + sqrt(2))*(x - sqrt(2))` | 4 |
| factor | `x^4 - 4` | `factor_extension(x, [sqrt 2, I])` | `(x + sqrt(2))*(x - sqrt(2))*(x - sqrt(2)*I)*(x + sqrt(2)*I)` | 27 |
| factor | `x^2*y - y` | `factor_all()` | `y*(x - 1)*(x + 1)` | 0 |
| factor | `7*x + 21*z - 35*y` | `factor_terms() (trivial)` | `7 · (x - 5*y + 3*z)` | 0 |
| factor | `6*x^3 + 9*x^2` | `factor_terms() (trivial)` | `3*x^2 · (2*x + 3)` | 0 |
| factor | `6*x^3 + 9*x^2` | `content_primitive(x)` | `3 · (2*x^3 + 3*x^2)` | 0 |
| factor | `expand((x^2-1)^2*(x^2-4))` | `sqf_list(x) (squarefree)` | `x^6 - 6*x^4 + 9*x^2 - 4 → 1 · (x^2 - 4)^1 · (x^2 - 1)^2` | 0 |
| factor | `expand((x^2-1)^2*(x^2-4))` | `factor(x) (rational)` | `(x - 1)^2*(x + 1)^2*(x - 2)*(x + 2)` | 0 |
| trig | `sin(2*x)` | `simplify()` | `sin(2*x)` | 2 |
| trig | `sin(2*x)` | `expand_trig()` | `2*sin(x)*cos(x)` | 0 |
| trig | `sin(x + y)` | `expand_trig()` | `sin(x)*cos(y) + sin(y)*cos(x)` | 0 |
| trig | `2*sin(x)*cos(x)` | `simplify()` | `sin(2*x)` | 4 |
| trig | `2*sin(x)*cos(x)` | `trig_combine()` | `sin(2*x)` | 0 |
| trig | `sin(x)*cos(y) + cos(x)*sin(y)` | `trig_combine()` | `1/2*sin(x - y) + 1/2*sin(-x + y) + sin(x + y)` | 0 |
| trig | `cos(x)^2 - sin(x)^2` | `trig_combine()` | `cos(2*x)` | 0 |
| trig | `sin(x)^2` | `simplify_trig()` | `sin(x)^2` | 2 |
| branch | `(-8)^(1/3)` | `parse (principal)` | `cbrt(-8)` | 0 |
| branch | `(-8)^(1/3)` | `eval_decimal(15)` | `1 + 1.73205080756888*i` | 1 |
| branch | `(-8)^(1/3)` | `simplify()` | `cbrt(-8)` | 0 |
| branch | `(-8)^(1/3)` | `expand_complex()` | `sqrt(3)*I + 1` | 0 |
| branch | `(-8)^(1/3)` | `expand_complex().simplify()` | `sqrt(3)*I + 1` | 1 |
| branch | `(-1)^(1/2)` | `simplify()` | `I` | 0 |
| branch | `-8` | `real_root(3)` | `-2` | 0 |
| branch | `-8` | `cbrt()` | `cbrt(-8)` | 0 |
| branch | `x^3 + 8` | `solve(x)` | `[-2, sqrt(3)*I + 1, -sqrt(3)*I + 1]` | 1 |
| branch | `x^3 + 8` | `real_roots(x)` | `[-2]` | 0 |
| branch | `x^3 + 8 (x real)` | `solve(x)` | `[-2]` | 1 |
| expand | `(x+1)^3` | `expand()` | `x^3 + 3*x^2 + 3*x + 1` | 0 |
| expand | `ln(a*b)` | `expand_log()` | `ln(a*b)` | 0 |
| expand | `ln(a*b) (a,b > 0)` | `expand_log()` | `ln(a) + ln(b)` | 0 |
| expand | `ln(a*b)` | `expand_log_with(force)` | `ln(a) + ln(b)` | 0 |
| expand | `exp(a + b)` | `expand()` | `exp(a)*exp(b)` | 0 |
| apart | `1/(x^2 - 1)` | `partial_fractions(x)` | `-1/(2*(x + 1)) + 1/(2*(x - 1))` | 0 |
| apart | `(x+1)/(x^2*(x-2))` | `partial_fractions(x)` | `-1/2*x^(-2) - 3/(4*x) + 3/(4*(x - 2))` | 0 |
| apart | `1/(x^2 + 1)` | `partial_fractions(x)` | `1/(x^2 + 1)` | 0 |
| ineq | `abs(3*x + 2) > 5` | `solve_for(x)` | `(-oo, -7/3) ∪ (1, oo)` | 0 |
| ineq | `x^2 - 4 < 0` | `solve_for(x)` | `(-2, 2)` | 0 |
| ineq | `k*x < 12 (k free)` | `solve_for(x)` | `Err: reduce_inequalities could not be computed: could not solve inequality: solve_inequality could not be computed: zero 12/k of -k*x + 12 cannot be located on the real line` | 0 |
| ineq | `k*x < 12 (k > 0)` | `solve_for(x)` | `Err: reduce_inequalities could not be computed: could not solve inequality: solve_inequality could not be computed: zero 12/k of -k*x + 12 cannot be located on the real line` | 0 |
| ineq | `38*42 < 1600` | `parse_bool + simplify` | `True` | 0 |

