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

The parser receives a `ParseContext { input_mode, implicit_mul, known_names }`, where `known_names`
gives the built-in function names, constants, Greek names and the session's **user-defined names**
(with arity: variable vs function). (D)

## 2. Lexical rules

- **L1 (D)** Whitespace separates tokens. Between two operands it means multiplication (rule M1).
- **L2 (P)** Numbers: integers `123`; decimals `1.5`, `.5`; scientific notation `1.5e3` — see open
  question Q1. Whether a typed decimal is **exact** (`1.5` = 3/2) or an approximate float is open
  question Q8 (needed before P1.2).
- **L3 (D)** Operators and punctuation: `+ - * · / ^ ( ) [ ] , = := < > <= >= /= !`.
  Unicode synonyms (P): `−` (minus) = `-`, `×` = `*`, `≤` = `<=`, `≥` = `>=`, `≠` = `/=`.
- **L4 (P)** Names: a letter followed by letters, digits or `_`. Unicode Greek letters (`α`, `π`, …)
  are letters.
- **L5 (P)** Entry references: `#` followed by digits (`#3`).

## 3. Names: character mode vs word mode

- **N1 (D)** **Word mode:** a name token (L4) is one name: `xy` = `{xy}`.
- **N2 (D)** **Character mode:** a run of letters is split into names by **longest match against
  known names** (built-in functions, constants, Greek letter names, user-defined names), scanning left
  to right; any letter not starting a known name is a single-letter variable.
- **N3 (P)** In character mode a name containing `_` is never split: `v_0`, `my_rate` are single names.
- **N4 (P)** In character mode, digits directly after a letter are a separate number factor:
  `x2` = `x·2` (displayed `2x`). Use `x_2` for a subscripted name. — see open question Q2.
- **N5 (D)** Reserved constant names: `pi` (π), `e` (Euler's number, always), `i` (the imaginary
  unit when the session domain is complex; an ordinary variable in the real domain), `inf` (∞).
  Decided by the owner on 2026-12-02 (Q3). Derive did otherwise: `e` and `i` were free and the
  constants were typed `#e`/`#i` ([research/derive-reference.md](research/derive-reference.md) §4).
- **N6 (P)** Short Greek names collide with ordinary letter pairs in character mode: `xi`, `mu`, `nu`,
  `eta`, `phi`, `chi`, `psi`, `rho`, `tau`. With N2 as written, `2xi` would silently become `2ξ`
  instead of `2·x·i`. Open question Q6.
- **N7 (P)** Defining multi-letter names in character mode: `ab := 2` would read as `a·b := 2`
  (invalid). Proposal: the **left-hand side of `:=` is always read in word mode**, so `ab := 2`
  defines `{ab}`, which N2 then matches in later input. Open question Q7. This matches Derive,
  where character mode applied only to *undeclared* names: names with a value or a declared domain,
  and all functions, could be multi-letter in either mode (Derive manual §4.1). Proposed extension:
  a name introduced by a declaration (`declare x > 0`, later) is treated like a defined name.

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

## 5. Function application

- **F1 (P)** `name(` is a **function application** if `name` is a built-in function or a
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
- **F2a (P)** A power after the simple argument is also ambiguous and an error: `sin x^2` → hint
  "write sin(x^2) or sin(x)^2". `sin -x` and `sin(x)` with a space before `(` behave as usual
  (`sin (x)` = `call sin(x)`; `sin -x` = error with hint).
- **F2b (P)** Another function name after the simple argument starts a new factor:
  `sin x cos x` = `call sin(x)·call cos(x)`, which is how people write it.
- **F3 (P)** Arguments are comma-separated: `f(x, y)`.
- **F4 (P)** Calculus functions may be typed and are what commands generate:
  `diff(expr, var[, n])`, `int(expr, var[, a, b])`, `lim(expr, var, point[, dir])`,
  `sum(expr, var, a, b)`, `prod(expr, var, a, b)`, `taylor(expr, var, point, order)`.
  They are stored unevaluated until a command (e.g. Simplify) evaluates them.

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
| 12 | `fx` | character mode, `f(x) := x^2` defined | `f·x` (F2 covers built-ins only) (P) |

## 6. Precedence and associativity

From lowest to highest:

| Level | Operators | Assoc. | Label |
|---|---|---|---|
| 1 | `:=` (only at top level) | — | P |
| 2 | `=` `/=` `<` `<=` `>` `>=` | non-assoc. (`a<b<c` = error, P) | P |
| 3 | binary `+` `-` | left | D |
| 4 | `*` `·` `/`, **and implicit multiplication in `normal` mode** | left | D |
| 4b | **implicit multiplication in `tight` mode** (with or without space) | left | D |
| 5 | prefix `-` `+` | — | P |
| 6 | `^` | right | P |
| 7 | postfix `!` | — | P |
| 8 | function application, `( )`, `[ ]`, atoms | — | P |

- **P1 (P)** `-x^2` = `−(x^2)`; `x^-2` = `x^(−2)` (prefix minus allowed as exponent start).
- **P2 (P)** `2^3^2` = `2^(3^2)`.
- **P3 (P)** `^` binds tighter than implicit multiplication in **both** modes: `2^3x` = `2^3·x`,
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

- **S1 (P)** Vectors: `[1, 2, 3]`. Matrices: `[[1, 2], [3, 4]]` (rows). Ragged rows → error.
- **S2 (D)** Equations: `x^2 = 4`. Inequalities: `x > 0` (relations, level 2).
- **S3 (D)** Definitions: `a := 3`, `f(x) := x^2`, `g(x, y) := x y`. Left side must be a name or a
  name applied to distinct parameter names; otherwise error.
- **S4 (P)** Entry references: `#3` is replaced by **a copy** of entry 3's expression at parse time
  (snapshot semantics, ADR 0007). Referencing a missing entry → error.

### Relations as operands — guess and check (ADR 0018)

- **R1 (P)** **Trailing `=`.** An input `expr =` (nothing after `=`, top level only) is accepted
  and means "store `expr = simplified expr`". The parser returns `Relation(Eq, expr, Pending)`, and
  the session fills in the right side by running Simplify.
- **R2 (P)** **Equation arithmetic.** A relation may be an operand of `+ - * / ^` or the single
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
- **R3 (P)** With inequalities, `±` works with any expression. Multiplying or dividing by a
  positive number keeps the direction, and by a negative number flips it. Anything else (a
  symbol, a function) is an error: "sign of k unknown". Two relations of different kinds cannot be
  combined; `=` with `=` and `<` with `<` (for `+` only) can.
- **R4 (P)** A relation anywhere else (inside a sum without `#n` or parentheses, or as an argument
  of a function with several arguments) is an error, as today.

## 8. Canonical form (storage format)

- **C1 (P)** On Enter, the parsed AST is printed in canonical form and that text is what is stored.
- **C2 (P)** Canonical text is parsed in a fixed context: word mode, explicit `*` everywhere (no
  juxtaposition), every `name(` is a function application, numbers in exact form.
  Example: input `2xy/3` (character mode, normal) → canonical `2*x*y/3`.
  Example: input `f(x+1)` with `f` not defined → canonical `f*(x+1)`.
- **C3 (P)** Property: `parse_canonical(print_canonical(e)) == e` for every AST `e` **in normal
  form** (property test). It cannot hold for arbitrary ASTs: `Int(-2)` and `Neg(Int(2))` print alike,
  and so do nested and flat sums. The **normal form** is whatever the parser produces, and it is
  defined in P1.1 (Proposed: negative literals are `Neg(Int(n))`; `Add`/`Mul` are flat (n-ary); no
  `Add` with fewer than 2 arguments). The proptest generator produces only normal-form trees, and a
  separate test checks that the parser's output is always normal form.
- **C4 (P)** The raw input text is also kept (`input` field) for history and editing, but is never
  re-parsed to obtain the meaning.

## 9. Errors

- **E1 (P)** Parse errors carry a byte span and a message; the author line underlines the span.
- **E2 (P)** Hints for common mistakes: ambiguous argument without parentheses (F2), unbalanced
  parentheses, `:=` not at top level, unknown `#n`, chained relations.

## 10. Open questions

| # | Question | Proposal |
|---|---|---|
| Q1 | Scientific notation: is `2e3` the number 2000 or `2·e·3`? | `2e3` (digits, `e`, digits, no space) is 2000; write `2 e 3` or `2*e*3` for the product |
| Q2 | Character mode `x2`: `x·2`, error, or subscript `x₂`? | `x·2` (shown as `2x`); `x_2` for subscripts |
| Q3 | Reserve `e` and `i` as constants by default? | **Decided 2026-12-02** (N5): `e` always Euler's number; `i` the imaginary unit only when the complex domain is on, otherwise a variable |
| Q4 | Accept `×` and other Unicode operator synonyms? | yes (L3) |
| Q5 | Range selection inside n-ary sums/products (select `b+c` in `a+b+c+d`)? | not in v1 (single-node selection) |
| Q6 | Character mode: which Greek names are matched (Derive had only 12 Greek names: alpha beta gamma delta epsilon theta mu pi sigma tau phi omega — including `mu`, `tau`, `phi`, and avoiding `xi`, `nu`, `eta`, `chi`, `psi`, `rho`) (N6 collisions `xi`, `mu`, `nu`, `eta`, …)? | match only Greek names of 3+ letters that do not collide often (`alpha`, `beta`, `gamma`, `delta`, `theta`, `lambda`, `sigma`, `omega`, …) plus `pi`; the short ones (`xi`, `mu`, `nu`, `eta`, `phi`, `chi`, `psi`, `rho`, `tau`) only in word mode or typed as Unicode (`ξ`, `μ`) — needed before P1.6 |
| Q7 | How are multi-letter names defined in character mode (N7)? | LHS of `:=` always read in word mode; Derive's rule agrees (declared names are multi-letter in any mode) — needed before P1.6 |
| Q8 | Is a typed decimal exact (`1.5` = 3/2) or approximate? (Derive stored all numbers as exact rationals; symplex has no float node, spike S1 §2) | exact (exact-first principle); `N` converts to approximate — needed before P1.2 |
