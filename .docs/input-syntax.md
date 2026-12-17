# AkinoCAS — Input syntax specification

> This file is written as **numbered rules and input → meaning tables** so that rules can be pasted
> into implementation specs and table rows can become test cases directly.
> Labels: **D** = Decided, **P** = Proposed (confirm or change), **U** = Unverified.
> Notation in the "Meaning" columns: `·` = multiplication, `{name}` = one multi-letter name,
> `call f(…)` = function application, `#n` = entry reference.

## 1. Settings that affect parsing

| Setting | Values | Default | Scope | Label |
|---|---|---|---|---|
| `input_mode` | `character`, `word` | `character` | per session (stored in file); default in preferences | D |
| `implicit_mul` | `normal`, `tight` | `normal` | per session (stored in file); default in preferences | D |
| `radix_in` | 2–36 | 10 | per session (stored in file when not 10) | D |

MCP clients read the session's settings (these two plus `domain`, `angle_unit`, `precision`, `digits`, `radix_in` and
`radix_out`) with the `settings` tool and change one with `set_setting`. The canonical parse (`.acas` files) ignores `radix_in`.

The parser receives a `ParseContext { input_mode, implicit_mul, known_names }`, where `known_names`
gives the built-in function names, constants, Greek names and the session's **user-defined names**
(with arity: variable vs function). (D)

## 2. Lexical rules

- **L1 (D)** Whitespace separates tokens. Between two operands it means multiplication (rule M1).
- **L2 (D)** Numbers: integers `123`; decimals `1.5`, `.5`; scientific notation `1.5e3`, `2e3`,
  `1.5e-3` (digits, `e`, optional sign, digits, no spaces). `2e3` is the number 2000; write `2 e 3` or
  `2*e*3` for the product with Euler's number. Decided by the owner on 2026-12-02 (Q1).
- **L2a (D)** A typed decimal is **exact**: `1.5` = 3/2, `0.1` = 1/10. Only the Approximate command
  produces approximate numbers. Decided by the owner on 2026-12-02 (Q8); Derive did the same.
- **L2b (D)** A decimal's power of ten (its exponent minus its fraction digits) is at most ±100000:
  `1e100000` and `1e-100000` are numbers, while `1e100001` and `0.` followed by 100000 zeros and a
  `1` are the error `NumberTooLarge` ("number too large"). Derive 3.14 has no exponent literal to
  compare with (derive-reference check 42). Decided by the owner on 2026-12-07 (ADR 0030 §3).
- **L2c (D)** Input radix (ADR 0065): with `radix_in = b` ≠ 10 a token that starts with an ASCII digit valid in `b` is a number: it continues over the characters that are digits in `b` (`0`–`9`, then `a`–`z` in either
  case) and one `.` followed by digits of the base. A token that starts with a letter is a name (`ff` is `f·f` in hex, `0ff` is 255, `1a` is 26, `10.8` is 16.5). A decimal digit the base does not have is the error `InvalidDigit`
  (`12` in base 2); a letter that is not a digit of the base ends the number (`1g` in hex is `1·g`). Exponent notation (L2) is read only in base 10. A fraction is a decimal when its value is a finite decimal, else the exact quotient. In a base of 11 or more a number glued to letters that are digits is one
  number (`2a` in hex is 42). With `radix_in` 10 nothing changes. Derive check 154. (Implemented in the last stage of Phase 24.)
- **L3 (D)** Operators and punctuation: `+ - * · / ^ ( ) [ ] , = := < > <= >= /= !`.
  Unicode synonyms (D): `−` (minus) = `-`, `×` = `*`, `≤` = `<=`, `≥` = `>=`, `≠` = `/=`.
- **L3a (D)** Superscript powers: `²` and `³` are the powers `^2` and `^3`, exactly as if typed
  (the lexer reads `²` as `^` `2`), so every rule for `^` applies: `x²` = `x^2`, `2x³` = `2·x^3`,
  `x²y` = `x^2·y` (P3), `-x²` = `−(x^2)` (P1), `(x+1)²`, `sin(x)²` = `sin(x)^2`, and `sin x²` is
  the F2a error with the hint "write sin(x²) or sin(x)²". A space before it is allowed (`x ²`).
  Canonical text stores `x^2` (§8). Reason: on a Spanish keyboard the dead key `^` followed by `2`
  produces `²` (spike S5). Decided by the owner on 2026-12-03.
- **L3b (P)** A superscript followed (spaces allowed) by another superscript, `^` or `!` is the
  error `AmbiguousSuperscript`, underlining both: `x²³`, `x²^3` and `x²!` would otherwise read as
  `x^(2^3)`, `x^(2^3)` and `x^(2!)`, which is not what they look like. Write `x^23`, `(x^2)^3` or
  `(x^2)!`. Other superscript characters (`¹`, `⁴`, `ⁿ`, …) stay unexpected characters.
- **L4 (D)** Names: a letter followed by letters, digits or `_`. Unicode Greek letters (`α`, `π`, …)
  are letters.
- **L4a (D)** A name is at most 255 characters (not bytes); a longer one is the error
  `NameTooLong` ("name too long"), underlining the whole name. The cap also bounds a name's
  subscript depth (`a_b_c`) for the printers and the layout. Decided by the owner on 2026-12-07
  (ADR 0030 §3).
- **L5 (D)** Entry references: `#` followed by digits (`#3`).

## 3. Names: character mode vs word mode

- **N1 (D)** **Word mode:** a name token (L4) is one name: `xy` = `{xy}`.
- **N2 (D)** **Character mode:** a run of letters is split into names by **longest match against
  known names** (built-in functions, constants, Greek letter names, user-defined names), scanning left
  to right; any letter not starting a known name is a single-letter variable.
- **N3 (P)** In character mode a name containing `_` is never split: `v_0`, `my_rate` are single names.
- **N4 (D)** In character mode, digits directly after a letter are a separate number factor:
  `x2` = `x·2` (displayed `2x`). Use `x_2` for a subscripted name. Decided by the owner on
  2026-12-02 (Q2).
- **N5 (D)** Reserved constant names: `pi` (π), `e` (Euler's number, always), `i` (the imaginary
  unit when the session domain is complex; an ordinary variable in the real domain), `inf` (∞), and —
  [ADR 0046](adr/0046-undefined-and-infinite-values.md) — `zoo` (the undirected infinity `±∞`, the result of `1/0`)
  and `nan` (undefined `?`, the result of `0/0`), also typed `uinf` and `undef`; replies and files spell only
  `zoo` and `nan`, the screen shows `±∞` and `?`.
  Also the angle units `deg` (also typed `°`) and `rad`
  ([ADR 0047](adr/0047-angle-unit-constants.md)): in radian mode `deg` is π/180 and `rad` is 1, in degree mode
  `deg` is 1 and `rad` is 180/π, so `sin(30deg)` is `1/2` in both; they are used like `pi` (`30deg`, `xdeg`, `(a+b)°`).
  Decided by the owner on 2026-12-02 (Q3). Derive did otherwise: `e` and `i` were free and the
  constants were typed `#e`/`#i` ([research/derive-reference.md](research/derive-reference.md) §4).
- **N6 (D)** In character mode, exactly **Derive's 12 Greek names** are known names: `alpha`,
  `beta`, `gamma`, `delta`, `epsilon`, `theta`, `mu`, `pi`, `sigma`, `tau`, `phi`, `omega`. So `mu`
  = μ and `2tau` = 2τ; write `m u` or `m*u` for the product. The other Greek names (`xi`, `nu`,
  `eta`, `chi`, `psi`, `rho`, `lambda`, `kappa`, `iota`, `zeta`, `omicron`, `upsilon`) are **not**
  split out in character mode (`2xi` = `2·x·i`). Use them in word mode or type the Unicode letter
  (`ξ`, `λ`). In word mode every Greek name is recognised. Decided by the owner on 2026-12-02 (Q6).
  Uppercase Greek is not in v1 (P).
- **N6a (D)** A typed lowercase Greek letter is the same name as its spelling: the parser stores
  `α` as `alpha` and `π` as `pi` (the constant, N5); the display shows the letter. Decided by the
  owner on 2026-12-02.
- **N7 (D)** Defining multi-letter names in character mode: `ab := 2` would read as `a·b := 2`
  (invalid), so the **left-hand side of `:=` is always read in word mode**: `ab := 2` defines
  `{ab}`, which N2 then matches in later input. Decided by the owner on 2026-12-02 (Q7). This matches Derive,
  where character mode applied only to *undeclared* names: names with a value or a declared domain,
  and all functions, could be multi-letter in either mode (Derive manual §4.1). Proposed extension:
  a name introduced by a declaration (`declare x > 0`, later) is treated like a defined name.
- **N8 (P)** **Arbitrary constants.** `@` followed by one or more ASCII digits (`@1`, `@23`) is one name, in both input modes, and is
  never split: `2@1` = `2·@1`, `@1+@2` is a sum. `@` anywhere else is an error. `solve` of a dependent system returns its free
  unknowns as `@1`, `@2`, … ([ADR 0050](adr/0050-rational-cancellation-and-symbolic-linear-systems.md), derive-reference check 94).

| # | Input | Character mode | Word mode |
|---|---|---|---|
| 1 | `2xy` | `2·x·y` | `2·{xy}` |
| 2 | `x y` | `x·y` | `x·y` |
| 3 | `pix` | `π·x` | `{pix}` |
| 4 | `alphabeta` | `α·β` | `{alphabeta}` |
| 5 | `sinh(x)` | `call sinh(x)` (longest match beats `sin·h`) | `call sinh(x)` |
| 6 | `abc` (user defined `ab := 2`) | `{ab}·c` | `{abc}` |
| 7 | `v_0 t` | `{v_0}·t` | `{v_0}·t` |
| 8 | `xsin(y)` | `x·call sin(y)` | `{xsin}·(y)`, or `call xsin(y)` if `xsin` is a defined function |

## 4. Multiplication

- **M1 (P)** Implicit multiplication happens when a token that can **end** an operand (number, name
  that is not a function, `)`, `]`, `!`) is followed by a token that can **start** an operand
  (number, name, `(`, `[`, prefix `#n`), with or without whitespace between them.
- **M2 (D)** `*`, `·` and implicit multiplication denote the same operation. Their precedence is equal
  in `normal` mode; see P-table for `tight`.
- **M3 (P)** Two adjacent numbers multiply: `2 3` = `2·3` (the preview shows `2·3`).
- **M3a (D)** A `.` with no digit after it is the product, as `*`, after a name, `)` or `]` (`m.m`, `(a+b).(c+d)`), and after a
  number only with whitespace before it: `[[1, 2], [3, 4]]^-1 . [5, 6]` and `2 . [1, 2]` multiply; `2.[1, 2]` and `2.5.[1, 2]` stay
  malformed numbers, as in Derive (ADR 0055, check 110).

## 5. Function application

- **F1 (D)** `name(` is a **function application** if `name` is a built-in function or a
  user-defined function; otherwise it is `name·(…)`.
- **F2 (D)** A **built-in** function name followed by **one simple argument** is applied without
  parentheses (user-defined functions still need `(`; see F1),
  as in Derive. A simple argument is a single unsigned number literal or a single name that is
  not itself a function: `sin x`, `sinx` (character mode), `sin 2`, `sqrt 25` = `call sin(x)`, … .
  If a number, a plain name or `(` follows the simple argument by implicit multiplication
  (`sin 2x`, `sin x y`, `sinxy`, `sin x (x+1)`), the input is an **error** with the hint "write
  sin(2x) or sin(2)·x". The live preview
  always shows the parentheses. Decided by the owner on 2026-12-02 (replaces "parentheses always
  required").
- **F2a (D)** A power after the simple argument is also ambiguous and an error: `sin x^2` → hint
  "write sin(x^2) or sin(x)^2". `sin -x` and `sin(x)` with a space before `(` behave as usual
  (`sin (x)` = `call sin(x)`; `sin -x` = error with hint).
- **F2b (D)** Another function name after the simple argument starts a new factor:
  `sin x cos x` = `call sin(x)·call cos(x)`, which is how people write it.
- **F3 (D)** Arguments are comma-separated: `f(x, y)`.
- **F4 (D)** Calculus functions may be typed and are what commands generate:
  `diff(expr, var[, n])`, `int(expr, var[, a, b])`, `lim(expr, var, point[, dir])`,
  `sum(expr, var, a, b)`, `prod(expr, var, a, b)`, `taylor(expr, var, point, order)`.
  They are stored unevaluated until a command (e.g. Simplify) evaluates them. Over MCP, the
  `sum` and `prod` tools wrap the same forms with both bounds required.
- **F4a (D)** A one-sided limit is `lim(expr, var, point, left)` or `lim(expr, var, point, right)`;
  any other fourth argument is the error `BadLimitDirection`. In character mode a word that is
  exactly `left` or `right` is not split (as `r·i·g·h·t` would be); inside a longer word the
  letters are split as usual. Decided by the owner on 2026-12-03 (Q9).
- **F6 (D)** List generators: `vector(expr, k, n)` is the list of `expr` for `k` = 1 to `n`,
  `vector(expr, k, a, b)` for `k` from `a` to `b`, `vector(expr, k, a, b, step)` with that step (a
  negative step counts down), at most 1 000 elements; `iterates(f, x, x0, n)` is the list `x0`,
  `f(x0)`, `f(f(x0))`, … of `n + 1` terms. `k` and `x` are bound in the expression, as in `sum`.
  Simplify, Expand, Factor and approXimate evaluate a generator to a list whose elements are
  simplified; a range with no element, a zero step and a count above the cap are errors. `diff`,
  `int`, `lim`, `taylor`, `sum` and `prod` of a list apply to each element and give a list.
- **F6a (D)** Command-valued forms, evaluated like the list generators (ADR 0056): `iterate(f, x, x0, n)` is the `n`th term (`n = 0` is `x0`); `iterates(f, x, x0)` with no count lists the
  terms until one repeats an earlier one, the repeat included (compared exactly, or at the `digits` precision under approXimate; an error after 1 000 terms); `solve(eq, x)`,
  `solve(eq, [x, y])` and `solve([eq1, eq2], [x, y])` give the list of solutions (`[]` when there is none) or, for a system, its solution vector; `factor(u)` and `expand(u)` give the Factor (Rational) and
  Expand result. The unknown of `solve` is required. `[]` is the empty list.
- **F6b (D)** `piecewise(v1, c1, v2, c2, …)` (ADR 0057): the value of the first pair whose condition `c` (a relation) holds; an odd argument count adds a final `else` value. The conditions are read at relation
  level, as `solve`'s equation is. `sum` and `int` answer it for a parameter with a special case (`sum(r^n,n,1,m)` is `piecewise(m, r = 1, …)`).
- **F7 (D)** Reserved names (ADR 0064): a name of Derive's built-in function list that is not implemented (`asec`, `step`, `trace`, `if`, …) is a function name in every position, like `sin`, and any use of it
  is the error "`name` is a Derive function that AkinoCAS does not implement"; in character mode it takes part in the longest match (N2). It cannot be defined or declared. `chi` is a function only before `(`
  in word mode (it is also the Greek letter). `dif`, `product` and `erfc` are spellings of `diff`, `prod` and `Erfc`. Statistics, finance, the Boolean operators and the utility-file functions are not reserved:
  F1 still reads `name(` of an unknown name as a product.
- **F5 (D)** Built-in function names in v1 (decided by the owner on 2026-12-02):
  - elementary: `sqrt`, `exp`, `ln`, `log`, `abs`, `sign`, `floor`, `ceil`;
  - trigonometric: `sin`, `cos`, `tan`, `cot`, `sec`, `csc`, `asin`, `acos`, `atan`, `acot`;
  - hyperbolic: `sinh`, `cosh`, `tanh`, `coth`, `asinh`, `acosh`, `atanh`;
  - special: `erf`, `gamma`, `comb` (binomial coefficient), `max`, `min`, `mod`, `gcd`, `lcm`;
  - calculus (F4): `diff`, `int`, `lim`, `sum`, `prod`, `taylor`;
  - Derive's reciprocal and inverse functions `sech`, `csch`, `asec`, `acsc`, `acoth`, `asech`, `acsch`; `step(x)` (`sign(x)/2 + 1/2`), `chi(a, x, b)` (`chi` is also the Greek letter: a function only before `(` in word mode)
    and `perm(n, k)`; the conditional `if(r, t, f)` / `if(r)`, which the parser reads as `piecewise(t, r, f)` / `piecewise(1, r, 0)` (ADR 0064);
  - vectors and matrices: `trace(m)`, `dimension(v)` (a matrix's row count), `element(v, k)` / `element(m, j, k)`, `identity_matrix(n)`, `cross(u, v)`;
  - complex parts ([ADR 0048](adr/0048-complex-part-functions-and-rectangular-form.md)): `re`, `im`, `conj`, `phase`,
    also typed `conjugate` and `arg`; replies and files spell only `conj` and `phase`.

  `log(x)` is the natural logarithm (same as `ln(x)`), and `log(x, b)` is the logarithm to base
  `b`, as in Derive. Inverse functions are spelled only `asin`, `acos`, … (no `arcsin` synonyms).
  In character mode these names take part in the longest match (N2), so `max` is the function,
  not `m·a·x`. `mod`, `gcd`, `lcm` and `comb` evaluate on exact numbers ([ADR 0055](adr/0055-integer-functions-abs-solve-and-readable-names.md)).
  The special functions the engine prints — `Beta`, `Ci`, `Digamma`, `DiracDelta`, `Ei`, `Erfc`, `Heaviside`,
  `KroneckerDelta`, `LambertW`, `Li`, `LogGamma`, `Polygamma`, `Si`, `Zeta` — are typed exactly as printed: capitalised,
  case-sensitive, in every mode, with no lower-case alias (`si`, `ei`, `li` stay products and `zeta` stays the Greek letter); `Beta`,
  `KroneckerDelta` and `Polygamma` take two arguments, the rest one. Other engine-only functions (`RootOf`, …) cannot be typed in v1.
  `gamma` is also a Greek name: `gamma(` is the Gamma function, and `gamma` without `(` is the
  variable γ (no F2 shortcut for it). Decided by the owner on 2026-12-02; F2a, F2b, F3, F4 and
  §5 row 12 confirmed the same day.

| # | Input | Context | Meaning |
|---|---|---|---|
| 1 | `f(x+1)` | `f` not defined | `f·(x+1)` |
| 2 | `f(x+1)` | `f(x) := x^2` defined | `call f(x+1)` |
| 3 | `x(x+1)` | — | `x·(x+1)` |
| 4 | `2(x+1)(x-1)` | — | `2·(x+1)·(x−1)` |
| 5 | `sin(x)cos(x)` | — | `call sin(x)·call cos(x)` |
| 6 | `sin x` | — | `call sin(x)` (F2) |
| 7 | `sinx` | character mode | `call sin(x)` |
| 8 | `sqrt 25` | — | `call sqrt(25)` |
| 9 | `sin 2x` | — | **error**: write `sin(2x)` or `sin(2)·x` |
| 10 | `sin x^2` | — | **error** (F2a): write `sin(x^2)` or `sin(x)^2` |
| 11 | `2 sin x cos x` | — | `2·call sin(x)·call cos(x)` (F2b) |
| 12 | `fx` | character mode, `f(x) := x^2` defined | `f·x` (F2 covers built-ins only) |

## 6. Precedence and associativity

From lowest to highest:

| Level | Operators | Assoc. | Label |
|---|---|---|---|
| 1 | `:=` (only at top level) | — | D |
| 2 | `=` `/=` `<` `<=` `>` `>=` | non-assoc. (`a<b<c` = error, D) | D |
| 3 | binary `+` `-` | left | D |
| 4 | `*` `·` `/`, **and implicit multiplication in `normal` mode** | left | D |
| 4b | **implicit multiplication in `tight` mode** (with or without space) | left | D |
| 5 | prefix `-` `+` | — | D |
| 6 | `^` | right | D |
| 7 | postfix `!` | — | D |
| 8 | function application, `( )`, `[ ]`, atoms | — | D |

- **P1 (D)** `-x^2` = `−(x^2)`; `x^-2` = `x^(−2)` (prefix minus allowed as exponent start).
- **P2 (D)** `2^3^2` = `2^(3^2)`.
- **P3 (D)** `^` binds tighter than implicit multiplication in **both** modes: `2^3x` = `2^3·x`,
  `x^2y` = `x^2·y`.

| # | Input | `normal` (default) | `tight` |
|---|---|---|---|
| 1 | `1/2x` | `(1/2)·x` | `1/(2·x)` |
| 2 | `1/2 x` | `(1/2)·x` | `1/(2·x)` |
| 3 | `1/2*x` | `(1/2)·x` | `(1/2)·x` |
| 4 | `a/bc` (char mode) | `(a/b)·c` | `a/(b·c)` |
| 5 | `a/b*c` | `(a/b)·c` | `(a/b)·c` |
| 6 | `2^3x` | `2^3·x` | `2^3·x` |
| 7 | `-2x^2` | `(−2)·x^2` (prefix minus binds tighter than `·`, looser than `^`; displayed `−2x²`) | same |
| 9 | `-x^2` | `−(x^2)` | same |
| 10 | `a - -b` | `a − (−b)` | same |
| 8 | `x/2y` | `(x/2)·y` | `x/(2·y)` |

## 7. Structures

- **S1 (D)** Vectors: `[1, 2, 3]`. Matrices: `[[1, 2], [3, 4]]` (rows). Ragged rows → error.
- **S2 (D)** Equations: `x^2 = 4`. Inequalities: `x > 0` (relations, level 2).
- **S3 (D)** Definitions: `a := 3`, `f(x) := x^2`, `g(x, y) := x y`. Left side must be a name or a
  name applied to distinct parameter names; otherwise error.
- **S3a (P)** Details implemented in P1.7: on the right side of `:=`, the defined name and the
  parameters are known names (so in character mode `f(rate) := 2rate` reads `rate` whole, and
  `f(x) := f(x-1)` calls `f`); built-in function names and the constants `pi`, `e`, `i`, `inf`
  cannot be defined or used as parameters; the right side may be a relation (`eq := x^2 = 4`).
  `i` is reserved too, although it is an ordinary variable in the real domain (N5), as Derive
  refuses to redefine its constants `pi` and `î`. Decided by the owner on 2026-12-08 for 0.1.0;
  using `i` as an index outside the complex domain is for a later version.
- **S5 (D)** Declarations (Derive's Declare Variable; ADR 0031 §7; derive-reference checks 44–48):
  `x :∈ Real (0, ∞)`, also typed `x :epsilon Real (0, inf)` or Derive's `x:epsilonReal (0, inf)`.
  Only the whole input. The left side is one name, read in word mode as for `:=`, and not a
  reserved name. The domain is Real, Integer or Complex, in any case. The interval is one of
  Derive's four, `(0, inf)`, `[0, inf)`, `(-inf, 0)`, `(-inf, 0]` (`∞` for `inf`), or absent
  (All); Complex takes none. Anything else is the error `BadDeclaration`. Canonical text:
  `x :∈ Real (0, inf)`. Decided by the owner on 2026-12-08.
  **Decided (ADR 0061):** any interval with exact bounds is also read, `b :∈ Real (1, inf)`, `Real [1, inf)`,
  `Real (-inf, 5]`, `Real (-1/2, 3)`: each bound is an integer, a decimal or a fraction with an optional
  minus, or `inf` / `-inf`; the left bound is less than the right one; an infinite end is open (`[1, inf]` is
  an error); `(-inf, inf)` is All. Bad bounds are `BadDeclaration`. Canonical text: the input form,
  `b :∈ Real (1, inf)`. The entry and the preview show the domain as `ℝ`, `ℤ` or `ℂ`.
- **S4 (D)** Entry references: `#3` is replaced by **a copy** of entry 3's expression at parse time
  (snapshot semantics, ADR 0007). Referencing a missing entry → error.

### Relations as operands — guess and check (ADR 0018)

- **R1 (D)** **Trailing `=`.** An input `expr =` (nothing after `=`, top level only) is accepted
  and means "store `expr = simplified expr`". `parse_input` returns `Input::Guess(expr)` (plain
  input gives `Input::Expr`), and the session builds `expr = Simplify(expr)`; there is no
  placeholder node in the tree. Plain `parse` rejects a trailing `=`.
- **R2 (D)** **Equation arithmetic.** A relation may be an operand of `+ - * / ^` or the single
  argument of a one-argument function, if it is parenthesised or comes from `#n`. On Enter, the
  operation is applied to both sides, giving one relation:

  | # | Input (with `#3` = `2x + 3 = 11`) | Stored |
  |---|---|---|
  | 1 | `#3 - 3` | `2x + 3 - 3 = 11 - 3` |
  | 2 | `#3 / 2` | `(2x + 3)/2 = 11/2` |
  | 3 | `ln(#3)` | `ln(2x + 3) = ln(11)` |
  | 4 | `#3 + (y = 1)` | `2x + 3 + y = 11 + 1` |
  | 5 | `2 * #3` | `2(2x + 3) = 2·11` |

  The result is **not simplified** (the user presses `S`), which keeps the "slow motion" step
  visible.
- **R3 (D)** With inequalities, `±` works with any expression. Multiplying or dividing by a
  positive number keeps the direction, and by a negative number flips it. Anything else (a
  symbol, a function) is an error: "sign of k unknown". Two relations of different kinds cannot be
  combined; `=` with `=` and `<` with `<` (for `+` only) can.
- **R4 (D)** A relation anywhere else (inside a sum without `#n` or parentheses, or as an argument
  of a function with several arguments) is an error, as today.
- **R5 (D)** A vector may hold relations, typed and in results: `[x + y = 3, x - y = 1]` (a
  system for Solve), `[a, b] = [c, d]` (an equality of equal-length vectors is also a system for
  Solve), `[w = 2, w = 3]` (`EIGENVALUES`), and also a mixed `[x = 1, 2]`. Matrix rows
  and every other place in R4 are unchanged. Decided by the owner on 2026-12-05
  ([ADR 0025](adr/0025-relations-inside-vectors.md)).

- **R6 (P)** A **chained relation** `a < x < b` is one expression (`Head::Chain`): two `<` or `≤` in
  ascending order, in either mix (`1 <= x < 5`). It is what Solve gives for a bounded piece of an
  inequality (`abs(x) < 3` → `-3 < x < 3`). Other chains (`a < b > c`, `a = b = c`, `a > b > c`)
  stay errors ("relations cannot be chained"). A chain is not a relation for R3: arithmetic on it is
  "a relation cannot be used here". Simplify and the other commands work on its three parts.
  ([ADR 0063](adr/0063-solve-inequalities.md))

## 8. Canonical form (storage format)

- **C1 (D)** On Enter, the parsed AST is printed in canonical form and that text is what is stored.
- **C2 (D)** Canonical text is parsed in a fixed context: word mode, explicit `*` everywhere (no
  juxtaposition), every `name(` is a function application, numbers in exact form.
  Example: input `2xy/3` (character mode, normal) → canonical `2*x*y/3`.
  Example: input `f(x+1)` with `f` not defined → canonical `f*(x+1)`.
- **C3 (D)** Property: `parse_canonical(print_canonical(e)) == e` for every AST `e` **in normal
  form** (property test). It cannot hold for arbitrary ASTs: `Int(-2)` and `Neg(Int(2))` print alike,
  and so do nested and flat sums. The **normal form** is whatever the parser produces; it is
  defined in [`architecture.md`](architecture.md) §4.1 (no negative literals, flat `Add`/`Mul` with
  ≥ 2 children, subtraction as `Add[a, Neg b]`, fixed arities). The property also holds for
  normal-form trees with **same-head groups** (an `Add` inside an `Add`, a `Mul` inside a `Mul`),
  which the canonical parser keeps (C7). The proptest generator produces only such trees, and a
  separate test checks that the parser's output is always normal form.
- **C4 (D)** The raw input text is also kept (`input` field) for history and editing, but is never
  re-parsed to obtain the meaning.
- **C5 (D)** Layout: `+`, `-`, relations and `:=` have a space on each side, a comma is followed
  by a space, and `*`, `/`, `^` have none: `2*x*y/3 + sin(x)^2 - 1 = 0`, `[1, 2]`,
  `f(x, y) := x*y`, `a/(b + c)`, `x^-2`. Parentheses appear only where the tree needs them.
  Decided by the owner on 2026-12-03.
- **C6 (D)** Engine-only nodes print as ordinary input: an exact fraction `Rational(3/4)` prints
  `3/4` and reads back as `Div(3, 4)` (the same value); an `Opaque` node or an engine function
  that is not built in prints as `name(args)` and reads back as a call. The value is kept, and
  C3's round trip covers parser output only. Decided by the owner on 2026-12-03.
- **C7 (D)** Nested groups (ADR 0023). In canonical text only, an operand in explicit parentheses
  whose head is the same `Add` or `Mul` as its parent's stays one child: `2 + 3 + (x + 1)` reads
  back as `Add[2, 3, Add[x, 1]]`, and `(a*b)*c` as `Mul[Mul[a, b], c]`. The canonical printer
  parenthesises every same-head child, the first factor of a product included. Typed input still
  flattens. This keeps a part replaced by a rewriting command nested in the session file
  (ADR 0021 §2). Decided by the owner on 2026-12-04.

## 9. Errors

- **E1 (D)** Parse errors carry a byte span, a kind (with an English message) and an optional
  hint; the author line underlines the span.
- **E2 (D)** Hints are data (`Hint`), so the app can translate them, with English wording as the
  default. v1 gives hints for:
  - an ambiguous argument without parentheses (F2, F2a): `sin 2x` → "write sin(2x) or sin(2)·x",
    `sin x^2` → "write sin(x^2) or sin(x)^2", `sin -x` → "write sin(-x)"; both readings are valid
    input;
  - `:=` not at top level → "a definition must be the whole input: name := value";
  - an unknown `#n` → "the entries are #1 to #5", or "there are no entries yet".

  Other errors have no hint for now. Decided by the owner on 2026-12-03.
- **E3 (D)** Nesting is limited to 100 levels (`MAX_DEPTH`); deeper input is the error
  `TooDeep`. `(`, `[`, a function's parentheses, a sign, the operand of `^` and each `!` add a
  level. The limit protects the stack: one level costs about 2–4 KiB in release and 8–16 KiB in
  debug builds. Decided by the owner on 2026-12-03.
- **E4 (D)** An error from equation arithmetic (R2–R4) underlines the operand at fault, as typed
  (with its parentheses and a leading `-`); an operand that is a group of implicit factors (tight
  mode) is underlined as a whole:
  - `UnknownSign`: the factor or divisor whose sign is unknown or zero (the first one): `k #5` →
    `k`, `#5 / k` → `k`, `#5 * 0` → `0`;
  - `RelationOperand`: the relation that cannot be used there: `max(#4, 1)` → `#4`,
    `(a < b) = c` → `(a < b)`, `#5^2` → `#5`, `(x = 1)!` → `(x = 1)`, `#3 * #3` → the second
    `#3`;
  - `MixedRelations`: the first relation term that cannot be combined with the first relation:
    `#5 + #3` → `#3`, `#5 - #5` → `- #5`, `#6 + #6` → the second `#6`.

  Decided by the owner on 2026-12-03 (before: the whole input).

## 10. Open questions

| # | Question | Proposal |
|---|---|---|
| Q1 | Scientific notation: is `2e3` the number 2000 or `2·e·3`? | **Decided 2026-12-02** (L2): the number 2000; `2 e 3` or `2*e*3` is the product |
| Q2 | Character mode `x2`: `x·2`, error, or subscript `x₂`? | **Decided 2026-12-02** (N4): `x·2` (shown as `2x`); `x_2` for subscripts |
| Q3 | Reserve `e` and `i` as constants by default? | **Decided 2026-12-02** (N5): `e` always Euler's number; `i` the imaginary unit only when the complex domain is on, otherwise a variable |
| Q4 | Accept `×` and other Unicode operator synonyms? | **Decided 2026-12-03** (G0, ADR 0021): yes (L3) |
| Q5 | Range selection inside n-ary sums/products (select `b+c` in `a+b+c+d`)? | **Decided 2026-12-03** (G0, ADR 0021): not in v1 (single-node selection, like Derive's highlight) |
| Q6 | Character-mode Greek names | **Decided 2026-12-02** (N6): Derive's 12 names |
| Q7 | Multi-letter names in character mode | **Decided 2026-12-02** (N7): LHS of `:=` read in word mode |
| Q8 | Typed decimals exact or approximate | **Decided 2026-12-02** (L2a): exact |
| Q9 | How is the direction of a one-sided limit typed? `lim(f, x, p, right)` reads `right` as r·i·g·h·t in character mode | **Decided 2026-12-03** (F4a): `lim(f, x, p, left|right)`; the whole words `left` and `right` are not split |
