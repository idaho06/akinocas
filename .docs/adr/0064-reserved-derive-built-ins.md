# ADR 0064 — Derive built-ins AkinoCAS lacks are reserved names, and the cheap ones are implemented

- **Status:** **Decided** (owner, 2026-12-17): full reservation as Derive does it, the list below, the three spelling aliases, and the implementation groups of Phase 23. Implemented in Phase 23 (2026-12-17); the details below are as built.
- **Date:** 2026-12-17
- **Source:** [research/exploring-derive-gap-report.md](../research/exploring-derive-gap-report.md) (Appendix A names); Derive 3.14's `DERIVE.HLP` (the function list) and derive-reference checks 144–148.

## Context

`name(` is a function application only when `name` is a built-in or a user-defined function; otherwise it is the product `name·(…)` ([input syntax](../input-syntax.md) F1, decided because Derive and the book read `f(x+1)` and `x(x+1)` that way).
A name of Derive's own function list that AkinoCAS does not implement therefore parses silently as a product: `asec(2)` is `2*asec`, `trace(M)` multiplies every cell by `trace`, `sech(0)` is `0`
(its value is `1`). In character mode, the default, the letters are split first: `step(2)` is `2*e*p*s*t`, `asec(2)` is `a·sec(2)`, `dimension(v)` an "ambiguous function argument" error.

`DERIVE.HLP` of Derive 3.14 lists every built-in function. Derive splits character-mode names against that whole list, so `STEP` is one name there.

## Decision

1. **A reserved name is a built-in name that is not implemented.** The table `UNIMPLEMENTED_FUNCTIONS` in `acas_expr::names` holds them. A reserved name behaves like `sin` in every position:
   - in character mode it takes part in the longest match (N2), so `step` is no longer `s·t·e·p`;
   - any use of it, called or bare, is a parse error `ParseErrorKind::NotImplemented`: "`step` is a Derive function that AkinoCAS does not implement";
   - it cannot be a variable or a defined function name (`step := 0.1`, `step(x) := x` are refused with the same error), as `sin := 3` is refused.
2. **The list** is Derive 3.14's built-ins that AkinoCAS lacks, less the groups the owner left out of scope:
   - reserved: `asec acsc acoth asech acsch sech csch step chi if perm random prime next_prime numerator denominator quotient remainder poly_gcd terms factors variables lhs rhs mods identity_matrix dimension element
     append delete_element insert_element replace_element reverse_vector select cross trace charpoly grad div laplacian curl potential vector_potential approx`;
   - out of scope, so not reserved: statistics (`average rms var stdev fit normal`), finance (`pval fval pmt nper rate`), the Boolean operators and functions (`not and or xor imp truth_table`), `sub`, and the
     functions Derive defines in its utility files (`tangent`, `outer`, `jacobian`, …), which a user defines.
3. **`chi` is also the Greek letter χ** in word mode. Like `gamma` it is a function (reserved, later implemented) only when `(` follows; bare `chi` is the variable. In character mode `chi` is not one of the 12 Greek names, so it is the function name.
   `zeta` stays the Greek letter ([input syntax](../input-syntax.md) F5); the function is `Zeta`.
4. **Spelling aliases**, normalised at parse time like `conjugate` → `conj`: `dif` → `diff`, `product` → `prod`, `erfc` → `Erfc`.
5. **Phase 23 implements the cheap names and removes each from the table in the same commit:**
   - `sech csch asec acsc acoth asech acsch`: evaluated as Derive does (checks 144–145; hyperbolic results keep `cosh`/`sinh`, not Derive's exponentials, as for the existing hyperbolics);
   - `trace dimension perm element identity_matrix cross` (check 148; `dimension` of a matrix is its row count);
   - `if`, `step`, `chi` (checks 146–147): `if(r, t, f)` is `piecewise(t, r, f)` and `if(r)` is `piecewise(1, r, 0)`, read by the parser (the AST never holds an `if`); the four-argument form with an unknown
     case `u` is not built (an `ArgumentCount` error); `step(x)` is `sign(x)/2 + 1/2` and `chi(a, x, b)` is `sign(x-a)/2 - sign(x-b)/2`, both translated when the engine tree is built.
6. **A guard test** pins the table: every name of Derive's function list is implemented, reserved or in the explicit out-of-scope list of a test file, and the table and the built-ins are disjoint, so implementing a
   function without removing it from the table fails.

## Consequences

- A student who types a Derive function AkinoCAS lacks gets an error naming it, never a wrong value.
- Short reserved words change what a character-mode letter run means (`if`, `div`, `rhs`, `step`, `terms`): `i·f` and `d·i·v` can no longer be typed as letters. This is Derive's behaviour. The 63 replay scenarios are rerun to
  find any input of the book that changes.
- Differences from Derive, recorded: `step(0)` is `1/2` (Derive leaves it undefined as `"+-"1/2+1/2`, check 146); `if` with an undecidable condition becomes a `piecewise` instead of staying `IF(…)`.
- Out of scope remains silent: `average([1,2,3])` is still a product until the statistics and finance functions are reserved.

## As built

- Reserved names are decided on the name as typed, so the Greek letter `χ` stays the variable `chi` in both modes; `chi(` is the function (word mode) and typed `chi` is the function name in character mode.
- The canonical text (`.acas` files) accepts every name, so a session saved with a variable called `step` or `terms` still opens.
- `NotImplemented` prints its message without the byte span (the name is the whole message); the MCP reply adds the offending text in parentheses.
- Evaluation: `sech`, `csch` and the five inverse reciprocals reach symplex as they are (it knows them); `asec(x)` prints `acos(1/x)`, not Derive's `pi/2 - asin(1/x)`, and `acoth(2)`, `asech(1/2)`, `acsch(1)` print as
  `atanh(1/2)`, `acosh(2)`, `asinh(1)`, the engine's own forms, where Derive prints `ln(3)/2`. `identity_matrix(n)` builds up to `n = 100`; larger sizes stay as typed. `perm(n, k)` is `0` for `k > n` and unevaluated beyond the
  size cap of `comb`. `erfc` is accepted as `Erfc` (the old rule "no lower-case alias" keeps for the other special functions).
- Plots: `step(0)` and an end of `chi` plot as 1/2; the complex evaluator has the seven reciprocal and inverse functions and takes `step` and `chi` through the real tree like `sign`.
