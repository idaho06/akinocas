# AkinoCAS — Input syntax specification

> This file is written as **numbered rules and input → meaning tables** so that rules can be pasted
> into implementation specs and table rows can become test cases directly.
> Notation in the "Meaning" columns: `·` = multiplication, `{name}` = one multi-letter name,
> `call f(…)` = function application, `#n` = entry reference.

## 1. Settings that affect parsing

| Setting | Values | Default | Scope |
|---|---|---|---|
| `input_mode` | `character`, `word` | `character` | per session (stored in file); default in preferences |
| `implicit_mul` | `normal`, `tight` | `normal` | per session (stored in file); default in preferences |
| `radix_in` | 2–36 | 10 | per session (stored in file when not 10) |

MCP clients read the session's settings (these two plus `domain`, `angle_unit`, `precision`, `digits`, `radix_in` and
`radix_out`) with the `settings` tool and change one with `set_setting`. The canonical parse (`.acas` files) ignores `radix_in`.

The parser receives a `ParseContext { input_mode, implicit_mul, known_names }`, where `known_names`
gives the built-in function names, constants, Greek names and the session's **user-defined names**
(with arity: variable vs function).

## 2. Lexical rules

- **L1** Whitespace separates tokens. Between two operands it means multiplication (rule M1).
- **L2** Numbers: integers `123`; decimals `1.5`, `.5`; scientific notation `1.5e3`, `2e3`,
  `1.5e-3` (digits, `e`, optional sign, digits, no spaces). `2e3` is the number 2000; write `2 e 3` or
  `2*e*3` for the product with Euler's number.
- **L2a** A typed decimal is **exact**: `1.5` = 3/2, `0.1` = 1/10. Only the Approximate command
  produces approximate numbers.
- **L2b** A decimal's power of ten (its exponent minus its fraction digits) is at most ±100000:
  `1e100000` and `1e-100000` are numbers, while `1e100001` and `0.` followed by 100000 zeros and a
  `1` are the error `NumberTooLarge` ("number too large").
- **L2c** Input radix: with `radix_in = b` ≠ 10 a token that starts with an ASCII digit valid in `b` is a number: it continues over the characters that are digits in `b` (`0`–`9`, then `a`–`z` in either
  case) and one `.` followed by digits of the base. A token that starts with a letter is a name (`ff` is `f·f` in hex, `0ff` is 255, `1a` is 26, `10.8` is 16.5). A decimal digit the base does not have is the error `InvalidDigit`
  (`12` in base 2); a letter that is not a digit of the base ends the number (`1g` in hex is `1·g`). Exponent notation (L2) is read only in base 10. A fraction is a decimal when its value is a finite decimal, else the exact quotient. In a base of 11 or more a number glued to letters that are digits is one
  number (`2a` in hex is 42). With `radix_in` 10 nothing changes.
- **L3** Operators and punctuation: `+ - * · / ^ ( ) [ ] , = := < > <= >= /= ! !!`.
  Unicode synonyms: `−` (minus) = `-`, `×` = `*`, `≤` = `<=`, `≥` = `>=`, `≠` = `/=`.
- **L3a** Superscript powers: `²` and `³` are the powers `^2` and `^3`, exactly as if typed
  (the lexer reads `²` as `^` `2`), so every rule for `^` applies: `x²` = `x^2`, `2x³` = `2·x^3`,
  `x²y` = `x^2·y` (P3), `-x²` = `−(x^2)` (P1), `(x+1)²`, `sin(x)²` = `sin(x)^2`, and `sin x²` is
  the F2a error with the hint "write sin(x²) or sin(x)²". A space before it is allowed (`x ²`).
  Canonical text stores `x^2` (§8). Reason: on a Spanish keyboard the dead key `^` followed by `2`
  produces `²`.
- **L3b** A superscript followed (spaces allowed) by another superscript, `^` or `!` is the
  error `AmbiguousSuperscript`, underlining both: `x²³`, `x²^3` and `x²!` would otherwise read as
  `x^(2^3)`, `x^(2^3)` and `x^(2!)`, which is not what they look like. Write `x^23`, `(x^2)^3` or
  `(x^2)!`. Other superscript characters (`¹`, `⁴`, `ⁿ`, …) stay unexpected characters.
- **L3c** Two adjacent `!` are one operator, the **double factorial** `n!!` = n·(n−2)·(n−4)·…·2 or
  ·1 (so `5!!` = 15, `6!!` = 48, `0!!` = `(−1)!!` = 1). A space keeps the marks apart: `n! !` is
  the factorial of a factorial, `(n!)!`. Three or more adjacent `!` (`n!!!`, `n!!!!`) are the
  error `TooManyBangs`, which suggests parentheses: a longer run reads ambiguously between the
  nestings `(n!!)!` and `(n!)!!`. A factorial or double factorial whose operand is itself a
  factorial or double factorial writes with parentheses — `(n!)!`, `(n!!)!`, `(n!)!!`, `(n!!)!!` —
  so the marks of two nested operators never touch.
- **L4** Names: a letter followed by letters, digits or `_`. Unicode Greek letters (`α`, `π`, …)
  are letters.
- **L4a** A name is at most 255 characters (not bytes); a longer one is the error
  `NameTooLong` ("name too long"), underlining the whole name. The cap also bounds a name's
  subscript depth (`a_b_c`) for the printers and the layout.
- **L5** Entry references: `#` followed by digits (`#3`).

## 3. Names: character mode vs word mode

- **N1** **Word mode:** a name token (L4) is one name: `xy` = `{xy}`.
- **N2** **Character mode:** a run of letters is split into names by **longest match against
  known names** (built-in functions, constants, Greek letter names, user-defined names), scanning left
  to right; any letter not starting a known name is a single-letter variable.
  A name that is no function, written directly before `(`, is therefore a factor (`f(x)` = `f·x`),
  in both input modes. The input carries the warning "`f` is not a function, so `f(x)` is a
  product" when the parentheses hold one variable or number, or when the call is inside a `diff`,
  `int` or `lim` over a variable that occurs in them; with several arguments, which do not parse,
  the warning says how to define the function. A name that a library topic defines is named with
  its topic instead. A run of four or more letters that splits into single letters warns whatever
  the parentheses hold (`range(x^3)`), and so do `ilog`, `nsolve` and `rsolve`. The words `and`
  and `or` are not names: a whole name token that is one of them is the operator (R7), so `candor`
  is a product of letters and `x_and` is one name. The words `xor` and `not` between operands are
  products, and the input carries a warning.
- **N3** In character mode a name containing `_` is never split: `v_0`, `my_rate` are single names.
  Its subscript is part of the name, not an index: inside a `sum`, `prod`, `vector` or `lim` over
  `k`, `a_k` is the same for every `k`, and the input carries a warning.
- **N4** In character mode, digits directly after a letter are a separate number factor:
  `x2` = `x·2` (displayed `2x`). Use `x_2` for a subscripted name.
- **N5** Reserved constant names: `pi` (π), `e` (Euler's number, always), `i` (the imaginary
  unit, always: the session domain is about the variables, so results may be complex in either),
  `inf` (∞), `eulergamma` (Euler's constant, shown γ; also typed `EulerGamma` and `euler_gamma`;
  a typed `γ` is the variable `gamma`, which looks the same on screen), `catalanconstant`
  (Catalan's constant, shown G, also typed `Catalan`; `catalan` is not it), and
  `zoo` (the undirected infinity `±∞`, the result of `1/0`)
  and `nan` (undefined `?`, the result of `0/0`), also typed `uinf` and `undef`; replies and files spell only
  `zoo` and `nan`, the screen shows `±∞` and `?`.
  Also the angle units `deg` (also typed `°`) and `rad`:
  in radian mode `deg` is π/180 and `rad` is 1, in degree mode
  `deg` is 1 and `rad` is 180/π, so `sin(30deg)` is `1/2` in both; they are used like `pi` (`30deg`, `xdeg`, `(a+b)°`).
  The angle unit also holds for the trigonometric functions: in degree mode their arguments are
  degrees, the inverse functions answer in degrees (`asin(1/2)` is `30`) and results are written
  in degrees. `phase(z)` is in radians in both modes.
- **N6** In character mode, exactly **the 13 Greek names** are known names: `alpha`,
  `beta`, `gamma`, `delta`, `epsilon`, `theta`, `lambda`, `mu`, `pi`, `sigma`, `tau`, `phi`, `omega`. So `mu`
  = μ and `2tau` = 2τ; write `m u` or `m*u` for the product. The other Greek names (`xi`, `nu`,
  `eta`, `chi`, `psi`, `rho`, `kappa`, `iota`, `zeta`, `omicron`, `upsilon`) are **not**
  split out in character mode (`2xi` = `2·x·i`, `2chi` = `2·c·h·i`). Use them in word mode or type
  the Unicode letter (`ξ`, `ρ`). In word mode every Greek name is recognised.
  One exception: a built-in function among them, `chi`, directly before `(` is still the function
  call in character mode too, exactly as in word mode: `chi(1, 2, 3)` is `call chi(1, 2, 3)`.
  The before-`(` spellings `sen`, `tg` and `ctg` (F7) are recognised the same way, at the end of
  a longer letter run: `xtg(x)` is `x·call tan(x)`, while without `(` the letters stay letters
  (`tg` = `t·g`).
  Uppercase Greek is not in v1.
- **N6a** A typed lowercase Greek letter is the same name as its spelling: the parser stores
  `α` as `alpha` and `π` as `pi` (the constant, N5); the display shows the letter.
- **N7** Defining multi-letter names in character mode: `ab := 2` would read as `a·b := 2`
  (invalid), so the **left-hand side of `:=` is always read in word mode**: `ab := 2` defines
  `{ab}`, which N2 then matches in later input.
- **N8** **Arbitrary constants and integer parameters.** `@` followed by one or more ASCII digits (`@1`, `@23`) is one name, in both
  input modes, and is never split: `2@1` = `2·@1`, `@1+@2` is a sum. So is `@n` followed by digits (`@n1`, `@n12`). `@` anywhere
  else is an error. `@1` stands for any value: `solve` of a dependent system returns its free unknowns as `@1`, `@2`, …, and an identity that is not defined everywhere answers `x = piecewise(@1, @1 /= 0)`; `@n1`
  stands for any integer, and the engine takes it as one unless a declaration says otherwise: General solve writes the families
  of a periodic equation with it (`x = 2*pi*@n1 + pi/6`), and `sin(pi/6 + 2*pi*@n1)` simplifies to `1/2`.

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
| 9 | `tg(x)` | `call tan(x)` (F7) | `call tan(x)` (F7) |
| 10 | `xtg(x)` | `x·call tan(x)` (F7) | `{xtg}·(x)` |
| 11 | `tg` | `t·g` | `{tg}` |

## 4. Multiplication

- **M1** Implicit multiplication happens when a token that can **end** an operand (number, name
  that is not a function, `)`, `]`, `!`, `!!`) is followed by a token that can **start** an operand
  (number, name, `(`, `[`, prefix `#n`), with or without whitespace between them.
- **M2** `*`, `·` and implicit multiplication denote the same operation. Their precedence is equal
  in `normal` mode; see P-table for `tight`.
- **M3** Two adjacent numbers multiply: `2 3` = `2·3` (the preview shows `2·3`).
- **M3a** A `.` with no digit after it is the product, as `*`, after a name, `)` or `]` (`m.m`, `(a+b).(c+d)`), after a
  superscript power (`m².v` = `m^2·v`, `m³. v` = `m^3·v`: a superscript holds no decimal point, so the dot after it cannot be
  one), and after a number only with whitespace before it: `[[1, 2], [3, 4]]^-1 . [5, 6]` and `2 . [1, 2]` multiply; `2.[1, 2]`,
  `2.5.[1, 2]` and a typed exponent (`m^2.v`) stay malformed numbers.

## 5. Function application

- **F1** `name(` is a **function application** if `name` is a built-in function or a
  user-defined function; otherwise it is `name·(…)`.
- **F2** A **built-in** function name followed by **one simple argument** is applied without
  parentheses (user-defined functions still need `(`; see F1).
  A simple argument is a single unsigned number literal or a single name that is
  not itself a function: `sin x`, `sinx` (character mode), `sin 2`, `sqrt 25` = `call sin(x)`, … .
  If a number, a plain name or `(` follows the simple argument by implicit multiplication
  (`sin 2x`, `sin x y`, `sinxy`, `sin x (x+1)`), the input is an **error** with the hint "write
  sin(2x) or sin(2)·x". The live preview
  always shows the parentheses.
- **F2a** A power after the simple argument is also ambiguous and an error: `sin x^2` → hint
  "write sin(x^2) or sin(x)^2". `sin -x` and `sin(x)` with a space before `(` behave as usual
  (`sin (x)` = `call sin(x)`; `sin -x` = error with hint).
- **F2b** Another function name after the simple argument starts a new factor:
  `sin x cos x` = `call sin(x)·call cos(x)`, which is how people write it.
- **F3** Arguments are comma-separated: `f(x, y)`.
- **F4** Calculus functions may be typed and are what commands generate:
  `diff(expr, var[, n])`, `int(expr, var[, a, b])`, `lim(expr, var, point[, dir])`,
  `sum(expr, var, a, b)`, `prod(expr, var, a, b)`, `taylor(expr, var, point, order)`.
  They are stored unevaluated until a command (e.g. Simplify) evaluates them. Over MCP, the
  `sum` and `prod` tools wrap the same forms with both bounds required.
- **F4a** A one-sided limit is `lim(expr, var, point, left)` or `lim(expr, var, point, right)`;
  any other fourth argument is the error `BadLimitDirection`. In character mode a word that is
  exactly `left` or `right` is not split (as `r·i·g·h·t` would be); inside a longer word the
  letters are split as usual.
- **F6** List generators: `vector(expr, k, n)` is the list of `expr` for `k` = 1 to `n`,
  `vector(expr, k, a, b)` for `k` from `a` to `b`, `vector(expr, k, a, b, step)` with that step (a
  negative step counts down), at most 1 000 elements; `iterates(f, x, x0, n)` is the list `x0`,
  `f(x0)`, `f(f(x0))`, … of `n + 1` terms. `k` and `x` are bound in the expression, as in `sum`.
  Simplify, Expand, Factor and approXimate evaluate a generator to a list whose elements are
  simplified; a range with no element, a zero step and a count above the cap are errors. `diff`,
  `int`, `lim`, `taylor`, `sum` and `prod` of a list apply to each element and give a list.
- **F6a** Command-valued forms, evaluated like the list generators: `iterate(f, x, x0, n)` is the `n`th term (`n = 0` is `x0`); `iterates(f, x, x0)` with no count lists the
  terms until one repeats an earlier one, the repeat included (compared exactly, or at the `digits` precision under approXimate; an error after 1 000 terms); `solve(eq, x)`,
  `solve(eq, [x, y])` and `solve([eq1, eq2], [x, y])` give the list of solutions (`[]` when there is none; a root that needs a condition on another letter is `x = piecewise(root, condition)`) or, for a system, its solution vector; `factor(u)` and `expand(u)` give the Factor (Rational) and
  Expand result. The unknown of `solve` is required. `[]` is the empty list.
- **F6b** `piecewise(v1, c1, v2, c2, …)`: the value of the first pair whose condition `c` (a relation, a chain or an `and`/`or` of them, R7) holds; an odd argument count adds a final `else` value. The conditions are read at relation
  level, as `solve`'s equation is. `sum` and `int` answer it for a parameter with a special case (`sum(r^n,n,1,m)` is `piecewise(m, r = 1, …)`).
- **F6c** `maximize(f, constraints)` and `minimize(f, constraints)`: the linear objective `f` at its best under linear constraints, one relation or chain or a list of them, read at
  relation level. The answer is a list of the optimal corner points followed by the value, `[[x = 4, y = 0], 12]`; `inf` or `-inf` when the objective is unbounded, and `[]` when no
  point meets the constraints. Every free name is an unknown, so there are no parameters; an unbounded answer lists them. No unknown is taken as non-negative unless a constraint or a declaration says so. Coefficients are rational numbers.
- **F6d** Inequality systems: `solve` of a list of relations, of a chain or of an `and` answers where all hold, and of an `or` where one of them does (one unknown only). `/=` solves in one unknown inside a list or a condition. In one unknown the pieces come as for one inequality (`1 < x^2 < 4`); in several
  unknowns a linear system answers one entry per corner point, `[x = 0, y = 4]`. A relation between lists of equal length holds element by element (`A . [x, y] <= b`).
- **F7** Reserved names: a function name that is reserved but not implemented (`grad`, `numerator`, `random`, …) is a function name in every position, like `sin`, and any use of it
  is the error "`name` is not implemented in AkinoCAS"; in character mode it takes part in the longest match (N2). It cannot be defined or declared. `chi` is a function only before `(`
  in both modes (it is also the Greek letter, N6). `dif`, `product` and `erfc` are spellings of `diff`, `prod` and `Erfc`, and the `arcsin` … `artanh` spellings (F5) of the inverse
  functions: reserved aliases that parse as the canonical function, with or without parentheses, and print as it. `sen`, `tg` and `ctg` are spellings of `sin`, `tan` and `cot` of a
  different kind: input spellings only, recognised solely directly before `(` (with or without a space), and only while the user has not defined that name — they are not reserved, the
  user can define them, and a definition wins. In character mode the spelling is recognised at the end of a letter run before `(` (`xtg(x)` = `x·call tan(x)`); anywhere else the letters
  stay letters (`tg` = `t·g`, `sen x` = `s·e·n·x`). An undefined spelling parses as the canonical function, so replies and files print `sin`, `tan`, `cot`; a user-defined `tg` keeps its
  typed name like any user function, canonical text included. `determinant` (for `det`) and `inverse` are spellings of the same kind: `determinant(M)` is `det(M)` and `inverse(M)`,
  which takes one argument, is the power `M^-1`. Statistics, finance and the utility-file functions are not reserved:
  F1 still reads `name(` of an unknown name as a product.
- **F5** Built-in function names in v1:
  - elementary: `sqrt`, `exp`, `ln`, `log`, `abs`, `sign`, `floor`, `ceil`;
  - trigonometric: `sin`, `cos`, `tan`, `cot`, `sec`, `csc`, `asin`, `acos`, `atan`, `acot`;
  - hyperbolic: `sinh`, `cosh`, `tanh`, `coth`, `asinh`, `acosh`, `atanh`;
  - linear optimization (F6c): `maximize`, `minimize`;
  - special: `erf`, `gamma`, `comb` (binomial coefficient), `max`, `min`, `mod`, `gcd`, `lcm`;
  - calculus (F4): `diff`, `int`, `lim`, `sum`, `prod`, `taylor`;
  - the reciprocal and inverse functions `sech`, `csch`, `asec`, `acsc`, `acoth`, `asech`, `acsch`; `step(x)` (`sign(x)/2 + 1/2`), `chi(a, x, b)` (`chi` is also the Greek letter: a function only before `(` in both modes, N6)
    and `perm(n, k)`; the conditional `if(r, t, f)` / `if(r)`, which the parser reads as `piecewise(t, r, f)` / `piecewise(1, r, 0)`;
  - vectors and matrices: `trace(m)`, `charpoly(m)` / `charpoly(m, x)` (`det(m - x*I)`, `x` is `w` when left out), `dimension(v)` (a matrix's row count), `element(v, k)` / `element(m, j, k)`, `identity_matrix(n)`, `cross(u, v)`, `rank(m)`, `nullspace(m)` (basis vectors as rows, `[]` when there is none), `adjugate(m)`, `minor(m, i, j)`, `cofactor(m, i, j)` and `eigenvectors(m)` (`[w = λ, v]` pairs; also typed `eigenvects`); `rref(m)` is a spelling of `row_reduce(m)`;
  - complex parts: `re`, `im`, `conj`, `phase`,
    also typed `conjugate` and `arg`; replies and files spell only `conj` and `phase`.

  `log(x)` is the natural logarithm (same as `ln(x)`), and `log(x, b)` is the logarithm to base
  `b`. The inverse functions also take the spellings `arcsin`, `arccos`, `arctan`, `arccot`,
  `arcsec`, `arccsc`, `arcsinh`, `arccosh`, `arctanh` and `arsinh`, `arcosh`, `artanh`, standing
  for `asin`, `acos`, … exactly as `dif` stands for `diff` (F7): reserved names, usable with or
  without parentheses like the canonical name, and printed as it in every reply and file.
  In character mode these names take part in the longest match (N2), so `max` is the function,
  not `m·a·x`. `mod`, `gcd`, `lcm` and `comb` evaluate on exact numbers.
  The special functions the engine prints — `BesselJ`, `Beta`, `Ci`, `Digamma`, `DiracDelta`, `Ei`, `Erfc`, `Heaviside`,
  `KroneckerDelta`, `LambertW`, `Li`, `LogGamma`, `Polygamma`, `Si`, `Zeta` — are typed exactly as printed: capitalised,
  case-sensitive, in every mode, with no lower-case alias (`si`, `ei`, `li` stay products and `zeta` stays the Greek letter); `BesselJ`,
  `Beta`, `KroneckerDelta` and `Polygamma` take two arguments, the rest one; `LambertW(z, k)` is the branch `k` of `LambertW`. Other engine-only functions (`RootOf`, …) cannot be typed in v1.
  `gamma` is also a Greek name: `gamma(` is the Gamma function, and `gamma` without `(` is the
  variable γ (no F2 shortcut for it).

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
| 13 | `arcsin(x)` | — | `call asin(x)` (F5); printed and stored as `asin(x)` |
| 14 | `arcsin x` | — | `call asin(x)` (F2 covers the spellings too) |
| 15 | `tg(x)` | `tg` not defined | `call tan(x)` (F7) |
| 16 | `tg(x)` | `tg(x) := x^2` defined | `call tg(x)` (a user definition wins, F7) |

## 6. Precedence and associativity

From lowest to highest:

| Level | Operators | Assoc. |
|---|---|---|
| 1 | `:=` (only at top level) | — |
| 1a | `or` `∨` (conditions only, R7) | left |
| 1b | `and` `∧` (conditions only, R7) | left |
| 2 | `=` `/=` `<` `<=` `>` `>=` | non-assoc. (`a<b<c` is a chain, R6) |
| 3 | binary `+` `-` | left |
| 4 | `*` `·` `/`, **and implicit multiplication in `normal` mode** | left |
| 4b | **implicit multiplication in `tight` mode** (with or without space) | left |
| 5 | prefix `-` `+` | — |
| 6 | `^` | right |
| 7 | postfix `!` `!!` | — |
| 8 | function application, `( )`, `[ ]`, atoms | — |

- **P1** `-x^2` = `−(x^2)`; `x^-2` = `x^(−2)` (prefix minus allowed as exponent start).
- **P2** `2^3^2` = `2^(3^2)`.
- **P3** `^` binds tighter than implicit multiplication in **both** modes: `2^3x` = `2^3·x`,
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

- **S1** Vectors: `[1, 2, 3]`. Matrices: `[[1, 2], [3, 4]]` (rows). Brackets are a matrix when
  every item is a non-empty vector, all of one length, and no cell is a relation or a chain.
  Any other brackets are a list of their items (`[[1, 2], [3]]`, `[1, [2, 3]]`): `det`, the
  inverse, products and sums of one are errors.
- **S2** Equations: `x^2 = 4`. Inequalities: `x > 0` (relations, level 2).
- **S3** Definitions: `a := 3`, `f(x) := x^2`, `g(x, y) := x y`. Left side must be a name or a
  name applied to distinct parameter names; otherwise error. A definition applies to the entries
  below it, the nearest one above an entry winning.
- **S3a** On the right side of `:=`, the defined name and the
  parameters are known names (so in character mode `f(rate) := 2rate` reads `rate` whole, and
  `f(x) := f(x-1)` calls `f`); built-in function names and the constants `pi`, `e`, `i`, `inf`
  cannot be defined or used as parameters; the right side may be a relation (`eq := x^2 = 4`).
- **S3b** A call replaces the parameters in the body by the arguments. An argument that is a
  variable name, or a list of names, is written in everywhere, also as the variable of a binder:
  with `g(x) := diff(x^3, x)`, `g(y)` is `diff(y^3, y)`. Any other argument, such as `2`, `pi` or
  `x + 1`, cannot be a binder's variable:
  - in a `sum`, `prod`, `vector`, `lim`, definite `int`, `solve`, `iterate` or `iterates` the
    variable stays, and the argument goes to the bounds, the points and the other places of the
    parameter: with `s(x) := sum(x^2, x, 1, 3)`, `s(5)` is `14`;
  - a `diff`, `taylor` or indefinite `int` is evaluated at the argument, as
    `iterate(…, x, argument, 1)`: with `g(x) := diff(x^3, x)`, `g(2)` is `12`;
  - where the body of the binder never mentions its variable, as in `slope(u, t) := diff(u, t)`,
    the parameter only names the variable and the argument is written in as it is.

  A name in an argument is not taken by the index of a `sum`, `prod` or `vector` of the body: the
  index is renamed with `_1`, `_2`, …, so with `h(p) := vector(r + p, r, 3)`, `h(r)` is
  `[r+1, r+2, r+3]`. An index that is itself a parameter and receives a name takes the argument.

  The variable of any binder is renamed in the same way when it is a parameter that receives such
  an argument and another argument uses its name: with `h(x, y) := diff(x*y, x)`, `h(3, x+1)` is
  `x+1`. Any other variable of an integral, limit, derivative or the other binders is the one the
  arguments are written in: with `d(u) := diff(u, t)`, `d(t^2)` is `2*t`.
- **S5** Declarations:
  `x :∈ Real (0, ∞)`, also typed `x :epsilon Real (0, inf)`.
  Only the whole input. The left side is one name, read in word mode as for `:=`, and not a
  reserved name. The domain is Real, Integer or Complex, in any case. The interval is one of
  the four, `(0, inf)`, `[0, inf)`, `(-inf, 0)`, `(-inf, 0]` (`∞` for `inf`), or absent
  (All); Complex takes none. Anything else is the error `BadDeclaration`. Canonical text:
  `x :∈ Real (0, inf)`.
  Any interval with exact bounds is also read, `b :∈ Real (1, inf)`, `Real [1, inf)`,
  `Real (-inf, 5]`, `Real (-1/2, 3)`: each bound is an integer, a decimal or a fraction with an optional
  minus, or `inf` / `-inf`; the left bound is less than the right one; an infinite end is open (`[1, inf]` is
  an error); `(-inf, inf)` is All. Bad bounds are `BadDeclaration`. Canonical text: the input form,
  `b :∈ Real (1, inf)`. The entry and the preview show the domain as `ℝ`, `ℤ` or `ℂ`.
  A declaration applies to the entries below it, like a definition (S3). A plot draws a curve only
  where its variables are in their declared ranges.
- **S4** Entry references: `#3` is replaced by **a copy** of entry 3's expression at parse time
  (snapshot semantics). Referencing a missing entry → error.

### Relations as operands — guess and check

- **R1** **Trailing `=`.** An input `expr =` (nothing after `=`, top level only) is accepted
  and means "store `expr = simplified expr`". `parse_input` returns `Input::Guess(expr)` (plain
  input gives `Input::Expr`), and the session builds `expr = Simplify(expr)`; there is no
  placeholder node in the tree. Plain `parse` rejects a trailing `=`.
- **R2** **Equation arithmetic.** A relation may be an operand of `+ - * / ^` or the single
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
- **R3** With inequalities, `±` works with any expression. Multiplying or dividing by a
  positive number keeps the direction, and by a negative number flips it. Anything else (a
  symbol, a function) is an error: "sign of k unknown". Two relations of different kinds cannot be
  combined; `=` with `=` and `<` with `<` (for `+` only) can.
- **R4** A relation anywhere else (inside a sum without `#n` or parentheses, or as an argument
  of a function with several arguments) is an error.
- **R5** A vector may hold relations, typed and in results: `[x + y = 3, x - y = 1]` (a
  system for Solve), `[a, b] = [c, d]` (an equality of equal-length vectors is also a system for
  Solve), `[w = 2, w = 3]` (`EIGENVALUES`), and also a mixed `[x = 1, 2]`. Lists of such
  vectors are lists, not matrices: `[[x = 1], [x = 2]]` (S1). Every other place in R4 is
  unchanged.

- **R6** A **chained relation** `a < x < b` is one expression (`Head::Chain`): two `<` or `≤` in
  ascending order, in either mix (`1 <= x < 5`). It is what Solve gives for a bounded piece of an
  inequality (`abs(x) < 3` → `-3 < x < 3`). Other chains (`a < b > c`, `a = b = c`, `a > b > c`)
  stay errors ("relations cannot be chained"). A chain is not a relation for R3: arithmetic on it is
  "a relation cannot be used here". Simplify and the other commands work on its three parts.
- **R7** **Conditions.** `and` and `or` (also typed `∧` and `∨`) join conditions: relations, chains
  and other `and`/`or`. `and` binds tighter than `or`, and both bind looser than relations:
  `x > 0 or y > 0 and z > 0` is `x > 0 or (y > 0 and z > 0)`. An operand that is no condition
  (`a and b`, `x > 0 and 3`) is an error, and so is arithmetic on a condition. The words are
  reserved, in lower case only; there is no `not` or `xor`. A condition goes where a relation goes: a
  line, a list, the right side of `:=`, the equation of `solve`, the constraints of `maximize` and
  `minimize`, and the conditions of `piecewise` and `if`, where a chain counts too. The canonical
  text uses the words; the entries, the preview, LaTeX and MathML show `∧` and `∨`.

## 8. Canonical form (storage format)

- **C1** On Enter, the parsed AST is printed in canonical form and that text is what is stored.
- **C2** Canonical text is parsed in a fixed context: word mode, explicit `*` everywhere (no
  juxtaposition), every `name(` is a function application, numbers in exact form.
  Example: input `2xy/3` (character mode, normal) → canonical `2*x*y/3`.
  Example: input `f(x+1)` with `f` not defined → canonical `f*(x+1)`.
- **C3** Property: `parse_canonical(print_canonical(e)) == e` for every AST `e` **in normal
  form** (property test). It cannot hold for arbitrary ASTs: `Int(-2)` and `Neg(Int(2))` print alike,
  and so do nested and flat sums. The **normal form** is whatever the parser produces; it is
  defined in [`architecture.md`](architecture.md) §4.1 (no negative literals, flat `Add`/`Mul` with
  ≥ 2 children, subtraction as `Add[a, Neg b]`, fixed arities). The property also holds for
  normal-form trees with **same-head groups** (an `Add` inside an `Add`, a `Mul` inside a `Mul`),
  which the canonical parser keeps (C7). The proptest generator produces only such trees, and a
  separate test checks that the parser's output is always normal form.
- **C4** The raw input text is also kept (`input` field) for history and editing, but is never
  re-parsed to obtain the meaning.
- **C5** Layout: `+`, `-`, relations and `:=` have a space on each side, a comma is followed
  by a space, and `*`, `/`, `^` have none: `2*x*y/3 + sin(x)^2 - 1 = 0`, `[1, 2]`,
  `f(x, y) := x*y`, `a/(b + c)`, `x^-2`. Parentheses appear only where the tree needs them.
- **C6** Engine-only nodes print as ordinary input: an exact fraction `Rational(3/4)` prints
  `3/4` and reads back as `Div(3, 4)` (the same value); an `Opaque` node or an engine function
  that is not built in prints as `name(args)` and reads back as a call. The value is kept, and
  C3's round trip covers parser output only.
- **C7** Nested groups. In canonical text only, an operand in explicit parentheses
  whose head is the same `Add` or `Mul` as its parent's stays one child: `2 + 3 + (x + 1)` reads
  back as `Add[2, 3, Add[x, 1]]`, and `(a*b)*c` as `Mul[Mul[a, b], c]`. The canonical printer
  parenthesises every same-head child, the first factor of a product included. Typed input still
  flattens. This keeps a part replaced by a rewriting command nested in the session file.

## 9. Errors

- **E1** Parse errors carry a byte span, a kind (with an English message) and an optional
  hint; the author line underlines the span.
- **E2** Hints are data (`Hint`), so the app can translate them, with English wording as the
  default. v1 gives hints for:
  - an ambiguous argument without parentheses (F2, F2a): `sin 2x` → "write sin(2x) or sin(2)·x",
    `sin x^2` → "write sin(x^2) or sin(x)^2", `sin -x` → "write sin(-x)"; both readings are valid
    input;
  - `log10(u)` and `log2(u)` in character mode, which N2 reads as `log` with the simple argument
    `10`/`2` followed by `(u)` (F2): `log10(x)` → "write log(x, 10)", `log2(8)` → "write log(8, 2)",
    with `u` as typed; a user-defined `log10`/`log2` is called as usual and gets no hint. In word mode
    the same input parses, as the product `log10·u`, and carries the warning "did you mean `log(x, 10)`?";
  - a malformed number made of digits and a `.` directly followed by a name, `(` or `[` (M3a):
    the whole input with that `.` replaced by `*` — `2.v` → "write 2*v", `m^2.v` → "write m^2*v";
    a trailing `.` (`1.`) gets no hint;
  - `:=` not at top level → "a definition must be the whole input: name := value";
  - an unknown `#n` → "the entries are #1 to #5", or "there are no entries yet".

  Other errors have no hint.
- **E3** Nesting is limited to 100 levels (`MAX_DEPTH`); deeper input is the error
  `TooDeep`. `(`, `[`, a function's parentheses, a sign, the operand of `^` and each postfix mark
  (`!`, `!!`) add a level. The limit protects the stack: one level costs about 2–4 KiB in release and 8–16 KiB in
  debug builds.
- **E4** An error from equation arithmetic (R2–R4) underlines the operand at fault, as typed
  (with its parentheses and a leading `-`); an operand that is a group of implicit factors (tight
  mode) is underlined as a whole:
  - `UnknownSign`: the factor or divisor whose sign is unknown or zero (the first one): `k #5` →
    `k`, `#5 / k` → `k`, `#5 * 0` → `0`;
  - `RelationOperand`: the relation that cannot be used there: `max(#4, 1)` → `#4`,
    `(a < b) = c` → `(a < b)`, `#5^2` → `#5`, `(x = 1)!` → `(x = 1)`, `#3 * #3` → the second
    `#3`;
  - `MixedRelations`: the first relation term that cannot be combined with the first relation:
    `#5 + #3` → `#3`, `#5 - #5` → `- #5`, `#6 + #6` → the second `#6`.

## 10. Comments

A comment is an entry that holds text instead of an expression: it explains a session between
its entries.

- **T1** A line whose first character after any whitespace is `"` is a comment, not an expression:
  `"A note`. The closing `"` is optional (`"A note"` is the same comment); a `"` before it
  escapes (T6). `"` alone, or `"` and spaces, is an empty comment: nothing is added. A comment
  keeps its trailing `=` as text. The same rule applies to the MCP `append`, where an empty
  comment is the error `empty comment`.
- **T2** A comment is one paragraph, wrapped to the width of the entry list. The author line stays
  a single line, so several paragraphs are several comments.
- **T3** `# ` at the very start makes the whole comment large and `## ` medium (1.5 and 1.25 times
  the normal size). `###`, `#x` and `#3` are not size markers.
- **T4** `->text<-`, the whole text of the comment (after an optional `# ` or `## `) between `->`
  and `<-`, centers the comment. The markers need at least one more character between them to be
  read as a pair of markers (`-><-` is an empty centered comment).
- **T5** `**text**` is bold and `*text*` italic, and they nest (`***both***`, `**a *b* c**`). A
  marker formats only where it **touches the word it marks**: it opens a style when what
  precedes it is the start of the text or a character that is not a letter or digit and what
  follows it is not a space, and it closes the style when what precedes it is not a space and
  what follows it is the end or a character that is not a letter or digit. An opening marker
  counts only when a later marker of the same kind can close it. Anything else is plain text,
  so a multiplication stays as typed: `6*x^2 + 11*x`, `2 * 3`, `a*b*c`, `3**2`, `*b*s` and
  `**open` are plain, while `a *b* c`, `(*b*)`, `**b**.` and `**3*x** is bold` format.
- **T6** `#n` links to entry n, with the same positions as `#n` in an expression. A click on a link,
  or `Enter` on the highlighted comment, follows it (`Tab` and `Shift+Tab` choose the link). The
  comment stores the entry's id, not its position, so the link follows the entry when others are
  inserted, deleted or moved, and edit (`F2`) shows the current `#n`. A link to an entry that was
  deleted reads `#?` and does nothing; undoing the deletion brings the link back. A `#n` with no
  such entry is the error `UnknownEntry`: the line stays in the author line, with the `#n`
  underlined. `\` makes the next character plain text: `\*`, `\#3`, `\\` and `\"`; a typed `#{`
  is plain text too.
