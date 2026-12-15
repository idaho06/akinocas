# ADR 0055 — Integer functions evaluate, `solve` of one absolute value, printed names read back, a dot after a number

- **Status:** **Decided** (the owner, 2026-12-15; proposed by Claude the same day and implemented in Phase 12b).
- **Date:** 2026-12-15
- **Source:** the fresh replay of *Exploring Derive* ch1–14,
  [research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md](../research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md),
  and the Derive checks 107–110 of [research/derive-reference.md](../research/derive-reference.md) §2j.
- **Plan:** [plans/phase-12b-cheap-evaluations.md](../plans/phase-12b-cheap-evaluations.md).
- **Implementation:** done 2026-12-15 (plan Phase 12b); the replay of the 45 scenario files changed only the intended lines (research note, follow-up of Phase 12b).

## Context

Five inputs where Derive evaluates and AkinoCAS leaves the input as typed or reads it wrongly:

1. `mod(17,5)`, `gcd(84,36)`, `lcm(4,6)`, `comb(10,3)` parse and print but never evaluate (the adapter sends them to symplex as
   an unknown `Apply`).
2. `factor 2^11-1` stays; Derive gives `23*89`. Only a literal integer is factored.
3. `solve abs(x-1)=3` echoes `abs(x - 1) - 3 = 0`; Derive gives `[x=-2,x=4]`.
4. The adapter prints 14 names the input cannot read back (`Beta`, `Ci`, `Digamma`, `DiracDelta`, `Ei`, `Erfc`, `Heaviside`,
   `KroneckerDelta`, `LambertW`, `Li`, `LogGamma`, `Polygamma`, `Si`, `Zeta`); typing `Zeta(3)` reads `Z*e*t*a*3`.
5. `[[1,2],[3,4]]^-1 . [5,6]` is a "malformed number": the lexer refuses a dot after a number.

## Decision

1. **Integer functions evaluate on exact numbers** (check 107), in Simplify and before every other command:
   - `mod(a,b)` is floor modulo: the result has the sign of `b`; `mod(a,0)` is `a`.
   - `gcd` and `lcm` are n-ary (two or more arguments) and never negative; `gcd(0,b)` is `|b|`, `lcm(0,b)` is `0`.
   - `comb(n,k)` is the generalised binomial coefficient `n(n-1)…(n-k+1)/k!` for an integer `k ≥ 0` and an exact rational `n`
     (`comb(-3,2)` is `6`, `comb(1/2,2)` is `-1/8`), and `0` for a negative `k` (check 107); `comb(5,7)` is `0` as a consequence.
     A `comb` whose `k` exceeds a fixed size (the cap of `vector`'s length, 1 000 as a first value) stays unevaluated.
   - `mod(a,0)` is `a`, a convention (the quotient is undefined; Knuth's definition and Derive give `a`); floor modulo is likewise a
     convention (truncated modulo would give `-1` for `mod(-7,3)`).
   - Only exact numbers (after reducing expressions such as `2^10`) change: integers for `mod`, `gcd`, `lcm` and the arguments `k` of
     `comb`, an exact rational for the `n` of `comb`; a symbolic argument leaves the call as it is.
2. **`factor` of a constant expression** factors its value: with no free variable and no variable list, the expression is simplified
   first and an integer ≥ 2 goes to the integer factorer (`factor 2^11-1` → `23*89`, `factor 2^64-1` → check 109). An expression with
   a variable is unchanged.
3. **`solve` of one absolute value** (check 108). An equation with exactly one `abs(u)` that mentions the unknown is solved with
   `abs(u)` replaced by `u` and by `-u`; the union of the roots is returned, fully numeric roots are verified against the original
   equation and the failures are dropped. A right side that is a negative number gives no solutions (`abs(x)=-1` → `[]`). Two
   absolute values, an identity branch or a condition that depends on a parameter stay an echo, never a wrong answer.
   When every candidate fails verification (`abs(x)=x-2`: `x ≥ 0` gives `x = x-2`, `x < 0` gives `x = 1`) the answer is `[]`, the exact
   result over the reals and over the complex numbers alike. Derive echoes `[ABS(x)-x=-2]` there (check 108), a failure to decide rather
   than a different answer, so this is a deliberate difference from Derive (ADR 0020 covers differences of form, not a missing answer).
   The echo stays only where the roots cannot be verified: two absolute values or a parameter-dependent condition.
   The domain: over the complex numbers `abs(x-1)=3` is a circle, so with the complex domain the equation stays an echo; Derive treats the
   unknown as real, which is the default here. The spike found that declaring the unknown real is all symplex needs.
4. **The names the adapter prints read back as input.** The 14 names stay exactly as printed and become known function names in
   every input mode, case-sensitive and with no lower-case alias (so `s·i`, `e·i`, `l·i` keep their meaning; `zeta` stays a Greek name).
   Arity is 1 except `Beta`, `KroneckerDelta` and `Polygamma` (2). Each name maps to its symplex `ExprTree` variant, the inverse of what the adapter prints. A test compares the names the adapter can print with the known names so the two cannot drift.
5. **A dot after a number and a space is the product** (check 110): a `.` after a number token, with whitespace before it and no
   digit after it, is the product, as after a name or a bracket. `1.5` and `.5` stay numbers; `2.[1,2]` and `2.5.[1,2]` stay errors
   (Derive refuses them too).

## Consequences

- The adapter's behaviour changes for five documented inputs; every other line of the replay scenarios stays.
- A new module `acas-symplex/src/ops/integers.rs` holds the integer functions; it runs inside Simplify's bottom-up walk and as a
  pre-pass for the other commands, including Solve and Check, which skip the list pre-pass today.
- `mod(x,3)`, `gcd(a,b)` and the like stay symbolic; no symplex change is needed.
- The first `ABS(x-a)=3` Derive run printed nothing and the rerun answered; a test never relies on that run.
