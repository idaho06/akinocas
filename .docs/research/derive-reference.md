# Derive reference — how Derive worked and how it was used for teaching

- **Date:** 2026-12-02
- **Purpose:** to replace the unverified recollections in [vision §2](../vision.md) with facts, and to
  collect the features and the *feel* that AkinoCAS may draw on. AkinoCAS is **not** a Derive clone:
  §1–§9 describe Derive; only §10–§11 say what AkinoCAS might adopt, and everything there is
  **Proposed** until the owner confirms it.
- **Status of this file:** §1–§9 are facts from the sources below (checked against the source text;
  items marked **Unverified** were read through poor OCR). §10–§11 are **Proposed**.

## 0. Sources

| Short name | Source | Derive version | Notes |
|---|---|---|---|
| **M** | *Derive User Manual*, version 3.14 (Soft Warehouse, 1996). Owner's copy (OCR text). | 3.14 | Reference for behaviour. Section numbers below are the manual's (M 4.10 = section 4.10). |
| **G** | Jerry Glynn, *Exploring Math from Algebra to Calculus with Derive*, 3rd ed. (MathWare, 1992). Owner's copy (OCR text, poor quality around screenshots). | 2.5x | Reference for **how people used it**: keystroke recipes and classroom activities. Chapter numbers below are the book's (G ch7). |
| — | `DERIVE_3.14.zip` in the owner's folder (DERIVE.EXE, help file, `.MTH` utility and `.DMO` demo files) | 3.14 | Not run. Could be run in DOSBox for a hands-on feel (owner question). |

Version differences matter in plotting: the book's 2D-plot menu is
`Center Delete Help Move Options Plot Quit Scale Ticks Window Zoom`; in 3.14 `Ticks` became part of
`aXes` and `Range` was added. Quotations are short and attributed; everything else is paraphrased.

## 1. The screen and the command model (M ch1–3)

- The bottom of the screen, from the bottom up:
  - a **status line**: the highlighted entry's *annotation* (provenance, see §3), free memory, `Ins`
    or overwrite, the window type;
  - a **message line**: what to do next ("Enter option"), the compute time ("Compute time: 0.1
    seconds"), and errors;
  - a two-line **command menu**: `COMMAND: Author Build Calculus Declare Expand Factor Help Jump soLve
    Manage Options Plot Quit Remove Simplify Transfer Unremove moVe Window approX`.
- **One capital letter per command is its hotkey.** It is the first letter unless that clashes,
  hence so**L**ve, mo**V**e, appro**X**. Sub-menus nest (for example `Window Split Vertical`).
  Esc goes back one level and also aborts a long computation.
- **Commands act on the highlighted entry by default.** A command opens a one-line dialog whose first
  field is the entry number, pre-filled with the highlighted entry, so **Enter accepts it**. This is
  why the book's recipes read "F (for Factor), Enter, R (for Rational)" (G ch1).
- **Dialogs** mix two kinds of field:
  - *selection fields*: the options are listed, the current one is highlighted, and typing an
    option's first letter selects it and moves to the next field;
  - *data fields*: editable text, pre-filled with defaults.

  Tab and Shift-Tab move between fields, Enter runs, Esc aborts. Example:
  `FACTOR: Amount: Trivial Squarefree Rational raDical Complex`, followed by a variables prompt.
- **Ctrl-Enter means "do it, and simplify the result"** everywhere: on the author line, in Build, in
  Substitute, in the calculus prompts, and when loading a file.
- Help is organised by subject (editing, functions, algebra window, 2D plot, 3D plot, utility files,
  current state); F1 gives help while editing.
- Windows can be split horizontally or vertically, or overlaid; each one is designated as Algebra,
  2D-plot or 3D-plot. F1 and Shift-F1 cycle between windows.
  - **Splitting an algebra window forks the derivation**: there are two expression lists from then
    on (M ch2).
  - Each plot window has its own plot list and scales.
  - The book's standard layout is algebra on the left and a 2D plot on the right (G ch1–3).

## 2. Entries, labels, highlighting (M ch3)

- **Author** (`A`) opens the author line. Enter adds the expression as the next entry `#n:`
  **without simplifying it**, typeset in 2D. A syntax error beeps and puts the cursor where the
  error was found.
- Typing **`expr =` then Enter** shows `expr = value` in one entry. The book builds a whole idiom on
  this (§9).
- **Labels are stable.** moVe keeps the numbers (the list can be out of order), Manage Renumber
  renumbers explicitly and updates `#n` in annotations, and Save renumbers too. `#n` always means a
  whole entry.
- **Highlighting:**
  - Up and Down move between entries; PgUp and PgDn move half a screen; Ctrl-PgUp and Ctrl-PgDn go
    to the first and last entry; Jump goes to entry `n`.
  - **Inside an entry:** Right and Left move to the next or previous operand of the current operator
    (terms of a sum, factors of a product); Down descends one level; Up ascends one; Home and End go
    to the first and last operand; Ctrl-Left and Ctrl-Right scroll a wide expression.
  - In a matrix, Right moves to the next row and Down to the row's first element.
- **A command on a highlighted subexpression** (M 4.2 on Simplify, M 4.4 on Expand, M 4.6 on
  Factor; checked by hand in Derive 3.14, §2a). Rewriting commands return a copy of the whole entry
  with only that part transformed. Commands that build something from their input (Calculus, soLve)
  return a result built from the part alone. The annotation is then primed, as in `Simp(#3')`; the
  prime marks a partial transformation.
- **While authoring:**
  - **F3** inserts the highlighted (sub)expression at the cursor, and **F4** inserts it in
    parentheses. This works in any prompt, Substitute included; the book uses it constantly.
  - **F6** switches the arrow keys between line editing and moving the highlight, so you can go and
    pick a subexpression in the window without leaving the prompt.
  - Ctrl-U re-inserts the previous line.
  - Line editing uses WordStar Ctrl keys.
- **Build** is calculator-style construction: pick an operand (highlight it or type it), pick an
  operator or function, pick the next operand, then Done. Its uses:
  - doing the same thing to both sides of an equation (§9);
  - **extracting a subexpression into its own entry**.

  The annotation records the build, for example `9*10`.
- **Remove** and **Unremove** delete or restore a block of entries; **moVe** reorders entries.

## 2a. Hands-on checks: commands on a highlighted part (Derive 3.14 in DOSBox, owner, 2026-12-03)

Every test: author the entry, highlight a part, run the command, press Enter at every prompt.

| Command | Entry, highlighted part | New entry | Annotation |
|---|---|---|---|
| Simplify | `2 + 3 + (x^2 − 1)/(x − 1)`, the fraction | `2 + 3 + (x + 1)` | `Simp(#18')` |
| Expand | `(a + b)^2 + (c + d)^2`, `(a + b)^2` | `(a^2 + 2·a·b + b^2) + (c + d)^2` | `Expd(#20')` |
| approX | `√2 + π`, `√2` | `1.41421 + π` | `Approx(#23')` |
| Factor (Rational) | `(a^2 + 2·a·b + b^2) + (c + d)^2`, the first sum | `(a + b)^2 + (c + d)^2` | `Fctr(#21')` |
| Calculus Differentiate | `(a + b)^2 + (c + d)^2`, `(a + b)^2` | `d/da (a + b)^2`, **the part only**, unevaluated | `Dif(#20',a)` |
| soLve | `x^2 − 4 = y`, `x^2 − 4` | `x = 2` and `x = −2`: **the part only**, solved as `x^2 − 4 = 0`, **one entry per solution** | `Solve(#26')` |

Findings:

1. **Two kinds of command.**
   - Rewriting commands (Simplify, Expand, Factor, approX) return a copy of the whole entry with
     only the part replaced. The rest of the entry stays untouched: `2 + 3` is not added up.
   - Building commands (Calculus, soLve) use the part alone.
2. **The replaced part stays nested**, in parentheses: `2 + 3 + (x + 1)`, not `2 + 3 + x + 1`.
   A later command on the whole entry merges the nested sum. In one example, Factor Rational on the
   whole `(a^2 + 2·a·b + b^2) + (c + d)^2` found nothing to factor and returned
   `a^2 + 2·a·b + b^2 + (c + d)^2` with annotation `Fctr(#21)`.
3. **Prompts.**
   - Every command prompts `<COMMAND> expression: #n`, editable and pre-filled with the label of the
     whole entry (not `#n'`). Enter keeps the highlighted part as the target. Simplify prompts too.
   - Variable prompts offer **only the part's variables**:
     - Expand and Factor show `Return for all or select 1: a,b`, and Enter means all of them;
     - Differentiate pre-fills the first of them alphabetically (`a`), and `Order:` defaults to 1.
   - soLve asks no variable when the part has only one.
   - Factor's amount menu has **Rational** highlighted as the default.
4. **Afterwards** the whole new entry is highlighted, and the message line shows `Compute time: …`.
5. **Precision:** approX gives 6 significant digits by default (`1.41421`).
6. **Exact integers:** `1000!` simplifies to its full exact value (seen in entries `#15`–`#16`).
7. **Angles are radians by default:** `sin(30)` approximates to `−0.988032`. Simplify leaves
   `sin(1)` exact, `sin(π)` simplifies to `0`, and approX of `sin(1)` gives `0.841470` (6 significant
   digits, trailing zero shown).

## 2b. Checks for Phase 4 (asked 2026-12-04; checks 1–4 done 2026-12-04, checks 6–13 done 2026-12-05, check 5 optional)

The owner agreed to run these in Derive 3.14 under DOSBox (ADR 0024 §3, §8). For each check,
press Enter at every prompt and send a screenshot that shows the new entries and the annotation
line. Record the results here and remove "pending".

1. **Term order with several variables** (P4.9) — **done**, owner, 2026-12-04, fresh session,
   default settings:

   | # | Entry | Command | Result | Annotation |
   |---|---|---|---|---|
   | 1 | `(x + y + 1)^2` | Expand | `x^2 + 2·x·y + 2·x + y^2 + 2·y + 1` | `Expd(#1)` |
   | 2 | `y^2 + 3 + x*y + x^3` | Simplify | `x^3 + x·y + y^2 + 3` | `Simp(#3)` |
   | 3 | `(b + a + 2)^2` | Expand | `a^2 + 2·a·b + 4·a + b^2 + 4·b + 4` | `Expd(#5)` |
   | 4 | `1/(x^2 - 1)` | Expand | `1/(2·(x − 1)) − 1/(2·(x + 1))` | `Expd(#7)` |

   Findings:
   - **The order of a polynomial sum is lexicographic, with the variables in alphabetical
     order:**
     - terms are sorted by descending power of the first variable;
     - ties are broken by descending power of the next variable;
     - the constant comes last.

     So `2·x·y` comes before `2·x`, and `2·x` before `y^2`. It is not total degree, which
     would put `y^2` before `2·x`.
   - **The typed order does not matter:** `(b + a + 2)^2` gives `a` first.
   - **Factors in a product are alphabetical too:** `2·a·b` and `x·y`, with the number first.
   - **Simplify sorts as well,** not only Expand (row 2).
   - **Partial fractions** keep the factor order of the denominator's roots: `x − 1`, then
     `x + 1`. The numerators are `1` over `2·(…)`, a number times a factor, not `1/2·1/(x − 1)`.
2. **approX with free variables** (P4.14) — **done**, owner, 2026-12-04, same session:

   | # | Entry | Command | Result | Annotation |
   |---|---|---|---|---|
   | 1 | `x + SQRT(2)` | approX | `x + 1.41421` | `Approx(#9)` |
   | 2 | `SIN(x) + pi*x` | approX | `SIN(x) + 3.14159·x` | `Approx(#11)` |

   Findings:
   - **A free variable stays a symbol.** Every numeric subterm becomes a 6-digit decimal: `√2`
     becomes `1.41421` and `π` becomes `3.14159`.
   - **A function of a free variable stays as it is** (`SIN(x)`).
   - **The coefficient goes in front of the variable** (`3.14159·x`).
   - **approX does not reorder the sum:** `SIN(x)` stays first.
3. **Matrix function names** (P4.18b) — **done**, owner, 2026-12-04, same session. `#13` is the
   authored `[[1, 2], [3, 4]]`; each input was authored, then simplified:

   | Authored | Shown as | Simplify result | Annotation |
   |---|---|---|---|
   | `DET(#13)` | `DET [[1, 2], [3, 4]]` | `−2` | `Simp(#14)` |
   | `#13^-1` | `[[1, 2], [3, 4]]^−1` | `[[−2, 1], [3/2, −1/2]]` | `Simp(#16)` |
   | ``#13` `` | ``[[1, 2], [3, 4]]` `` | `[[1, 3], [2, 4]]` | `Simp(#18)` |
   | `ROW_REDUCE(#13)` | `ROW_REDUCE [[1, 2], [3, 4]]` | `[[1, 0], [0, 1]]` | `Simp(#20)` |
   | `EIGENVALUES(#13)` | `EIGENVALUES [[1, 2], [3, 4]]` | `[w = √33/2 + 5/2, w = 5/2 − √33/2]` | `Simp(#22)` |

   Findings:
   - **Names:** `DET`, `ROW_REDUCE` and `EIGENVALUES` are Derive's names. The inverse is
     `A^-1`, with exact fractions.
   - **Transpose is a postfix backquote**, ``A` ``. Derive shows it after the matrix's
     bracket.
   - **EIGENVALUES gives one entry: a vector of equations in the variable `w`.** It is not one
     entry per value, as soLve gives.
   - **Each `#13` was replaced by a copy of the matrix when authored,** as our S4 does.
   - **A function applied to a matrix is shown without parentheses:** `DET [matrix]`. The
     brackets group the argument.
   - Eigenvectors were not checked.
4. **Branch** (P4.10, P4.15, P4.19) — **done**, owner, 2026-12-04, same session, domain Real.
   `Branch := …` was authored as an entry, and it took effect for the entries after it:

   | Branch | `(-8)^(1/3)`, Simplify | `x^3 = -8`, soLve | `SQRT(x^2)`, Simplify |
   |---|---|---|---|
   | Any | `−2` | `x = −2`, `x = 1 + √3·î`, `x = 1 − √3·î` | `x` |
   | Real | `−2` | the same three entries | `\|x\|` |
   | Principal | `1 + √3·î` | the same three entries | `\|x\|` |

   Findings:
   - **Branch changes Simplify only.** soLve gives every root, complex ones included, under all
     three branches, in the Real domain too. Each root is its own entry, annotated `Solve(#n)`.
   - **Principal:** odd roots of negative numbers take the principal complex value.
   - **Real:** odd roots of negative numbers take the real root. `√(x²)` is `|x|`.
   - **Any:** the real root as well, and `√(x²)` is `x`. Any picks the simplest branch:
     `(x²)^(1/2)` → `x`.
   - The setting is an assignment entry, `Branch := …`. We plan it as a Simplify option
     (ADR 0019, ADR 0024 §7), so here we differ from Derive.
5. **Degrees** (optional; P4.8 proposes a rule until then):
   1. author `Angle := Degree`;
   2. `SIN(30)`, Simplify;
   3. `ASIN(1/2)`, Simplify.
6. **A leading negative term** (P4.9) — **done**, owner, 2026-12-05, fresh session, default
   settings, each entry simplified:

   | Entry | Result | Lexicographic order (check 1) would give |
   |---|---|---|
   | `5 - x` | `5 - x` | `-x + 5` |
   | `1 - x^2` | `1 - x^2` | `-x^2 + 1` |
   | `y - x` | `y - x` | `-x + y` |
   | `2*x + 1 - x^2` | `-x^2 + 2·x + 1` | the same |
   | `1 - 2*x - x^2` | `-x^2 - 2·x + 1` | the same |
   | `-x - 1` | `-x - 1` | the same |

   Finding: the order is check 1's, except that **a sum of exactly two terms whose first term
   is negative and second positive is written `positive − negative`**. With three or more
   terms, or two negative terms, a leading minus stays. Check 1's partial fractions
   `1/(2·(x − 1)) − 1/(2·(x + 1))` fit the same rule.

7. **Factor order** (P4.12) — **done**, owner, 2026-12-05, default settings, each entry
   factored with Enter at every prompt (`Fctr(#n)`):

   | Entry | Factor |
   |---|---|
   | `4*x + 6*y` | `2·(2·x + 3·y)` |
   | `2*x^2 - 2` | `2·(x + 1)·(x − 1)` |
   | `(x^2 - 1)/(x^2 + 2*x + 1)` | `(x − 1)/(x + 1)` |

   Finding: the number comes first, and **`x + 1` comes before `x − 1`**. symplex gives
   `(x − 1)·(x + 1)`. A quotient is cancelled and then factored.

8. **Constants in other sums** (presentation pass) — **done**, owner, 2026-12-05, default
   settings:

   | Entry | Command | Result |
   |---|---|---|
   | `1 + SIN(x)` | Simplify | `SIN(x) + 1` |
   | `x + (-8)^(1/3)` | Simplify (Branch Principal) | `x + 1 + √3·î` |
   | `(x + 1)^2/(x - 1)` | Expand | `4/(x − 1) + x + 3` |
   | `2*SIN(x)*COS(x) - 2` | Simplify | `2·SIN(x)·COS(x) − 2` |

   Finding (with check 2's `SIN(x) + 3.14159·x`): in a sum that is not a polynomial, the terms
   with a variable that are not polynomial terms come first, then the polynomial terms in check
   1's order, then the constants, with the real part before the `î` part.

9. **Vector and matrix products** (P4.18a) — **done**, Claude, 2026-12-05, with `just derive`
   (Derive 3.14 headless, default settings, each entry simplified):

   | Entry | Result |
   |---|---|
   | `[1,2]*[3,4]` | `11` |
   | `[[1,2],[3,4]]*[1,1]` | `[3,7]` |
   | `[[1,2],[3,4]]^(-1)` | `[[-2,1],[3/2,-1/2]]` |
   | `[[1,2],[2,4]]^(-1)` | `[[1,2],[2,4]]^(-1)` (singular: echoed) |

   Finding: vector times vector is the dot product, and matrix times vector takes the vector
   as a column.

10. **Factor raDical and Complex; factor order** (P4.13, P4.12) — **done**, Claude, 2026-12-05,
    with `just derive` (keys `f 1 enter <amount> enter enter`):

    | Entry | Amount | Result |
    |---|---|---|
    | `x^2-2` | raDical | `(x+√2)·(x−√2)` |
    | `x^2+2` | Complex | `(x+√2·î)·(x−√2·î)` |
    | `x^4-4` | raDical | `(x+√2)·(x−√2)·(x^2+2)` |
    | `x^4-4` | Complex | `(x+√2)·(x−√2)·(x+√2·î)·(x−√2·î)` |
    | `x^2-x-1` | raDical | `(x+√5/2−1/2)·(x−√5/2−1/2)` |
    | `x^4+1` | raDical | `(x^2+√2·x+1)·(x^2−√2·x+1)` |
    | `x^4+1` | Complex | `(x+√2/2+√2·î/2)·(x+√2/2−√2·î/2)·(x−√2/2+√2·î/2)·(x−√2/2−√2·î/2)` |
    | `x^3-2` | raDical | `(x−2^(1/3))·(x^2+2^(1/3)·x+2^(2/3))` |
    | `x^5-x-1` | raDical | unchanged |
    | `x^3+x^2` | Rational | `x^2·(x+1)` |
    | `x^2/2-1/2` | Rational | `(x+1)·(x−1)/2` |

    Findings: the factors are monic; after the number come powers of the variable itself, then
    linear factors (real constants descending, then complex ones by real part, then imaginary
    part, both descending), then factors of higher degree. In a polynomial with an irrational
    coefficient the terms keep check 1's order (`x^2 + √2·x + 1`).
11. **Rational coefficients** (presentation pass) — **done**, Claude, 2026-12-05, with
    `just derive`, Simplify:

    | Entry | Result |
    |---|---|
    | `INT(x^2,x)` | `x^3/3` |
    | `SUM(k,k,1,n)` | `n·(n+1)/2` |
    | `TAYLOR(SIN(x),x,0,5)` | `x^5/120 − x^3/6 + x` |
    | `(-1)^(1/3)` | `1/2 + √3·î/2` |
    | `-x^2/8+3*x/4+3/8` | `−x^2/8 + 3·x/4 + 3/8` |
    | `TAYLOR(SQRT(x),x,1,2)` | `−(x^2 − 6·x − 3)/8` (symplex gives the expanded form) |

    Finding: a rational coefficient `p/q` of a product is written as a quotient,
    `p·rest/q`; a number alone stays `1/2`.
12. **Systems; matrix functions** (P4.15b, P4.18b) — **done**, Claude, 2026-12-05, with
    `just derive` (soLve: keys `l 1 enter`; Simplify: `s enter`):

    | Entry | Command | Result |
    |---|---|---|
    | `[x+y=3,x-y=1]` | soLve | `[x = 2, y = 1]`, annotation `Solve(#1)` |
    | `[x^2+y^2=1,y=x]` | soLve | a beep and "No solutions found" (owner's screenshot), although `x = y = ±√2/2` are solutions: Derive 3.14 solves linear systems only |
    | `[x+y=1,x+y=2]` | soLve | a beep, nothing added: no solution ("No solutions found") |
    | `DET([[1,2],[3,4]])` | Simplify | `−2` |
    | `DET([[a,b],[c,d]])` | Simplify | `a·d − b·c` |
    | ``[[1,2],[3,4]]` `` | Simplify | `[[1,3],[2,4]]` |
    | ``[1,2,3]` `` | Simplify | `[1,2,3]` in linear output |
    | `ROW_REDUCE([[1,2],[2,4]])` | Simplify | `[[1,2],[0,0]]` |
    | `EIGENVALUES([[2,0],[0,3]])` | Simplify | `[w = 2, w = 3]` |
    | `EIGENVECTORS([[2,0],[0,3]])` | Simplify | not a function: read as the product `eigenvectors·[…]` |

    Findings: a system's solution is one vector of equations; no solution is a beep and
    "No solutions found" on the status line; Derive 3.14 misses the solutions of a nonlinear
    system (AkinoCAS finds them: a deliberate departure from ADR 0020, confirmed by the owner on 2026-12-05); Derive
    3.14 has no eigenvectors function.
13. **Constant terms** (presentation pass) — **done**, Claude, 2026-12-05, with `just derive`,
    Simplify:

    | Entry | Result |
    |---|---|
    | `1+pi` | `pi + 1` |
    | `1+SQRT(2)` | `SQRT(2) + 1` |
    | `5/2+SQRT(33)/2` | `SQRT(33)/2 + 5/2` |
    | `-1/2` | `-1/2` |

    Findings: among the real constant terms of a sum, irrational ones (radicals, `π`) come before
    plain numbers; a negative fraction reads `−1/2`. The order of `EIGENVALUES` results is
    Derive's solver's (`[w = 2, w = 3]` for `[[2,0],[0,3]]`, the larger first for
    `[[1,2],[3,4]]`), so AkinoCAS keeps symplex's order there.

## 2c. Checks for Phase 5 (Claude, 2026-12-05, with `just derive`; Unverified until a test pins each)

Command defaults and commands on a part, for the registry's defaults (implementation-plan P5.1,
P5.2, P5.3b). Every run presses Enter at every prompt unless a value is shown; `right` highlights
the first operand of the entry (the part).

14. **The default variable** (Calculus Differentiate, the same prompt for every calculus command
    and soLve). Differentiate with Enter at every prompt:

    | Entry | Default | | Entry | Default |
    |---|---|---|---|---|
    | `y^2*x^3` | `x` | | `b*y` | `y` |
    | `a*x`, `w*x`, `x*z`, `y*x` | `x` | | `b*z`, `n*z`, `z*b^2` | `z` |
    | `y*z`, `w*y` | `y` | | `a*b`, `a*t` | `a` |
    | `b*c` | `b` | | `t*u`, `k*n`, `p*q*r` | first alphabetically |

    Finding: **`x`, then `y`, then `z`, then the first in alphabetical order.** This refines §2a
    finding 3 ("the first alphabetically"), whose example had only `a` and `b`. The order of
    Differentiate defaults to 1 (`DIF(y^2*x^3, x)`, annotation `Dif(#1,x)`).
15. **Calculus defaults on a whole entry** (Enter at every prompt):

    | Command | Entry | Result | Annotation |
    |---|---|---|---|
    | Integrate | `z*b^2` | `INT(z*b^2, z)`: blank bounds, indefinite | `Int(#1,z)` |
    | Limit | `sin(t)/t` | `LIM(sin(t)/t, t, 0, 0)`: point 0, from both sides | `Lim(#1,t)` |
    | Sum | `z*k^2` | `SUM(z*k^2, z, 1, n)`: from 1 to `n` | `Sum(#1,z)` |
    | Product | `z*k^2` | `PRODUCT(z*k^2, z, 1, n)` | `Product(#1,z)` |
    | Taylor | `exp(q*w)` | `TAYLOR(exp(q*w), q, 0, 5)`: point 0, degree 5 | `Taylor(#1,q)` |

    The default variable follows check 14 (Sum of `z*k^2` sums over `z`, not `k`). Keys that
    complete with every default: Differentiate `c d enter enter enter` (expression, variable,
    order); Integrate, Limit, Sum, Product and Taylor `c <letter>` and five `enter`s (four, or
    six, leave Derive at a prompt). The prompts were not read one by one.
16. **soLve with several variables** asks for the variable, pre-filled by check 14's rule:
    `a*x + b = 0` → `x = -b/a`, `b*t + c = 0` → `b = -c/t`, annotation `Solve(#1)` (no variable).
    After a soLve with several roots (`x^2 = 4` → `#2: x = 2`, `#3: x = -2`), **the last new
    entry is highlighted**.
17. **Commands on a part** (the pre-Phase-6 checklist; entry `(a+b)^2 + (c+d)^2`, part
    `(a+b)^2`):

    | Command | Result | Annotation | Kind |
    |---|---|---|---|
    | Integrate | `INT((a+b)^2, a)` | `Int(#1',a)` | Build |
    | Limit | `LIM((a+b)^2, a, 0, 0)` | `Lim(#1',a)` | Build |
    | Taylor | `TAYLOR((a+b)^2, a, 0, 5)` | `Taylor(#1',a)` | Build |
    | Sum | `SUM((a+b)^2, a, 1, n)` | `Sum(#1',a)` | Build |
    | Product | `PRODUCT((a+b)^2, a, 1, n)` | `Product(#1',a)` | Build |
    | Manage Substitute, value `2` | `2 + (c+d)^2` | `Sub(#1)` | Rewrite |

    Findings:
    - the calculus commands build from the part alone, like Differentiate (ADR 0021 §1 holds);
    - **Substitute on a part asks one value, the replacement for the part itself** (not one per
      variable), and rewrites the whole entry. Every copy equal to the part is replaced:
      `(a+b)^2 + c*(a+b)^2` → `2 + c*2`. This matches ADR 0018's "replaces every structurally
      equal subtree". Its annotation is `Sub(#1)`, **without** the prime the other commands on a
      part show;
    - on a whole entry, Substitute asks one value per variable, each pre-filled with its name
      ("Enter replacement for b"), and Enter at every prompt returns the entry unchanged,
      `Sub(#1)`.

## 2d. Checks for Phase 6 (Claude, 2026-12-06, with `just derive` and screenshots; Unverified until a test pins each)

Select mode, prompts and `Esc` (implementation-plan P6.0). Derive has no separate select mode:
the arrows move the highlight between entries and inside them, and a command applies to whatever
is highlighted. Every run starts with the last entry highlighted.

18. **Where the selection starts.** From a highlighted entry, `→` **and** `←` both highlight its
    first operand: `(a+b)^2 + c·sin x` → `(a+b)^2`; `x/(y+1)` → `x` (the numerator); `x^3` → `x`
    (the base); a matrix `[[1,2],[3,4]]` → the first row.
19. **The arrows inside an entry** (`(a+b)^2 + c·sin x` unless shown):

    | Keys from the entry | Highlighted |
    |---|---|
    | `→ →` | `c·sin x` (the next operand) |
    | `→ → →` | still `c·sin x`: at the last operand `→` does nothing (no wrap) |
    | `a+b+c`, `→` four times | `c`: no wrap |
    | `→ ←` | `(a+b)^2` |
    | `→ ↓` | `a + b` (the base of the power) |
    | `→ ↓ ↓` | `a` (the first term of the sum) |
    | `→ → ↓ →` | `sin x` (the second factor of `c·sin x`) |
    | `→ → ↓ → ↓` | `x` (the function's argument) |
    | `→ End` | `c·sin x` (the last operand) |
    | `a+b+c+d`, `→ End Home` | `a` (the first operand) |
    | `x/(y+1)`, `→ →` | `y + 1` (the denominator) |
    | `x^3`, `→ →` | `3` (the exponent) |
    | matrix, `→ →` | the second row |
    | matrix, `→ ↓` | `1`, the row's first element (M ch3) |
    | `→ ↑` | the whole entry |
    | `→ ↓ ↑ ↑` | the whole entry: `↑` from the top operand selects the entry |
    | two entries, `→ ↑ ↑` on `#2` | `#1`: at the whole entry `↑` moves to the previous entry |

    So the selection is the entry's own navigation: there is no state between "the whole entry"
    and "a part". For AkinoCAS, `↑` at the whole entry leaves Select (P, ADR 0027 §8 keeps Select
    a mode of its own).
20. **The expression prompt** (`SIMPLIFY expression: #2`): the cursor sits on the number, in
    overwrite mode.
    - Typing a digit picks that entry: `s 1 enter` with `#2` highlighted gives `Simp(#1)`.
    - Typing a letter overwrites only the number (`#x`), and Enter gives "Syntax error detected at
      cursor": an expression has to replace the `#` too.
    - With a part of `#1` highlighted, `s 1 enter` keeps the part: `(x^2-1)/(x-1) + 2 + 3` →
      `(x + 1) + 2 + 3`, `Simp(#1')`. Afterwards the whole new entry is highlighted.
21. **`Esc`** (the run then types `t`, so the screen shows where `Esc` left Derive):
    - in a submenu (`c esc`, `m esc`): back to the main menu;
    - in any prompt of a Calculus command (expression, variable, order): the whole command is
      dropped and Derive is back in the **Calculus submenu**, not at the previous prompt;
    - in Factor's expression or Amount prompt: back to the main menu;
    - in the main menu: nothing; a highlighted part stays highlighted.

    So `Esc` closes one menu level, and a dialog counts as one level, whatever field has focus.
    This matches ADR 0027 §12 (a form is cancelled whole).
22. **Ctrl+Enter in a prompt** (owner, 2026-12-06, screenshots; AUTOTYPE cannot hold Ctrl).
    Integrate on `x^2`:
    - the prompts are `CALCULUS INTEGRATE expression: #1`, then `variable: x`, then **one line with
      two fields**, `Lower limit: _` and `Upper limit:` ("Enter expression or press Enter");
    - Ctrl+Enter in the limits line appends **one entry**, already simplified: `#2: x^3/3`, with
      the **nested annotation `Simp(Int(#1,x))`**, and the message line shows `Compute time: 0.1
      seconds`. The unevaluated integral is not kept as an entry of its own.

    So "run and simplify" makes one entry whose provenance wraps the command in Simplify, as in
    `Simp(Sub(#1))` (§3).
23. **Ctrl+Enter in Manage Substitute** (owner, 2026-12-06, screenshots). Entry `(a+b)^2 + c`,
    values `2`, `4`, `8`, Ctrl+Enter at each prompt:
    - the prompts are `MANAGE SUBSTITUTE expression: #3`, then one `value:` prompt per variable
      in turn ("Enter replacement for a", then `b`, then `c`), each pre-filled with the variable's
      name;
    - Ctrl+Enter in a value prompt acts like Enter: it moves to the next variable;
    - the result is **not simplified**: `#4: (2 + 4)^2 + 8`, annotation `Sub(#3)`. The
      substituted sum stays in parentheses.

    This differs from the manual's "Ctrl-Enter in Substitute" (§1) and from ADR 0018's
    "`Ctrl+Enter` simplifies", unless Ctrl+Enter acts only on the expression prompt (Unverified).
    **Decided (owner, 2026-12-06): AkinoCAS keeps ADR 0018** — Ctrl+Enter in the Substitute form
    runs and simplifies, as in every other form (ADR 0027 §18).
24. **`Esc` during a computation** (owner, 2026-12-06, screenshots):
    - Simplify leaves very large factorials unevaluated at once: `1000000!` and `10001!` come
      back as themselves, `Simp(#5)`, `Compute time: 0.0 seconds`. (AkinoCAS computes them or
      stops them with the time limit instead, ADR 0021 §5.)
    - `1001!` starts computing, and `Esc` aborts it: the message line says **`Aborted`**,
      **nothing is appended**, and the source entry stays highlighted (its annotation `User`
      on the status line).
25. **A typed expression in the expression prompt** (Claude, 2026-12-06, `just derive`). Entry
    `a+b`, keys `s left 2 x enter` (`left` puts the cursor on `#`, so the typed text overwrites
    `#1`):
    - **one entry is appended, the result** `#2: 2·x`, highlighted, with the annotation
      **`Simp(User)`**: the typed expression is not kept as an entry of its own;
    - the same with Calculus Integrate did not run headless (the keys after `c i` were lost);
      Unverified, assumed to follow the same rule (`Int(User,x)`).

## 2e. Checks for Phase 7 (Claude, 2026-12-07, with `just derive` in text mode; Unverified until a test pins each)

Plotting (implementation-plan P7.0). Each run authors one entry, then `P B Enter` (Plot,
Beside) and `P` in the plot window; the screenshot shows the algebra window back in front, with
the plot beside it. Derive draws the plot with characters in text mode; the owner can take VGA
screenshots of what the text mode cannot show.

26. **The default plot window** (`x^2`): the axes cross at the window's centre, 1 unit per tick on
    both axes; Beside shows about −2.5..2.5 across and −2.3..2.3 up. AkinoCAS keeps its own
    default view −5..5 (P, ADR 0028), since its pane is not a text screen.
27. **The cross starts at (1, 1)**: the plot window's status line reads
    `Cross x:1 y:1  Scale x:1 y:1  Derive 2D-plot` (seen with `[cos t, sin t]`, whose plot
    did not draw headless). Pinned in `tests/plot_mode.rs`.
28. **The arrows move the cross one character cell**: ten `→` and five `↑` from (1, 1) reach
    about (2.33, 2.25), so a step is about 0.13 across and 0.25 up at 1 unit per tick. AkinoCAS
    moves it one pixel of its pane (ADR 0028 §11).
29. **F9 zooms in and F10 out, by 2, around the window's centre**: after `F9` the axes read
    −1..1 (0.5 per tick), after `F10` −4..4 (2 per tick); the origin stays in the middle, not the
    cross. This corrects the earlier table in interaction.md §3, which had F10 in and F9 out.
    Pinned in `tests/plot_mode.rs` and `tests/plot.rs`.
30. **Center** (`C`) moves the window's centre to the cross: after ten `→` and `C` the axes run
    from about −0.3 to 4.6 across, centred on x ≈ 2.3. Pinned in `tests/plot_mode.rs`.
31. **An expression in two variables is a 3D plot**: `a^2 + b` drew a wireframe surface, not an
    implicit curve. AkinoCAS refuses it as `cannot plot a surface` (ADR 0028 §5, amended).
32. **An equation `y = x^2` plots** as the explicit curve (the run completed; same picture as
    `x^2`).
33. **Open, for the owner's VGA screenshots** (the text mode runs stalled or could not press
    the keys):
    - `x^2 + y^2 = 1`: drawn as an implicit curve, or converted to explicit?
    - `[cos t, sin t]`: the min/max prompts and their −π..π defaults;
    - `1/sin x`: no vertical lines at the poles (as the book says);
    - `F7`, `F8`, `Shift+F7`, `Shift+F8`: which zooms in, on which axis (AkinoCAS assumes F7
      in and F8 out, vertically; Shift for horizontal);
    - `F3` trace with two curves, `↑`/`↓`, and the Delete menu;
    - `a^2`: the axis label for a variable other than x;
    - `Esc` in the plot window.

## 2f. Checks for Phase 8 (Claude, 2026-12-07, with `just derive` and screenshots; Unverified until a test pins each)

Files (implementation-plan P8.0). The tool always ends with Transfer Save Derive `OUT.MTH`, so
each run leaves Derive at the prompt the given keys reach, with the tool's own keys typed into it.
The final screenshot shows that prompt.

34. **Transfer has Save and Load, each with a kind of file:**
    - Save Derive (`.MTH`) and Save State (`.INI`, the settings);
    - Load Data, whose prompt reads `TRANSFER LOAD DATA file:` and `Enter filename (press F1
      for list)`.

    AkinoCAS has one kind of session file, so Open and Save need no submenu (ADR 0029 §1).
35. **The save prompt starts with the current file name** (`IN.MTH` after loading `IN.MTH`).
    Typed text overwrites it. AkinoCAS's Save as dialog suggests the current file name (P).
36. **Saving over an existing file asks `Overwrite existing file (Y/N)?`.** AkinoCAS leaves this
    question to the native dialog, which asks it itself.
37. **The status line shows the current file** (`C:IN.MTH`, then `C:TSDOUT.MTH` after a save
    under that name). AkinoCAS shows it in the window title (ADR 0029 §7).
38. **Open, for the owner's screenshots** (the tool's keys follow any prompt, so a yes/no
    question cannot be seen):
    - `Q` (Quit) after authoring an entry: does Derive ask to abandon the expressions, and with
      what words?
    - Transfer Load with entries in the window: does it replace them or add to them, and does it
      ask first?

## 2g. Checks for the code-review fixes (Claude, 2026-12-07, with `just derive`; Unverified until a test pins each)

Bound variables and defined names (implementation-plan R0b, for R5a). Each file defines the
names, then Simplify runs on the last entry.

39. **A binder's own variable stays symbolic, even when a definition reaches it.**
    - With `x:=3, a:=x`, `INT(a,x)` gives `9/2`. The body `a` becomes `x`, not `3`; the result
      is `x^2/2`, and the `3` goes in only afterwards (check 40).
    - The same happens through a function: with `F(t):=t^2, x:=3`, `INT(F(x),x)` gives `9`.
    - With `x:=3, a:=x`, `DIF(a^2,x)` gives `6`.
    - Today `Env::expand` walks a defined value and a function body with no bound variables
      (`env.rs:69,112`), so ours turns the body into `3`.
40. **Assignments are substituted again in the result.** With `x:=3`, `INT(x,x)` gives `9/2`:
    Derive integrates `x`, then puts `x = 3` into `x^2/2`. A definite integral has no `x` left,
    so with `x:=3, a:=x`, `INT(a,x,0,1)` gives `1/2`. Today ours expands only before the
    operation, so `INT(x,x)` stays `x^2/2`.
41. **A free name in a function body is captured by the binder.** With `F(t):=t^2+x, x:=3`,
    `INT(F(2),x)` gives `33/2`: it integrates `4 + x` in `x` to `4*x + x^2/2`, then puts
    `x = 3` into the result. Derive expands by name (dynamic scope); it does not rename.
42. **Derive offers no comparison for the R1a caps.**
    - Derive 3.14 has no exponent literal: in `1.5E-200000`, `E` is Euler's number, and it
      simplifies to `3*e/2 - 200000`.
    - In character mode, a 300-letter word is a product of one-letter names.

    The wording of the "number too large" and "name too long" errors is ours.
43. **Powers of factors** (Factor Rational, for R2b). Derive sorts them by total degree, then
    by the base's degree, then (check 10) by the base's next coefficient, descending. Results:
    - `x^3+5*x^2+3*x-9` gives `(x-1)*(x+3)^2`, so a power of a linear factor is not sorted
      among the linear factors by its constant;
    - `x^3-3*x+2` gives `(x+2)*(x-1)^2`;
    - `x^4-2*x^3+2*x-1` gives `(x+1)*(x-1)^3`;
    - `x^4-3*x^3+4*x^2-3*x+1` gives `(x-1)^2*(x^2-x+1)`: equal total degree, so the linear
      base comes first;
    - `(x^2+x+1)^2*(x^2-x+1)` gives `(x^2-x+1)*(x^2+x+1)^2`;
    - `(x^2+1)^2*(x^2-2)` gives `(x^2-2)*(x^2+1)^2`.

    Derive reorders a product that is already factored. Ours returns it as typed, a difference
    recorded as a follow-up.

## 2h. Checks for Phase 9 (Claude, 2026-12-08, with `just derive` and its `-n` screenshots; Unverified until a test pins each)

Declare Variable, Help and the highlight after a command on a part (implementation-plan P9.0).
Each run starts from a file holding `ABS(x)` as `#1`.

44. **Declare Variable is three prompts.** `D V` opens it.
    1. `DECLARE VARIABLE name:` with the hint `Enter name or type "default"`.
    2. `Select value or domain of x`: `Value Integer Real Complex Nonscalar`. Real is
       highlighted.
    3. For Integer and Real, `Select interval of x`:
       `All Positive Negative nonpoSitive nonneGative Interval`. All is highlighted.
       - Interval asks `Bounds: -∞ (<)≤ x (<)≤ ∞`, starting with `Enter left bound`.
       - Value asks `DECLARE VARIABLE value:` and appends a definition: `5` gives `x := 5`.
44a. **The entry it appends** is shown as `x :∈ Real (0, ∞)` and saved in linear syntax as
     `x:epsilonReal (0, inf)`.
     - Negative gives `x :∈ Real (-∞, 0)`, and nonpoSitive gives `(-∞, 0]`.
     - Integer with All gives `x :∈ Integer`, and Real with All gives `x :∈ Real`: All shows no
       interval.
     - The new entry is highlighted, as after any command.
45. **The declaration takes effect.**
    - With `x` declared Positive, Simplify of `|x|` gives `x`.
    - Declaring `x` Negative afterwards appends a second entry and keeps the first. Simplify of
      `|x|` then gives `-x`, so the later declaration wins.
46. **The form starts from the current declaration.** After `x` is declared Positive, the
    interval prompt highlights Positive, not All. So `D V x Enter Enter Enter` appends
    `x :∈ Real (0, ∞)` again.
47. **Removing the entry does not undo the declaration.** Declare `x` Positive, Remove that
    entry, then Simplify `|x|`: the result is still `x`.
    - The declaration is state of the session, and the entry only records the command.
    - On a file load the declarations come back from the entries. A removed one is then gone.
    - **AkinoCAS differs (owner, 2026-12-08, ADR 0031 §7):** the declaration entries are the
      only source, so deleting the entry drops the declaration, as a reload would.
48. **A declaration can be typed.** A `.MTH` file line `x:epsilonReal (0, inf)` loads as the same
    entry, and makes Simplify of `|x|` give `x`. A loaded line is read as Author reads it.
49. **Help is a full-screen menu by subject.**
    - The subjects are line Editing, Functions and constants, Algebra window, 2D-plot,
      3D-plot, Utility file functions and current State.
    - It has its own menu line: `HELP: Editing Functions Algebra 2D-plot 3D-plot Utility State
      Resume`.
    - It replaces the algebra window until Resume.
    - `F1` in Author (`Enter expression (press F1 for help)`) opens the same menu, not a page
      for the prompt. Derive 3.14 has no context help beyond that.
50. **After a command on a part, the whole new entry is highlighted.** For example, Simplify on
    the first operand of `2+3+(x^2-1)/(x-1)`, with `right S Enter`, gives `Simp(#1')` and
    highlights all of `#2`. This is what ADR 0021 §1 says and what AkinoCAS does. So P9.7's
    "the highlight leaves the part" follows Derive, and needs no change.

## 2i. Checks for soLve with symbolic coefficients (Claude, 2026-12-08, with `just derive` and screenshots; Unverified until a test pins each)

AkinoCAS refuses `a·x³ + b·x² + c·x + d = 0`: symplex 0.60.1 solves symbolic coefficients only up
to degree 2 (and `a·xⁿ + b`, and polynomials that factor), and its Cardano and Ferrari take
rational coefficients only. Derive answers instead. Each run solves the last entry for `x`
(`l enter x enter`).

51. **The general cubic, real variables** (the default). soLve gives three entries, each
    annotated `Solve(#1)`. With P = b² − 3ac, Q = 27a²d − 9abc + 2b³ and
    R = 27a²d² + 2ac(2c² − 9bd) + b²(4bd − c²), which is minus the discriminant:

    ```
    x=2*SQRT(b^2-3*a*c)*SIN(ATAN(SQRT(3)*(27*a^2*d-9*a*b*c+2*b^3)/(9*a*(b^2-3*a*c)^(3/2)*SQRT((27*a^2*d^2+2*a*c*(2*c^2-9*b*d)+b^2*(4*b*d-c^2))/(3*a*c-b^2)^3)))/3)/(3*ABS(a))-b/(3*a)
    x=-2*SQRT(b^2-3*a*c)*SIN(ATAN(…)/3+pi/3)/(3*ABS(a))-b/(3*a)
    x=2*SQRT(b^2-3*a*c)*COS(ATAN(…)/3+pi/6)/(3*ABS(a))-b/(3*a)
    ```

    The `ATAN(…)` is the same in all three. So θ = ATAN(√3·Q / (9a·P^(3/2)·√(R/(3ac − b²)³)))/3,
    k = 2√P/(3|a|), and the roots are k·sin θ − b/(3a), −k·sin(θ + π/3) − b/(3a) and
    k·cos(θ + π/6) − b/(3a).
    - It divides by zero when a = 0, P = 0 or R = 0 (a double root). Derive does not check.
    - Numeric check (Python, principal branches, 4000 random real cubics): the roots are right in
      every case only when `atan(iy)` for |y| > 1 has real part sign(y)·π/2. With another
      convention, 20–40 % of the cubics with P > 0 and one real root get wrong roots; there the
      ATAN argument is purely imaginary, on the branch cut. With the other sign, x³ − 3x + 3
      gets the roots of x³ − 3x − 3.
    - Derive's own `atan(2î)` approximates to `−π/2 + 0.549·î` (and `atan(−2î)` to
      `π/2 − 0.549·î`), not that convention. Yet Derive, with `a:=1, b:=0, c:=-3, d:=3`, approximates
      the first two roots to `1.05190 − 0.565235·î` and `−2.10380`, which are right. So the branches
      work out only as a whole, and AkinoCAS must check its own roots numerically.
52. **The general cubic, complex variables** (`a:epsilonComplex` … `d:epsilonComplex` before the
    equation). soLve gives three entries of another shape. |a| is gone, and the ATAN argument
    is rearranged:

    ```
    x=2*SQRT((b^2-3*a*c)/a^2)*SIN(ATAN(SQRT(3)*(3*a*c-b^2)*(27*a^2*d-9*a*b*c+2*b^3)*SQRT((b^2-3*a*c)/a^2)*SQRT(a^2*(27*a^2*d^2+2*a*c*(2*c^2-9*b*d)+b^2*(4*b*d-c^2))/(3*a*c-b^2)^3)/(9*a*(27*a^2*d^2+2*a*c*(2*c^2-9*b*d)+b^2*(4*b*d-c^2))))/3)/3-b/(3*a)
    x=-2*SQRT((b^2-3*a*c)/a^2)*SIN(ATAN(…)/3+pi/3)/3-b/(3*a)
    x=2*SQRT((b^2-3*a*c)/a^2)*COS(ATAN(…)/3+pi/6)/3-b/(3*a)
    ```

    - Numeric check: right for all of 4000 random complex cubics, wrong for about 25 % of random
      real ones (the branch cut again). So the formula depends on the declared domain, and the
      two formulas are not interchangeable.
53. **The general quartic does not finish, but Derive keeps trying.** For
    `a*x^4+b*x^3+c*x^2+d*x+f=0` (`f`, because `e` is Euler's number), Derive still showed
    `Simplifying expression #1...` after 600 s, at 300000 cycles, with memory use rising
    (`Free:81%`). It neither failed nor said it gave up. The complex-variable run was not tried.
    What Derive would answer, and whether Esc interrupts it, is not known.
54. **Consequence for AkinoCAS (superseded by check 55 and ADR 0032):** soLve must try where Derive tries. symplex's refusal
    of a symbolic cubic (`ComputationFailed`) is a gap to fill in the adapter: build check 51's
    roots in the Real domain and check 52's in the Complex domain. A symbolic quartic should be
    attempted too (its form is open, because Derive gave none), inside the cancellable engine
    job, so a long attempt is interrupted, not refused.
55. **Spike: whose formula is right under AkinoCAS's branch conventions** (Claude, 2026-12-08, a
    throwaway test through our own Approximate; ADR 0032). Every root, with numbers substituted, was
    put back into the equation and approximated.
    - Check 51's Real formula, built with symplex: wrong for 5 of 9 real cubics, namely every case
      with b² − 3ac > 0 and one real root: `x³ − 3x ± 3`, `−x³ + 3x + 3`, `2x³ + x² − 5x + 4`,
      `x³ − 6x² + 11x − 13/2` (residuals ±6, 9.7, −1; the roots are those of the mirrored cubic).
    - Check 52's Complex formula: right for `(1 + i)x³ + 2x² − ix + 3` and `2x³ + ix² + x + 1 − i`.
    - symplex's parametric Cardano, as `eigenvalues` of the companion matrix: right for all of the
      above, 0.4 s for the symbolic roots. Its Ferrari: right for 3 of 4 quartics, 1.5 s, a root of
      about 7700 characters; `x⁴ − 5x² + 4` gives 0/0 (a degenerate point of the formula).
56. **Derive's form follows from what it can decide about the coefficients.**
    - `x³ + p·x + q` gives check 51's shape with a = 1, b = 0 (`SQRT(-p)`, `ATAN`).
    - `x³ + x + π` (one real root) gives Cardano with real cube roots:
      `x=432^(1/6)*((SQRT(27*pi^2+4)-3*SQRT(3)*pi)^(1/3)-(SQRT(27*pi^2+4)+3*SQRT(3)*pi)^(1/3))/6`
      and two complex roots.
    - `x³ − 3x + ln 2` (three real roots) gives `x=-2*COS(ASIN(SQRT(4-LN(2)^2)/2)/3)`,
      `x=2*SIN(ASIN(…)/3+pi/6)` and `x=2*COS(ASIN(…)/3+pi/3)`.
57. **Factor with several variables asks for them first:** `FACTOR variable 1:` (`Return for all
    or select 1: x,p,q`), then `FACTOR variable 2:` (`Return for no more`), then the amount menu
    (`Trivial Squarefree Rational raDical Complex`, Rational highlighted).
    - **raDical splits `x³ + p·x + q` in `x` into linear factors** built from check 56's roots:
      `#2` starts `(x − 2·√3·√(−p)·SIN(ATAN(3·√3·q/((−p)^(3/2)·√((4p³ + 27q²)/p³)))/3)/3)·(x + …`
      (screenshot only: the keys `f 1 enter x enter enter d enter` ran Factor, then the save keys
      went out of step and were typed as a new entry). AkinoCAS returns the polynomial unchanged
      (ADR 0032 Decision 3).
58. **An unsolvable equation is echoed, not refused.** soLve gives one entry, annotated
    `Solve(#1)`, holding the equation rearranged:
    - a polynomial in the unknown: the terms with the unknown on the left, the others on the right,
      descending powers: `x^5+p*x+q=0` → `x^5+p*x=-q`; `x^5+3*x^2=p-x+1` → `x^5+3*x^2+x=p+1`;
      `x^5-x-1=0` → `x^5-x=1` (a numeric quintic too: no `RootOf`);
    - anything else: `left − right = 0`: `x=COS(x)` → `COS(x)-x=0`; `EXP(x)+x=0` → `#e^x+x=0`.
59. **A polynomial in xᵏ is solved through y = xᵏ.** `x^6+p*x^3+q=0` gives 6 entries
    (`x=-2^(2/3)*(SQRT(p^2-4*q)+p)^(1/3)/2`, `x=2^(2/3)*(SQRT(p^2-4*q)-p)^(1/3)/2`, …);
    `x^6+p*x^2+q=0` gives roots built from check 56's cubic (`x=108^(1/4)*(-p)^(1/4)*SQRT(SIN(ATAN(…)/3))/3`, …);
    `x^8+p*x^4+q=0` is solved (`x=2^(3/4)*(SQRT(p^2-4*q)-p)^(1/4)/2`, …; the count was not read).
    `x^10+p*x^2+q=0` is echoed as `x^10+p*x^2=-q`: in y = x² it is a quintic.
60. **`SIN(x)^3+a*SIN(x)+1=0`** had no answer after 120 s at 300000 cycles (not read further).

## 2j. Checks for Phase 11, the Exploring Derive chapters 1–2 replay (Claude, 2026-12-13, with `just derive`; Unverified until a test pins each)

One entry per run unless said; Simplify is `s n enter`. Several runs chained two or three commands; a run
that printed nothing is not a result.

61. **`VECTOR` forms.** `VECTOR(k^2,k,1,5)` → `[1,4,9,16,25]`; `VECTOR(k^2,k,2,10,3)` → `[4,25,64]` (step 3:
    2, 5, 8); `VECTOR(k,k,5)` → `[1,2,3,4,5]` (the three-argument form counts 1..n);
    `VECTOR(k,k,5,1)` → `[]` (a descending range with the default step is the empty vector, not an error).
    `VECTOR(k,k,1,2000)` gave no answer in 120 s headless, so Derive's own length limit is unknown.
62. **`ITERATES(1+1/x,x,1,4)`** → `[1,2,3/2,5/3,8/5]`: the start value and four applications, five terms.
63. **Commands apply to each list element.** `DIF([x,x^2,SIN(x)],x)` → `[1,2*x,COS(x)]`;
    `INT([x,x^2],x)` → `[x^2/2,x^3/3]`; `LIM([x,SIN(x)/x],x,0)` → `[0,1]`: one entry, one list. soLve of a
    list `[x^2-1=0,x^2-4=0]` gave no answer (a list of equations is a system there), so Solve is not mapped.
64. **`deg` and the Angle setting.** `SIN(30 deg)` → `1/2` with Angle Radian, shown as `SIN(30*deg)`.
    With `Angle:=Degree` entered and simplified first, both `SIN(30 deg)` and `SIN(30)` → `1/2`: `deg` does not
    convert twice. A faithful `deg` therefore stands for π/180 in radian mode and for 1 in degree mode.
65. **Solve ignores a Real declaration.** With `x :∈ Real` declared (`d v x enter enter enter`), `l 1 enter`
    on `x^2+1=0` still gives `x=#i` and `x=-#i`. The replay gap 11 is not a gap.
66. **Matrices.** With `p:=[[1,2],[3,4]]`: `1/p` → `[[-2,1],[3/2,-1/2]]`; `p.p` → `[[7,10],[15,22]]`, equal to
    `p*p`.
67. **Complex power and nested fractions.** `(1+#i)^13` → `-64-64*#i`. With `phi(x):=1+1/x`,
    `phi(phi(x))` → **`2-1/(x+1)`**, not a single fraction: the replay note was wrong, and the single fraction
    `(2x+1)/(x+1)` is Factor Rational's answer.
68. **Large approximations** (`x n enter`, precision 6): `123456.0` → `1.23456*10^5`; `1234567.0` →
    `1.234567*10^6`; `123456789012.0` → `1.23456789012*10^11`; `2^43*1.0` → `8.796093022208*10^12`;
    `100000.0` → `10^5`; `0.0000012` → `1.2*10^(-6)`; `2^100` → `1.267650600228229401496703205376*10^30`.
    `0.01234` → `0.01234` and `0.00123` → `0.00123`, `12345.6` → `12345.6` stay plain; `99999.5` →
    `9.99995*10^4` (the switch is not exactly at 10^5). The mantissa has one digit before the point and no
    trailing zeros; the notation is `*10^n`, with a negative exponent in parentheses. The saved-file text
    has no `e`.
69. **Trigonometry Expand** (`m t e enter`, then `s 1 enter`): `SIN(x+y)` → `COS(x)*SIN(y)+SIN(x)*COS(y)`;
    `SIN(2*x)` → `2*SIN(x)*COS(x)`; `COS(3*x)` → `COS(x)*(1-4*SIN(x)^2)`; `SIN(6*x)` →
    `6*SIN(x)*COS(x)-32*SIN(x)^3*COS(x)^3` (the book's `(32 sin⁵x − 32 sin³x + 6 sin x) cos x` is the same
    function written toward sines). The command appends an entry `Trigonometry:=Expand`. A run with three
    entries and three Simplify commands printed nothing.
70. **Not checked here.** Plotting a numeric pair, `[x(t),y(t)]` and a list of vectors (a GUI check); the
    stray glyph above `x :∈ Real` in the replay (a screenshot check of AkinoCAS, not Derive).

### Checks from the second replay (Claude, 2026-12-14, with `just derive`, one entry per run, Unverified until a test pins each)

71. **Undefined values are `"+-"inf`, not errors.** `s 1 enter` on `TAN(90 DEG)`, `COT(0)` and `1/0` each gives
    `"+-"inf` (the undirected infinity, printed `"+-"inf`). The book's P7 trig table
    (`VECTOR([SIN(n*30deg),COS(n*30deg),TAN(n*30deg),COT(n*30deg)],n,0,6)`, n = 0, 3 and 6 hit `COT` or `TAN`
    at a pole) has such cells; the book's page 5 prints the 7×4 matrix, too small in the scan to read the
    poles. A chain of seven Simplify commands over
    seven entries, one of them `1/0`, printed nothing, so the entries were run one per call.
72. **`SIN(x)=COS(x)`, `l 1 enter`** gives three solutions: `x=pi/4`, `x=-3*pi/4`, `x=5*pi/4`. AkinoCAS's `solve` returns the first two only. `X` on `SIN(30 DEG)` gives
    `0.5`. `x^6-1=0` gives six solutions in this order: `1`, `-1`, `1/2±SQRT(3)*#i/2`, `-1/2±SQRT(3)*#i/2`
    (confirms check 65).
73. **Number sentences are not judged by Simplify.** `s 1 enter` on `38*42=1596` gives `1596=1596` and on
    `4^2+5^2=6^2` gives `41=36`: both sides are evaluated and the sentence stays an equation.
74. **Trigonometry Expand by keystroke.** `m t e s enter s enter` on `SIN(2 x)` and `SIN(6 x)` did not
    reproduce check 69 (one printed `Sines`, the other nothing): the menu sequence is not `e s`; use the
    recipe of check 69.
75. **Undirected infinity and undefined, Simplify.** `1/0`, `1/0+1`, `2*(1/0)` → `"+-"inf`; `0/0`, `1/0-1/0`,
    `inf-inf` and `0*(1/0)` → `?`; `LN(0)` → `-inf`; `0^0` → `1`; `[1/0,2]` → `["+-"inf,2]`: one bad element does
    not stop the list. These are the values symplex calls `zoo` and `nan` (ADR 0046).
76. **approX keeps them.** `x 1 enter` on `1/0` → `"+-"inf`; on `TAN(x)` → `TAN(x)`.
77. **Not obtained.** `1/0=1/0` and `LIM(1/x,x,0)` printed nothing in 60 s.
78. **`deg` is a plain constant, simplified to a number.** `deg` alone → `pi/180`; `COS(x deg)` → `COS(pi*x/180)`;
    `1/30deg` → `pi/5400` (implicit multiplication: (1/30)·deg, not 1/(30·deg)).
79. **`deg` in degree mode.** With `Angle:=Degree` entered first, `SIN(30 deg)` → `1/2` and `SIN(x deg)` → `SIN(x)`
    (deg is 1; confirms check 64).
80. **`rad` does not exist.** `SIN(1 rad)` → `SIN(rad)`: a free variable. AkinoCAS adds it as the symmetric unit
    (ADR 0047).
81. **Complex quotients are rationalised by Simplify.** `(3+4#i)/(1-2#i)` → `-1+2*#i`. (AkinoCAS leaves the
    quotient as typed under Simplify; only approximate gives `-1 + 2*i`.)
82. **`SOLVE(SIN(x)=1/2,x)`** (Simplify of the function form) → `[x=pi/6,x=5*pi/6,x=-7*pi/6]`: three roots, the
    third one outside `0..2*pi` (the book, ch. 11, also reports three roots). AkinoCAS gives two, `pi/6` and `5*pi/6`.
83. **`INT(x^n,x)`** → `(x^(n+1)-1)/(n+1)`: one expression valid for every `n`, so the limit at `n=-1` is `LN(x)`
    (the book, ch. 12). AkinoCAS answers `piecewise(x^(n + 1)/(n + 1) - 1/(n + 1), n /= -1, ln(abs(x)))` (checks 116–119, ADR 0057); its limit at `n = -1` is `ln(x)` too.
84. **Inequalities are solved.** soLve of `2x<12` → `x<6` (`l 1 enter`). AkinoCAS answers one entry per piece
    since Phase 21 (ADR 0063; checks 136–141).
85. **Complex-part functions, Simplify, default variables.** Variables are real unless declared otherwise:
    `RE(3+4#i)` → `3`, `IM(3+4#i)` → `4`, `CONJ(3+4#i)` → `3-4*#i`, `PHASE(1+#i)` → `pi/4`, `PHASE(-1)` → `pi`,
    `PHASE(3+4#i)` → `pi/2-ATAN(3/4)`, `RE(x)` → `x`, `RE(x+#i*y)` → `x`, `IM(x+#i*y)` → `y`,
    `CONJ(x+#i*y)` → `x-#i*y`, `ABS(x+#i)` → `SQRT(x^2+1)`, `ABS(3+4#i)` → `5`, `RE(#i^n)` → `COS(pi*n/2)`.
    The names are `RE`, `IM`, `CONJ`, `PHASE`, `ABS`.
86. **Complex quotients come out in rectangular form.** `(x+#i)/(1-2#i)` → `x/5-2/5+#i*(2*x/5+1/5)`;
    `1/(1+#i)` → `1/2-#i/2`: the real and the imaginary part, each simplified.
87. **`SQRT(#i)`** → `SQRT(2)/2+SQRT(2)*#i/2` (AkinoCAS leaves `sqrt(i)`).
88. **Inverse sine beyond 1** (`x 1 enter`, precision Approximate, a rational prints for each part): `ASIN(2)` →
    `355/226-6407/4865*#i` (π/2 − 1.3170i), `ASIN(-2)` → `-355/226+6407/4865*#i`, `ACOS(2)` → `6407/4865*#i`. The
    imaginary part of `ASIN(x)` is negative for x > 1 and positive for x < -1, as in symplex (`asin(2)` →
    `1.570796327 - 1.316957897*i`). Plot rules (a numeric pair as a point, a 3-element list as a family, Discrete mode)
    are not checked: a headless plot does not draw (check 70).

### Checks for quotients and symbolic linear systems (Claude, 2026-12-14, with `just derive`, one entry per run; Unverified until a test pins each)

89. **Simplify cancels the common factor of numerator and denominator over all variables.** `(x^2-y^2)/(x-y)` → `x+y`;
    `(x^2-y^2)/(x-y)^2` → `(x+y)/(x-y)`; `(a*x+a*y)/(x+y)` → `a`; `(a*b+a*c)/(a*d)` → `(b+c)/d`;
    `(x^2-1)/((x-1)*y)` → `(x+1)/y`; `4*(3*x+2)/(4*(2*x+1))` → `(3*x+2)/(2*x+1)`;
    `(a*c*g-b*c*d)/(a*g-b*d)` → `c`, and `+1` on it → `c+1`. AkinoCAS leaves all of these as typed or splits the numerator.
90. **Fractions with the same denominator are summed, then cancelled.** `a/(x+1)+b/(x+1)` → `(a+b)/(x+1)`;
    `x/(x+1)+y/(x+1)` → `(x+y)/(x+1)`; `a*c*g/(a*g-b*d)-b*c*d/(a*g-b*d)` → `c`;
    `a*x/(x+y)+a*y/(x+y)+1` → `a+1`.
91. **A common factor of the numerator is pulled out when nothing cancels.** `(a*c*g-b*c*d)/(a*g-b*e)` and
    `a*c*g/(a*g-b*e)-b*c*d/(a*g-b*e)` both → `c*(a*g-b*d)/(a*g-b*e)`.
92. **Fractions with different denominators are not combined.** `1/x+1/y` → `1/x+1/y`. A common factor of the denominators is
    pulled out in front: `1/(a*b)+1/(a*c)` → `(1/b+1/c)/a` (AkinoCAS leaves the sum; recorded difference).
93. **`SOLVE` of a system with symbolic coefficients** (Simplify of the function form, the unknowns given) is a vector of
    solutions (the first run of the replay printed one solution as a flat `[x=…,y=…]`, the later runs as `[[x=…,y=…]]`; AkinoCAS
    gives one entry per solution, so the shape is not pinned): `SOLVE([a*x+b*y=c,d*x+e*y=f],[x,y])` →
    `[x=(c*e-b*f)/(a*e-b*d),y=(a*f-c*d)/(a*e-b*d)]`;
    `SOLVE([2*x+y=k,x-y=1],[x,y])` → `[[x=(k+1)/3,y=(k-2)/3]]`; `SOLVE([x+y+z=a,x-y=b,y+z=c],[x,y,z])` →
    `[[x=a-c,y=a-b-c,z=-a+b+2*c]]`. The one-argument `SOLVE([p+q=a,p-q=b])` stays unevaluated; the interactive `l 1 enter`
    asks `SOLVE variable:` with the alphabetically first name as its default (the answer was not read headless).
94. **Dependent systems use arbitrary constants `@1`, `@2`, … and the first unknowns are the free ones.**
    `SOLVE([x+y=27,2*x+2*y=54],[x,y])` → `[x=@1,y=27-@1]` (flat, as above); `SOLVE([x+y+z=1,x-y=0],[x,y,z])` → `[[x=@1,y=@1,z=1-2*@1]]`;
    `SOLVE([x+y+z=1,x+y+z=1],[x,y,z])` → `[[x=@1,y=@2,z=-@1-@2+1]]` (numbered in the order of the unknowns);
    `SOLVE(3*x+1=3*x+1,x)` → `x=@1`; `SOLVE([x+y=1,2*x+2*y=2,3*x+3*y=3],[x,y])` → `[[x=@1,y=1-@1]]`. A vector with one
    equation, `SOLVE([x+y+z=1],[x,y,z])`, answers `[x=-y-z+1]`: the one equation is solved for the first unknown.
95. **Inconsistent systems answer `[]`**, also when only the parameters make them so: `SOLVE([x+y=a,x+y=b],[x,y])` → `[]`;
    `SOLVE([a*x=b,c*x=d],x)` → `[]` (the generic solution: no case split on `a*d=b*c`).
96. **Not run:** Factor Rational of the quotients of check 89 (`f 1 enter r enter enter` printed no result for several-variable
    quotients; the single-variable `4*(3*x+2)/(4*(2*x+1))` gave `(3*x+2)/(2*x+1)`).

### Checks for Trigonometry Expand and the pi shifts (Claude, 2026-12-15, with `just derive`, one entry per run; Unverified until a test pins each)

97. **Expand of sums and differences** (`m t e enter`, then `s 1 enter`): `SIN(x-y)` → `SIN(x)*COS(y)-COS(x)*SIN(y)`;
    `SIN(x+pi/6)` → `COS(x)/2+SQRT(3)*SIN(x)/2` (the constants `COS(pi/6)`, `SIN(pi/6)` are evaluated);
    `SIN(2*x+y)` → `2*COS(x)^2*SIN(y)+2*SIN(x)*COS(x)*COS(y)-SIN(y)` (the expansion is recursive: `2*x` is expanded, too).
98. **Expand of multiples and of `TAN`, `COT`:** `COS(2*x)` → `2*COS(x)^2-1`; `COS(3*x)` → `COS(x)*(1-4*SIN(x)^2)`;
    `COS(4*x)` → `1-8*SIN(x)^2*COS(x)^2`; `TAN(x+y)` → `(COS(x)*SIN(y)+SIN(x)*COS(y))/(COS(x)*COS(y)-SIN(x)*SIN(y))`;
    `TAN(2*x)` → `2*SIN(x)*COS(x)/(2*COS(x)^2-1)`; `COT(x+y)` → `(COS(x)*COS(y)-SIN(x)*SIN(y))/(COS(x)*SIN(y)+SIN(x)*COS(y))`.
    Derive's written form mixes sines and cosines per multiple (`cos 2x` toward cosines, `cos 3x` toward sines), so no one rule
    reproduces the text: AkinoCAS gives an equal function in its own form (owner, 2026-12-15: equivalence is accepted).
    `SIN(3*x)` printed nothing in 60 s.
99. **Pi shifts reduce in Simplify without any option:** `SIN(x+pi)`, `SIN(x+180 deg)` and `SIN(x-pi)` → `-SIN(x)`;
    `COS(x+pi)` → `-COS(x)`; `SIN(x+3*pi/2)` → `-COS(x)`; `COT(x+pi)` → `COT(x)`. `TAN(x+pi)` printed nothing in 60 s (not a
    reference). symplex reduces `sin(x+pi/2)`, `sin(x+2*pi)` and `tan(x+pi)` but not `sin(x+pi)` or `cos(x+pi)`.

### Checks for trigonometric values at rational multiples of pi (Claude, 2026-12-15, with `just derive`, one entry per run; Unverified until a test pins each)

100. **Simplify evaluates `SIN`, `COS`, `TAN` at `k*pi/n` for `n` = 5, 8, 10, 12** (and the classical 1, 2, 3, 4, 6), in radicals:
    `SIN(pi/12)` and `COS(5*pi/12)` → `SQRT(6)/4-SQRT(2)/4`; `TAN(pi/12)` → `2-SQRT(3)`; `COS(pi/5)` → `SQRT(5)/4+1/4`;
    `SIN(pi/10)` → `SQRT(5)/4-1/4`; `COS(pi/8)` → `SQRT(SQRT(2)/4+1/2)`; `SIN(pi/8)` → `SQRT(1/2-SQRT(2)/4)`;
    `SIN(pi/12)^2` → `1/2-SQRT(3)/4`. The degree form is the same value: `SIN(15deg)` → `SQRT(6)/4-SQRT(2)/4`.
101. **Other denominators stay as typed:** `SIN(pi/7)`, `COS(pi/9)`, `SIN(pi/16)`, `COS(pi/15)`, `SIN(pi/18)`, `SIN(pi/20)`,
    `COS(pi/24)` and `SIN(pi/30)` are echoed. symplex's `eval` would evaluate 15, 20, 24, 30 (and 40, 60, 120) as well; AkinoCAS
    stops at Derive's set.
102. **The written form of a square root of a difference differs:** Derive prints `SIN(pi/8)` as `SQRT(1/2-SQRT(2)/4)`, symplex as
    `sqrt(2)/(4*sqrt(sqrt(2)/4 + 1/2))`. Owner, 2026-12-15: mathematical equivalence is accepted (as for Trigonometry Expand,
    check 98).

### Checks for Phase 12a: bound variables and user functions (Claude, 2026-12-15, with `just derive`, one entry per run; Unverified until a test pins each)

103. **`i` is an ordinary index in `SUM`, `PRODUCT` and the other binders** (Derive's imaginary unit is `#i`, typed `î`): `SUM(i^2,i,1,4)`
    → `30`, `PRODUCT(i,i,1,4)` → `24`. AkinoCAS reads the body's `i` as the imaginary unit, so it gives `-4` and `1`; the owner decided
    (2026-12-15) that every binder refuses a reserved name (`i`, `e`, `pi`, …) as its variable instead (ADR 0054).
104. **`ITERATES` and `VECTOR` evaluate an inner `DIF` at each value:**
    `ITERATES(x-(x^3-3*x)/DIF(x^3-3*x,x),x,2,3)` → `[2,16/9,8192/4725,1099511627776/634802412825]`;
    `VECTOR(x+DIF(x^2,x),x,3)` → `[3,6,9]`. The inner binder is simplified first, with its own variable still `x`, and the result
    takes the generator's value (owner, 2026-12-15).
105. **A user function substitutes its argument into the body's binder variable, and the result is not evaluated:**
    `g(x):=DIF(x^3,x)`, then Simplify `g(2)` → `DIF(2^3,2)` (not `12`, not `3*x^2`); Simplify `g(y)` → `3*y^2`. AkinoCAS gives `3*x^2`
    for `g(2)` (the parameter stays bound inside the `diff` node), a wrong result; whether to match Derive or to refuse is open
    (ADR 0054, Proposed).
106. **A function call pastes its argument into every place of the body, a binder's variable included** (Claude, 2026-12-15): with
    `h(k):=SUM(k^2,k,1,3)`, Simplify `h(5)` → `SUM(5^2,5,1,3)` (not 14, not 75) and `h(y)` → `14`; with `F(x):=INT(x^2,x)`, `F(2)` →
    `INT(2^2,2)` and `F(y)` → `y^3/3`; with `L(x):=LIM(SIN(x)/x,x,0)`, `L(2)` → `LIM(SIN(2)/2,2,0)` and `L(y)` → `1`; with
    `v(k):=VECTOR(k^2,k,3)`, `v(2)` → `VECTOR(2^2,2,3)` and `v(y)` → `[1,4,9]`. A parameter used only in a bound
    (`m(n):=SUM(k,k,1,n)`, `m(3)`) is replaced as usual: `6`. The unevaluated forms keep the body as typed (`2^3`); AkinoCAS
    simplifies the body (`diff(8, 2)`, `sum(25, 5, 1, 3)`), a difference of form only (ADR 0054 §5, Proposed).

### Checks for Phase 12b: cheap evaluations (Claude, 2026-12-15, with `just derive`, one entry per run; Unverified until a test pins each)

107. **`MOD`, `GCD`, `LCM`, `COMB` evaluate on integers** (Simplify): `MOD(17,5)` → `2`; `MOD(-7,3)` → `2` and `MOD(7,-3)` → `-2` (floor
    division, the result has the sign of the divisor); `MOD(5,0)` → `5` (a zero divisor returns the dividend, no error);
    `GCD(84,36)` → `12`; `GCD(12,18,30)` → `6` (n-ary); `GCD(0,5)` → `5`; `GCD(-4,6)` → `2` (never negative); `LCM(4,6)` → `12`;
    `LCM(4,6,10)` → `60`; `LCM(0,3)` → `0`; `COMB(10,3)` → `120`; `COMB(5,7)` → `0` and `COMB(5,-1)` → `0` (no error outside `0 ≤ k ≤ n`). `COMB` is the generalised binomial coefficient
    `n(n-1)…(n-k+1)/k!` for an integer `k ≥ 0` and any number `n`: `COMB(-3,2)` → `6`, `COMB(-3,0)` → `1`, `COMB(1/2,2)` → `-1/8`;
    a negative `k` gives `0` (`COMB(-3,-1)` → `0`).
108. **`SOLVE` of one absolute value** (Simplify of the `SOLVE` call): `SOLVE(ABS(2*x+1)=5,x)` → `[x=2,x=-3]` and
    `SOLVE(ABS(x-a)=3,x)` → `[x=a+3,x=a-3]` (the `u = c` branch first; the replay's `SOLVE(ABS(x-1)=3,x)` gave `[x=-2,x=4]`, so the order
    is not fixed by one rule and a test compares the set); `SOLVE(ABS(x)=-1,x)` → `[]`; **`SOLVE(ABS(x)=x-2,x)` → `[ABS(x)-x=-2]`**:
    the equation has no solution (`x ≥ 0` gives `0 = -2`, `x < 0` gives `x = 1`, which contradicts `x < 0`; the same over the complex numbers),
    yet Derive does not answer `[]`: it echoes a rearranged equation, a failure to decide, not a different answer. The first `ABS(x-a)=3` run printed no `OUT.MTH` and the rerun worked.
109. **`FACTOR(2^64-1)`** (Factor Rational, `f 1 enter r enter enter`) → `3*5*17*257*641*65537*6700417`.
110. **The dot after a number.** `[[1,2],[3,4]]^-1 . [5,6]` → `[-4,9/2]`; `2 . [1,2]` → `[2,4]`; `2.5 . [1,2]` → `[5/2,5]` (`2.5` is the exact
    `5/2`). `2.[1,2]` printed no `OUT.MTH` and `2.5.[1,2]` made no entry (a stray `;Simp(User)`): both are refused, as the plan expects.

### Checks for Phase 13: command-valued expression forms (Claude, 2026-12-15, with `just derive`, one entry per run; Unverified until a test pins each)

111. **`SOLVE` as an expression** (Simplify): `SOLVE(SIN(x)=1/2,x)` → `[x=pi/6,x=5*pi/6,x=-7*pi/6]` (a list of equations; AkinoCAS answers the first two, a decided difference);
    `SOLVE(x=x+1,x)` → `[]`; `SOLVE([x+y=27,x-y=5],[x,y])` → `[x=16,y=11]`; `SOLVE(x^2-1=0)` with no unknown stays unevaluated, so the unknown is required.
112. **`ITERATE(5-6/x,x,1.8,6)`** (approX) → `473/115`: the nth term, so `n = 0` is `x0`.
113. **`ITERATES(f,x,x0)` without a count** runs until a value repeats an earlier one and the repeat is the last element: `ITERATES(5-6/x,x,2)` → `[2,2]`;
    `ITERATES(5-6/x,x,1.8)` (approX) ends `…,3,3`; `ITERATES(COS(x),x,0.3)` ends in a cycle (`…,34111/46153,7770/10513,34111/46153`).
114. **`FACTOR(x^2-1)` and `EXPAND((x+1)^3)`** (Simplify) → `(x+1)*(x-1)` and `x^3+3*x^2+3*x+1`: one argument each, and Simplify keeps the factored form.
115. **`APPROX(1/3)` and `APPROX(1/3,20)`** return `1/3` under both Simplify and approX: Derive 3.14's `APPROX` does not approximate, so AkinoCAS adds no `approx`.
116. **`SUM(r^n,n,1,m)`** (Simplify) → `r^(m+1)/(r-1)-r/(r-1)`; `SUM(r^n,n,0,m)` → `r^(m+1)/(r-1)-1/(r-1)`; `SUM(r^n,n,a,b)` → `r^a/(1-r)+r^(b+1)/(r-1)`;
    `SUM(r^(2*n),n,1,m)` → `r^(2*(m+1))/(r^2-1)-r^2/(r^2-1)`; `SUM(n*r^n,n,1,m)` → `r^(m+1)*(m*(r-1)-1)/(r-1)^2+r/(r-1)^2`; `SUM(r^n,n,1,inf)` → `?`. Derive gives the generic formula
    and no case for `r = 1`; AkinoCAS answers `piecewise(m, r = 1, (r - r^(m + 1))/(1 - r), r /= 1)` (a decided difference, exact at `r = 1`).
117. **Parametric integrals have no case split** (Simplify): `INT(e^(a*x),x)` → `e^(a*x)/(a*LN(e))` (plain `e` is a variable in Derive), `INT(SIN(a*x),x)` → `-COS(a*x)/a`, `INT(COS(n*x),x)` → `SIN(n*x)/n`,
    `INT(x*e^(a*x),x)` → `e^(a*x)*(x/(a*LN(e))-1/(a^2*LN(e)^2))`, `INT(1/(x^2+a),x)` → `ATAN(x/SQRT(a))/SQRT(a)`, `INT(a^x,x)` → `a^x/LN(a)`. AkinoCAS keeps the case (`piecewise(…, a /= 0, x)`).
118. **`INT(x^n,x,1,2)`** → `(2^(n+1)-1)/(n+1)`; `INT(x^n,x,a,b)` → `(b^(n+1)-a^(n+1))/(n+1)`; `INT(x^n,x,0,1)` → `?`. AkinoCAS answers the first as `piecewise(2^(n + 1)/(n + 1) - 1/(n + 1), n /= -1, ln(2))`
    and, since Phase 15, answers the second as `F(b) - F(a)` with a warning (checks 120–123) and echoes the third (Derive's `?`).
119. **The logarithmic family is anchored at `x = 1`**: `INT(x^n,x)` → `(x^(n+1)-1)/(n+1)`, `INT(x^a,x)` → `(x^(a+1)-1)/(a+1)`, `INT(a*x^n,x)` → `a*(x^(n+1)-1)/(n+1)`,
    `INT(x^n*LN(x),x)` → `(x^(n+1)*((n+1)*LN(x)-1)+1)/(n+1)^2`; `e^(a*x)/a` and `a^x/LN(a)` are not anchored.
120. **A definite integral with symbolic bounds is `F(b)-F(a)` of the generic antiderivative** (Simplify, 2026-12-16): `INT(x^n,x,1,b)` → `(b^(n+1)-1)/(n+1)`, `INT(x^n,x,a,1)` → `(1-a^(n+1))/(n+1)`,
    `INT(x^n,x,2,3)` → `(3^(n+1)-2^(n+1))/(n+1)`, `INT(x^a,x,a,b)` → `(b^(a+1)-a^(a+1))/(a+1)`, `INT(x^n*LN(x),x,1,b)` → `(b^(n+1)*((n+1)*LN(b)-1)+1)/(n+1)^2`, `INT(x^2,x,a,b)` → `b^3/3-a^3/3`.
121. **The logarithm family and the rational ones**: `INT(1/x,x,a,b)` → `LN(b)-LN(a)`, `INT(1/x,x,1,b)` → `LN(b)`, `INT(x^(-1),x,2,3)` → `LN(3/2)`, `INT(1/(x^2+k),x,0,1)` → `ATAN(1/SQRT(k))/SQRT(k)`,
    `INT(1/(x^2+k),x,a,b)` → `ATAN(b/SQRT(k))/SQRT(k)-ATAN(a/SQRT(k))/SQRT(k)`, `INT(1/(a*x+b),x,0,1)` → `LN(a+b)/a-LN(b)/a`, `INT(1/(a*x+b),x,c,d)` → `LN(a*d+b)/a-LN(a*c+b)/a`,
    `INT((a*x+b)^n,x,0,1)` → `(a+b)^(n+1)/(a*(n+1))-b^(n+1)/(a*(n+1))`.
122. **A bound at the pole or at infinity gives `?`**: `INT(x^n,x,0,b)`, `INT(x^n,x,0,1)` and `INT(x^n,x,1,inf)` → `?`. AkinoCAS echoes the integral for these (ADR 0058).
123. **Derive does not see the singularity**: `INT(x^n,x,-1,1)` → `(COS(pi*n)+1)/(n+1)+#i*SIN(pi*n)/(n+1)` (a complex value for a real integrand). The parametric exponentials and sines are exact:
    `INT(e^(k*x),x,a,b)` → `e^(b*k)/(k*LN(e))-e^(a*k)/(k*LN(e))`, `INT(SIN(k*x),x,a,b)` → `COS(a*k)/k-COS(b*k)/k`, `INT(a^x,x,0,1)` → `(a-1)/LN(a)`.
    AkinoCAS (ADR 0058) answers the first group as `F(b)-F(a)` with a warning; symplex gives `ln(b/a)` and `(b^(n+1) - a^(n+1))/(n+1)` itself once the symbols are declared positive.

124. **A divergent improper integral is `inf` or `-inf`** (run 2026-12-16): `INT(1/x,x,1,inf)`, `INT(1/SQRT(x),x,1,inf)`, `INT(x,x,0,inf)`, `INT(1/x,x,0,1)` and `INT(1/x^2,x,0,1)` → `inf`;
    `INT(1/x,x,-inf,-1)` → `-inf` (the integrand is negative there). An oscillating one is not decided: `INT(SIN(x),x,0,inf)` → `SIN(inf)+1`. A convergent one is exact: `INT(1/x^2,x,1,inf)` → `1`.
    AkinoCAS (ADR 0060) answers `inf`/`-inf` only when symplex proves the divergence and the integrand's sign is provable on a bound pair that does not cross 0; `SIN(x)` stays an echo.
125. **An undecided parameter gives `?`**: `INT(1/x^b,x,1,inf)` with `b` plain real → `?`; with `b :∈ Real (0, ∞)` → `?` too; `INT(e^(-a*x),x,0,inf)` → `?` even with `a :∈ Real (0, ∞)` (AkinoCAS answers `1/a` once `a` is positive).
    `INT(1/(x^2+k),x,0,inf)` → `pi/(2*SQRT(k))` with no check on `k`. AkinoCAS keeps the echo for the undecided ones.
126. **A declared interval decides them** (the declaration read back from the file as `b:epsilonReal (1,inf)`): `b :∈ Real (1, ∞)`: `INT(1/x^b,x,1,inf)` → `1/(b-1)`; `b :∈ Real (-1, ∞)`: `INT(x^b,x,0,1)` → `1/(b+1)`;
    `b :∈ Real (0, 1)`: `INT(1/x^b,x,0,1)` → `1/(1-b)`. The interval is taken as given, not only as a sign.

### Checks for functions of a complex constant (Claude, 2026-12-16, with `just derive`, one entry per run; pinned by `crates/acas-symplex/tests/complex_arguments.rs` except the spelling of the hyperbolics, see check 134)

127. **Trigonometric and hyperbolic functions of `a+b#i` split into real and imaginary parts, hyperbolics as exponentials.** `SIN(3+4#i)` → `(#e^4/2+#e^(-4)/2)*SIN(3)+#i*(#e^4/2-#e^(-4)/2)*COS(3)`;
    `COS(3+4#i)` → `(#e^4/2+#e^(-4)/2)*COS(3)+#i*#e^(-4)*(1-#e^8)*SIN(3)/2`; `SINH(1+#i)` → `#e^(-1)*(#e^2-1)*COS(1)/2+#i*#e^(-1)*(#e^2+1)*SIN(1)/2`;
    `COSH(3+4#i)` → `(#e^3/2+#e^(-3)/2)*COS(4)+#i*(#e^3/2-#e^(-3)/2)*SIN(4)`; `TAN(1+#i)` → `2*#e^2*SIN(2)/(2*#e^2*COS(2)+#e^4+1)+#i*(#e^2+1)*(#e^2-1)/(2*#e^2*COS(2)+#e^4+1)`;
    `SIN(#i)` → `#i*(#e/2-#e^(-1)/2)`; `COSH(#i)` → `COS(1)`; `RE(SIN(3+4#i))` → `(#e^4/2+#e^(-4)/2)*SIN(3)`. `SIN(3+4#i)^2` → `-#e^(-8)*(#e^16+1)*COS(6)/4+1/2+#i*…` (AkinoCAS gives `sin(3+4i)^2+cos(3+4i)^2` → `1`).
    `SIN(x+#i*y)` with real `x`, `y` → `-#e^(-y+#i*(2*x+pi)/2)/2-#e^(y-#i*(2*x+pi)/2)/2`, an exponential form that does not read as the split.
128. **`EXP` splits only when the parts are exact:** `EXP(#i*pi/3)` → `1/2+SQRT(3)*#i/2`; `EXP(1+#i)` → `#e^(1+#i)`.
129. **`LN` of a complex constant:** `LN(1+#i)` → `LN(2)/2+pi*#i/4`; `LN(3+4#i)` → `LN(5)+#i*(pi/2-ATAN(3/4))`; `LN(-2)` → `LN(2)+pi*#i`.
130. **Powers with a complex base or exponent:** `#i^#i` → `#e^(-pi/2)`; `(1+#i)^(1+#i)` → `#e^(-pi/4)*(COS(LN(2)/2)-SIN(LN(2)/2))+#i*#e^(-pi/4)*(COS(LN(2)/2)+SIN(LN(2)/2))`; `SQRT(#i)` → `SQRT(2)/2+SQRT(2)*#i/2`; `(3+4#i)^(1/2)` → `2+#i`.
131. **`ASIN` and `ACOS` of a real number beyond 1:** `ASIN(2)` → `pi/2+#i*(LN(2)-2*LN(SQRT(3)+1))` (= `pi/2-#i*LN(2+SQRT(3))`); `ASIN(-2)` → `-pi/2+#i*(2*LN(SQRT(3)+1)-LN(2))`;
    `ACOS(2)` → `#i*(2*LN(SQRT(3)+1)-LN(2))`; `ACOS(-2)` → `pi+#i*(LN(2)-2*LN(SQRT(3)+1))`; `RE(ASIN(2))` → `pi/2`; `IM(ASIN(2))` → `LN(2)-2*LN(SQRT(3)+1)`.
132. **`ASIN`, `ACOS` and `ATAN` of a pure imaginary:** `ASIN(#i)` → `#i*LN(SQRT(2)+1)`; `ACOS(#i)` → `pi/2-#i*LN(SQRT(2)+1)`; `ATAN(#i/2)` → `#i*LN(3)/2`; `ATAN(-#i/2)` → `-#i*LN(3)/2`;
    `ATAN(2#i)` → `-pi/2+#i*LN(3)/2` (the C99 and mpmath value is `+pi/2`).
133. **The same rows under `Branch:=Real`:** `ASIN(2)` → `pi/2+#i*(LN(2)-2*LN(SQRT(3)+1))`, `SIN(3+4#i)` as in check 127, `LN(-1)` → `pi*#i`. Branch does not change them.
134. **Derive writes every hyperbolic function as exponentials:** `SINH(x)` → `#e^x/2-#e^(-x)/2`; `TANH(1)` → `(#e^2-1)/(#e^2+1)`; `COSH(4)` is shown as `#e^4/2+#e^(-4)/2`. AkinoCAS keeps `sinh` and `cosh` (a recorded difference; ADR 0062).
135. **A real base with a complex exponent is not split:** `2^(1+#i)` → `2*#e^(#i*LN(2))`; `2^#i` → `#e^(#i*LN(2))`; `EXP(#i)` → `#e^#i`; `x^#i` → `x^#i`. Only a complex base is (check 130).
136. **soLve of an inequality gives one entry per piece, and one chained entry for a bounded piece** (`l 1 enter`, 2026-12-16): `x^2>4` → `x>2` and `x<-2` (two entries); `2*x<12` → `x<6`; `-2*x<12` → `x>-6`;
    `ABS(x)<3` → `-3<x<3`; `x^2<=4` → `-2<=x<=2`; `x^3-x<0` → `x<-1` and `0<x<1`; `1/x>1` → `0<x<1`; `ABS(x-1)>2` → `x<-1` and `x>3`; `x^2-2>0` → `x>SQRT(2)` and `x<-SQRT(2)`;
    `(x-1)*(x+2)>=0` → `x>=1` and `x<=-2`. The order of the pieces is not always ascending (`x^2>4` is descending, `x^3-x<0` ascending). AkinoCAS answers the pieces ascending.
137. **No solution, every value and echo:** `x^2<0` → no entry ("No solutions found"); `x^2+1>0` → `x=@1`; `SIN(x)>1/2` → `SIN(x)>1/2` (echoed). AkinoCAS: no entry with a note, `x = @1`, and the inequality echoed.
138. **`SOLVE(x^2>4,x)`** (Simplify of the function form) → `[x>2,x<-2]`, the vector of the pieces.
139. **A symbolic coefficient and a second variable:** `k*x<12` (unknown `x`, `k` free) → `x*SIGN(k)<12/ABS(k)`; `2*x+3*y<6` (unknown `x`) → `x<3*(2-y)/2`.
140. **`AND` and `OR` are not simplified:** `x>1 AND x<5` → `x>1 AND x<5`; `x>1 OR x<-1` → `x>1 OR x<-1`; `x^2>4 AND x>0` (soLve) → `(x>2 OR x<-2) AND x>0`. AkinoCAS has no `and`/`or` heads (ADR 0063).
141. **Derive's boundary can be wrong:** `(x-1)/(x+1)<=0` → `-1<=x<=1`, which includes the pole at `x = -1`. The right answer is `-1<x<=1`, which symplex gives and AkinoCAS keeps (a decided difference, ADR 0063).
142. **Branch Real on the chapter 12 and 16 examples** (`Branch:=Real` as the first entry, then `s n enter`, 2026-12-17): `(-8)^(1/3)` → `-2`; `INT(1/(x-1)^(2/3),x,0,3)` → `3*2^(1/3)+3`; `INT(x^(1/3),x,-8,0)` → `-12`. The calculus result is real because the branch applies to the whole Simplify, the integral's evaluation included. AkinoCAS's engine gives the same three values with `SimplifyOptions { branch: Branch::Real }`.
143. **The same entries under the default Branch (Principal):** `INT(1/(x-1)^(2/3),x,0,3)` → `3*2^(1/3)-3/2-3*SQRT(3)*#i/2`; `(-8)^(1/3)` → `1+SQRT(3)*#i`. AkinoCAS gives both forms unchanged.
144. **The built-in function list** is `DERIVE.HLP` of Derive 3.14 (sections 6.1–6.14, 7, 8, 10). It names `ASEC ACSC ASECH ACSCH ACOTH SECH CSCH STEP CHI IF PERM RANDOM PRIME NEXT_PRIME NUMERATOR DENOMINATOR QUOTIENT REMAINDER POLY_GCD TERMS FACTORS VARIABLES LHS RHS MODS IDENTITY_MATRIX DIMENSION ELEMENT APPEND DELETE_ELEMENT INSERT_ELEMENT REPLACE_ELEMENT REVERSE_VECTOR SELECT CROSS TRACE CHARPOLY GRAD DIV LAPLACIAN CURL POTENTIAL VECTOR_POTENTIAL APPROX` as built-ins; none of them is defined in the `.MTH` utility files (`CROSS`, `GRAD`, `DIV`, `CURL` included). `TANGENT` is in `DIF_APPS.MTH`, `OUTER` and `JACOBIAN` in `VECTOR.MTH`.
145. **Inverse and hyperbolic reciprocals** (2026-12-17, one entry per run: a run of nine `s n enter` never finished): `ASEC(2)` → `pi/3`; `ASEC(x)` → `pi/2-ASIN(1/x)`; `ACOTH(2)` → `LN(3)/2`; `SECH(0)` → `1`; `SECH(x)` → `2*#e^x/(#e^(2*x)+1)`. `ACSC`, `ASECH`, `ACSCH` and `CSCH` were not run; they follow the same reciprocal definitions.
146. **`STEP` and `CHI`:** `STEP(x)` → `SIGN(x)/2+1/2`; `STEP(0)` → `"+-"1/2+1/2`; `CHI(1,x,3)` → `SIGN(x-1)/2-SIGN(x-3)/2`; `CHI(1,2,3)` → `1`. `STEP(2)` printed nothing within 60 s (a hang, not an answer). AkinoCAS gives `1/2` for `STEP(0)` (`sign(0)` is `0`), a decided difference.
147. **`IF`:** `IF(x>0,x,0)` → `IF(x>0,x,0)` (an undecidable condition stays); `IF(1>0,5,6)` → `5`.
148. **Matrix and integer built-ins:** `TRACE([[1,2],[3,4]])` → `5`; `DIMENSION([1,2,3])` → `3`; `DIMENSION([[1,2],[3,4],[5,6]])` → `3` (the row count); `PERM(5,2)` → `20`; `IDENTITY_MATRIX(3)` → `[[1,0,0],[0,1,0],[0,0,1]]`; `ELEMENT([7,8,9],2)` → `8`; `ELEMENT([[1,2],[3,4]],2,1)` → `3`; `CROSS([1,2,3],[4,5,6])` → `[-3,6,-3]`; `ATAN(1,1)` → `pi/4`.
149. **Precision modes** (2026-12-17; the entry `Precision:=Mixed` or `Precision:=Approximate` first in the file, then Simplify, digits 6): Mixed keeps a rational and approximates the rest: `1/3` → `1/3`; `SQRT(2)` → `1.41421`;
   `x^2/3+SQRT(2)*x` → `x^2/3+1.41421*x`; `SIN(1)` → `0.841470` (the trailing zero shows). Approximate approximates every non-integer number: `SQRT(2)` → `1.41421`; `x^2/3+SQRT(2)*x` → `0.333333*x^2+1.41421*x`; `SIN(1)` → `0.841470`.
   `Approximate` with `1/3` printed nothing within 60 s (a hang, not an answer).
150. **Precision digits:** `PrecisionDigits:=12` and `Precision:=Approximate`, then Simplify of `SQRT(2)` → `1.41421356237` (12 significant digits). Both settings are plain assignment entries, in a loaded file or typed.
151. **Factor and Solve under the modes:** Approximate, Factor with the Complex amount, `x^2-5x+7` → `(x-2.5+0.866025*#i)*(x-2.5-0.866025*#i)` (the book's ch4 form). Mixed, soLve `x^2-5x+7=0` → `x=5/2-0.866025*#i` is the first line (the rational part stays exact, the irrational part is a decimal).
   Factor under Mixed, and soLve under Approximate, printed nothing within 60 s (unverified; the book says Mixed gives "almost exactly the same result" as Approximate).
152. **Output radix** (`Options Radix`, keys `o r tab b enter`: the form lists Input and Output, each Binary / Octal / Decimal / Hexadecimal / Other; Tab moves to Output). The command inserts the assignment entry `OutputBase := Binary` into the worksheet.
   The assignment typed in a file (`OutputBase:=2`) does nothing: it is an ordinary variable. After the form, Simplify of an entry shows the result in base 2 on the screen: `32` → `100000`; `1/3` → `1/11` (numerator and denominator); `x^4-1` simplified → `x^100-1` (the exponent is in base 2 too);
   Factor (Rational) of `x^4-1` → `(x+1)(x-1)(x^10+1)` (the book's exercise: `x^2` shows as `x^10`); `[x^10,2^100]` → `[x^1010, 1000…0]`. Entries made before the change keep the base they were shown in (`#3: 1/3`, `#4: [x^10, 2^100]` unchanged). `Transfer Save Derive` still writes decimal: a saved file reads back in base 10.
   approX in base 2 counts the digits in the output base: `1/3` → `0.0101010`, `1.5` → `1.1`, `-5` → `-101`, `SQRT(2)` → `1.01101`.
153. **Hexadecimal output:** `255` → `0FF`: digits are upper case, and a number whose first digit is a letter gets a leading `0` (so it reads back under check 154).
154. **Input radix** (`o r h enter`, Input Hexadecimal; the command inserts `InputBase := Hexadecimal`; keys `a … enter` author the text): `10` → `16`; `10.8` → `16.5` (a point is allowed, the fraction is in the base); `0ff` → `255`; `1a` → `26`; `ff` stays the product `f·f`, `a` stays the name `a`;
   `1g` is the product `1·g` (a letter that is not a digit ends the number). A decimal digit that the base does not have is a syntax error: `12` in Binary gives "Syntax error detected at cursor". A token that starts with a digit is a number and continues with the letters that are digits; a token that starts with a letter is a name. The `+` key name did not type in the harness; use one operand per entry.

## 3. Provenance: annotations (M 3.12)

- Every entry has an **annotation**, shown on the status line when it is highlighted:
  - `User`: the entry was typed;
  - `Simp(#3)`, `Simp(#3')` and `Approx(#2)`: results of commands;
  - `Sub(#1)` and `Simp(Sub(#1))`: a substitution, then a simplification;
  - `9*10`: the result of a Build.
- **Manage Annotate** replaces the annotation with any text; the status line shows the first 40
  characters. Annotations are saved in `.MTH` files and printed.
- **Demo files (`.DMO`)** are sessions whose annotations act as narration. *Transfer Demo* replays
  one entry at a time: it shows the entry, simplifies it, shows the result and waits for a key. Users
  could write their own tutorials this way.
- A quoted "text" is a variable name in Derive, so a session could hold free-text comments as entries
  (M 4.1).

## 4. Input syntax facts (M 3.1, 3.4, 4.1, 6.1; G ch12, App. A)

These facts bear directly on the open questions in [input-syntax.md](../input-syntax.md):

| Topic | What Derive did |
|---|---|
| Implicit multiplication | Character mode is the default: `xyz` means x·y·z. A space or parentheses also multiply: `2 (3+5)`. |
| **Character mode scope** | Character mode applies only to **undeclared** variables. Variables that have a value (`:=`) or a domain (Declare), and all functions, may have multi-letter names in either mode (M 4.1). |
| Word mode | `InputMode := Word`. A name is a letter followed by letters, digits or `_` (`x1`, `velocity`, `light_years`), and names must be separated by spaces or operators. The book switches to word mode for `force = mass acceleration` and the gas law `p1 v1/t1 = p2 v2/t2`, then back to character mode (G ch1, ch12). |
| Always-names | `x_` (a letter followed by underscores), `@123`, and any `"quoted text"`. Quoted text was used for comments and for chemistry-style symbols like `"H2O"` (G ch16). |
| **e and i** | Plain `e` and `i` are **ordinary variables**. Euler's number is `#e` (Alt-E, shown as ê) and the imaginary unit is `#i` (Alt-I, shown as î). The manual says outright that the bare name `e` is free for energy or eccentricity (M 6.1). |
| Constants | `pi` (Alt-P); `deg` (π/180, shown as °), so `sin(30 deg)` works; `inf`; `"+-"` (±); `?` (undefined). |
| **Function parentheses** | Optional when there is a single argument that is an integer, a decimal or a variable: `SIN x`, `SQRT 25` (M 3.4). `SQRT^3 25` means (√25)³. |
| Reserved names | Built-in functions and constants cannot be variables or be redefined. |
| Greek | Typed as English names, but only 12 are recognised: alpha beta gamma delta epsilon theta mu pi sigma tau phi omega (M 4.1). |
| Case | Case-insensitive by default; variables are displayed in lowercase and functions in UPPERCASE. |
| Brackets | `[ ]` is for vectors only, `{ }` is not grouping, `%` is percent. |
| Pitfall noted | `9^1/3` means 9¹/3 (M 3.1). |
| Children's surprise | In character mode `andrea` contains `re`, which Derive read as the real-part function RE (G App. B). Built-in names hidden inside letter products surprise beginners. |

## 5. Settings live in the document (M 3.8–3.13, ch4, ch6)

- Options and Manage commands **insert an assignment entry** into the algebra window, and the same
  line can be typed:
  - precision and notation: `Precision := Approximate`, `PrecisionDigits := 10`,
    `Notation := Rational`;
  - input and display: `InputMode := Word`, `CaseMode := Sensitive`, `TimesOperator := Dot`;
  - simplification direction: `Branch := Real`, `Trigonometry := Expand`,
    `Exponential := Collect`, `Angle := Degree`;
  - and so on.

  The worksheet therefore **records which settings were in force** at each step.
- **Precision** is Exact (the default), Approximate or Mixed, with a separate number of digits
  (default 6). **Notation** (display) is set apart from precision. **approX** is a one-shot
  Simplify in approximate mode; `APPROX(u, n)` is the function form.
- **Simplification direction** is controlled by settings, not separate commands:
  - Trigonometry: Auto, Collect or Expand, toward Sines or Cosines;
  - Exponential and Logarithm: Auto, Collect or Expand;
  - Branch: Principal, Real or Any (with Branch Real, (−8)^(1/3) = −2);
  - Ordering: the main variables.
- The whole state can also be saved to `DERIVE.INI`. The owner remembers the configuration system
  as disliked, and the book keeps telling the reader to **"reset precision to 6 / go back to Exact /
  return trig to Auto"** after an exercise (G ch2, ch4, ch9). Settings were global and sticky, and
  easy to forget.

## 6. Declarations, definitions, simplification (M ch4)

- **Declare Variable** opens a form:
  - name;
  - Value, Integer, Real, Complex or Nonscalar;
  - an interval: All, Positive, Negative, non-positive, non-negative, or Interval with editable
    bounds.

  It inserts an entry such as `x :∈ Real (0, ∞)`. Domains enable transformations:
  `|x|` → `x` when x > 0, and `|x|` → `−x` when x < 0 (G ch12).
- Assignments `name := expr` are substituted **repeatedly at Simplify time** until nothing assigned is
  left. `name :=` clears the assignment. Recursion is detected.
- Functions are defined with `F(x) := …`. A blank definition gives an *arbitrary* function, for
  which the chain rule produces `F'`. Definitions are expanded at Simplify time.
- **Simplify philosophy:** reach a "sufficiently simple" form while transforming as little as
  necessary; transformations are applied only when they are valid for the declared domains.
- **Echo.** When Derive cannot or will not transform, it returns the input unchanged. The book lists
  three different meanings for this (G ch12):
  1. no correct answer exists (inverse of a singular matrix);
  2. the result needs a setting changed (`sin 2x` needs Trigonometry Expand);
  3. the system cannot do it ("Memory Full" on `sin 2x = cos 3x`).

  The book also advises: "if Derive echoes, it may be doing something subtle; declare b positive"
  (G ch14). Echo is ambiguous, and AkinoCAS's "honest results" principle should say *why*.
- Care with cases is shown off as a feature:
  - ∫xⁿ dx is given in a form valid for n = −1 (taking the limit as n → −1 gives ln x);
  - `kx < 12` stays unsolved until the sign of k is declared;
  - `|x|` is not simplified for an unknown sign (G ch12).

## 7. Algebra and calculus commands (M ch4, ch7)

| Command | Prompts / options | Notes |
|---|---|---|
| Simplify `S` | entry | Simplifies both sides of a relation separately; it never moves terms. |
| Expand `E` | entry, variables | Rational expressions get partial fractions. |
| Factor `F` | entry, **Amount: Trivial / Squarefree / Rational / raDical / Complex**, variables | Integers factor into primes. The book climbs the levels as "stronger medicine" (G ch4). |
| soLve `L` | entry, variable | **Each solution becomes its own entry** (`x = 2`, `x = 3`); the function `SOLVE()` returns a vector. A system is a vector of equations. Arbitrary constants are `@1`, `@2`. Failure gives "No solutions found". Inequalities are supported. In approximate mode it does a numeric root search and asks for an interval. |
| Manage Substitute | **one prompt per variable, pre-filled** with the variable's name; Enter keeps it | Substitution is simultaneous. On a subexpression it replaces every exact match. The result is **not simplified** (`Sub(#1)`); Ctrl-Enter simplifies it too. |
| approX `X` | entry | Gives a decimal at the current number of digits. |
| Calculus Differentiate / Integrate / Limit / Sum / Product / Taylor | variable, then order, bounds or point; Limit asks Above, Below or Both | **Creates the unevaluated, typeset operator as a new entry**; Simplify is a separate step (or Ctrl-Enter). Integrate or Sum with blank bounds gives the antiderivative or antidifference. A negative order in `DIF` gives antiderivatives. "No elementary integral" is reported. Numeric integration warns "Dubious accuracy". |
| Calculus Vector | variable, start, end, step | Builds `VECTOR(u, k, m, n, s)`, used for tables and families. |
| Declare Matrix / vectoR | dimensions, then each element | Form-based matrix entry. |

- **Commands distribute over vectors**: Factor, Expand, Differentiate, Integrate, Sum, Limit, approX
  and Plot apply element-wise (G ch1). Combined with `VECTOR`, this is the main pattern-finding tool.
- **Equation arithmetic** (M 4.13):
  - `eq ± eq`, `eq × expr` and `#n − 6` act on both sides;
  - `f(eq)` applies f to both sides (`EXP(LN x = 5)` gives `x = e⁵`).

  Manual solving, completing the square and elimination are taught this way. The manual warns that
  squaring adds spurious solutions and that inverse trig loses some; it says to verify by
  substitution.
- Algebra window as **blackboard**: entries are independent statements, not simultaneous facts
  (M 4.13).
- Other functions used in the book:
  - `ITERATES` and `ITERATE` (fixed points, Newton);
  - `IF(test, then, else, unknown)`, which drives piecewise plots;
  - `CHI(a, x, b)`, an indicator function;
  - `FIT` for least squares, `TRUTH_TABLE`, `RE`/`IM`, `MAX`/`MIN`, `EIGENVALUES`.

## 8. Plotting (M ch5; G ch3, ch9–11, ch13–16)

- **Plot is a two-step command.** From the algebra window, `Plot` asks where the plot window goes
  (Beside, Under or Overlay). The plot window has its own menu
  (`Algebra Center Delete Help Move Options Plot Quit Range Scale Transfer Window aXes Zoom`), and
  *its* `Plot` adds the highlighted algebra entry to the window's **plot list**. The book's rhythm is
  "A (Algebra), arrow up to the entry, P (to the plot window), P (plot)".
- **Plot list management:** Delete First, Last, **Butlast** (all but the last) or All. The list is
  independent of the algebra entries.
- Status line: `Cross x: y:   Scale x: y:   Derive 2D-plot`, where Scale is units per tick.
- **The cross:**
  - the arrows move it by one pixel; PgUp, PgDn, Ctrl-Left and Ctrl-Right move it by half a tick;
  - Move types exact coordinates;
  - the book reads coordinates off the status line and *authors them* into the algebra window to
    solve equations graphically (G ch1, ch7, ch11).
- **Trace** (F3): the cross follows the curve; Up and Down switch curve. At an undefined point it
  says "Tracing expression #n, not real and finite!" and beeps, which reveals removable
  singularities. For parametric curves it shows `at t = …`.
- **Zoom:**
  - F9 and F10 zoom both axes in and out; F7 and F8 the vertical axis; Shift-F7 and Shift-F8 the
    horizontal axis;
  - scales snap to the 1-2-5 sequence;
  - keys can be pressed while the plot is still being drawn;
  - Center re-centres the view on the cross;
  - Range shows an arrow-movable range box;
  - in follow-cross mode the view scrolls when the cross leaves it.

  Book metaphors: the "electronic helicopter" over a field of graphs (F9 lower, F10 higher) and the
  "**mathematical microscope**": zoom at a point with Scale 0.001 until the curve looks straight,
  then count grid dots to read the slope (G ch1, ch3).
- **aXes** sets titles, numbered or blank labels, and the rows and columns per tick, which control
  the **aspect ratio** ("change Ticks until the circle looks round", G ch8–9).
- **Accuracy 0–9** controls adaptive subdivision. Curves are drawn coarse to fine. Discontinuities
  do not get false vertical lines; the book praises that `1/sin x` has none (G ch3). Plots evaluate
  the *unsimplified* form in floating point, and the manual teaches how the chosen form affects
  round-off.
- **What can be plotted:**
  - `u(x)` or `y = u(x)`;
  - **implicit** `u = v`, converted to explicit form when it can be solved;
  - a **2-vector** `[x(t), y(t)]` as a parametric curve, with prompts for min and max (default −π..π)
    and **Continuous or Discrete with n points**; discrete mode draws dots, for example 12 points on
    the unit circle (G ch9);
  - a vector of **3 or more** expressions as a family of curves (`[a, b, ?]` forces two separate
    curves rather than a parametric one, G ch16);
  - a numeric 2-vector as a **point**; a vector of points as a data plot, connected or not;
  - **polar** coordinates as a window state;
  - **contours** as `VECTOR(z = u, z, …)`;
  - **3D** wireframes (Grids, Eye, Focal, Length, Hide).
- **Plotting ideas from the book:**
  - "rulers": segments `[x cos 30°, sin 30°]` for x in 0..1, drawn on the unit circle (G ch9);
  - restricting a curve to an interval by drawing it parametrically, `[x, sin x]` for x in −π/2..π/2
    (G ch11);
  - piecewise collages with `CHI` and `IF` (G ch3, ch16);
  - tangent envelopes `VECTOR(TANGENT(y, x, x0), x0, …)` (G ch16).

## 9. The "Exploring Derive" way — what the feeling is made of (G throughout)

These patterns recur across the book. Together they are the experience the owner wants to recreate.

1. **Keystroke recipes.** Each step is one letter plus Enter to accept the default (the highlighted
   entry), plus one letter for an option. A whole session can be written as a line of keys.
2. **Guess, then check, without being judged.** The user types `38·42 = 1596` with their mental
   answer on the right, and Simplify gives `1596 = 1596`. For factoring, they type
   `7x+21z−35y = 7(x+3z−5y)` and Factor Trivial leaves the guess alone and factors the left side
   (G ch2, ch4, App. B). The exact keystrokes for the factoring case are lost in the OCR
   (**Unverified** whether only the left side was highlighted). The book's phrase: Derive "lets you record a guess; it doesn't
   'comment' on your guess". Grading is the user's job.
3. **Predict first, then look.** The book says, in effect: guess the result before Derive gives it.
   Wrong guesses are welcome: "The only result better than one wrong guess is two wrong guesses"
   (G ch4).
4. **Pattern-finding with lists:**
   - `VECTOR(x^n − 1, n, 1, 10)`, then Factor, shows patterns, and eventually the cyclotomic surprise
     at n = 105;
   - `VECTOR((a+b)^n, n, 5)`, then Expand;
   - tables of sums, of trig values and of decimal periods (G ch1, ch4, ch5).
5. **Slow motion versus fast.** "Derive can produce answers quickly or it can go slowly and show the
   process clearly. We are driving…" (G ch8). Slow motion means:
   - substitute *without* simplifying, then simplify;
   - simplify only a highlighted part (`î²`);
   - solve an equation by Build steps ("subtract 5x from both sides") instead of soLve (G ch6).
6. **Many ways to solve one problem.** The book solves x² − 5x + 6 = 0 in about eight ways (G ch7; the heading of method 3 is lost in
   the OCR, so item 3 below is **Unverified**):
   1. fixed-point rearrangement, then plotting the crossings;
   2. a hand recursion with substitute and approX;
   3. nested substitution;
   4. the crossings of the graph;
   5. soLve;
   6. Factor, then solve each factor;
   7. the general formula, by solving `ax² + bx + c = 0` and then substituting a, b and c;
   8. `ITERATES`.
7. **Graph and algebra together.** Solve, then highlight one side of the equation and plot it to
   connect the roots with the crossings. Read crossings with the cross and author them as numbers.
   The book's advice is to make this graphical method a habit (G ch3, ch11).
8. **Edit, don't retype.** The recipe is F3 to copy the highlighted entry, then edit one number and
   press Enter, to step through a family. The book calls it an "effort-saving editing technique: use
   it often" (G ch5, ch9).
9. **Subtleties as lessons.** Echoes, branches (∛−8), domains and singular integrals
   (∫₋₁¹ 1/x² is wrong unless split) are things to explore, not just errors (G ch12, ch16).
10. **The session is a record.** Teachers read students' sessions afterwards. Andrea's session was
    printed with her input in bold and Derive's output in italic (G ch15, App. B).
11. **Same tool from grade 1 to calculus.** The examples range from `2x + 3x` ("2 gorillas + 3
    gorillas") to Taylor polynomials. "Derive does nothing unless the user puts in a problem"; it is
    a tool, not a course (G ch15).

## 10. Implications for AkinoCAS (Proposed unless marked Decided)

Owner decisions of 2026-12-02 are marked **Decided**: D4–D6 (ADR 0018), D10–D12 (ADR 0019),
D16 and D17 (ADR 0008 amendments). Lists (D21) and plot extras (D22–D27) are later by the
same answers. The other verdicts are proposals; "later" items that are not v1
are listed in ADR 0012.

The verdicts: **adopt** (take it largely as is), **adapt** (keep the idea in modern form), **later**
(after v1), **skip**. "Engine" means the feature needs a check against symplex first; spike S1 did
not test it.

| # | Derive feature | Current AkinoCAS design | Verdict | Engine |
|---|---|---|---|---|
| D1 | Command acts on highlighted entry; dialog pre-filled; Enter accepts | Same idea (interaction.md) | adopt: **every form must be completable with Enter only** | — |
| D2 | Subexpression command: rewriting commands → whole entry with only that part changed (nested); building commands (Calculus, soLve) → the part only | Open question 6 proposes whole entry for all | adopt per command kind (README Q6) | checked by hand (§2a, 2026-12-03) |
| D3 | F3 / F4 insert highlighted (sub)expression, also inside prompts; F6 pick-from-window while typing | F3 only, author line only | adapt: F3/F4 in every text field; a "pick" key to select from the document while a field is open | — |
| D4 | `expr =` shows `expr = value` | ADR 0018 | **Decided**: v1 | — |
| D5 | Guess-and-check: `lhs = guess` keeps the guess visible while the left side is computed | Simplify of an equation unspecified | **Decided**: v1 Check command (ADR 0018), Derive-style result `true` / `false` / echo (2026-12-03) | checked (S6, 2026-12-03) |
| D6 | Equation arithmetic (`#3 − 6`, `ln(#3)`) | ADR 0018, input-syntax R1–R4 | **Decided**: v1 (syntactic transform in `acas-expr`) | per-side Simplify checked (S6: split in the adapter) |
| D7 | Build (calculator-style construction, both-sides steps, extract subexpression) | absent | later (owner, 2026-12-02); equation arithmetic (D6) covers "both sides" in v1 | — |
| D8 | Annotations (provenance on status line) + editable notes | Provenance stored (document-model.md) | adopt: show provenance in a status line; allow a user note per entry | — |
| D9 | Demo files (step-through replay with narration) | absent | later: "replay session" mode — enables tutorials built from the book's activities | — |
| D10 | Settings as entries | Session settings in a side table | **Decided**: no settings entries; choices are command options recorded in provenance (ADR 0019) | — |
| D11 | Precision Exact / Approximate / Mixed + digits; approX | `N` approximate | **Decided**: digits is an option of Approximate (ADR 0019); Mixed later | — |
| D12 | Simplification direction settings (trig expand/collect, branch) | absent | **Decided**: command options (ADR 0019); Branch Principal / Real / Any, default Principal (2026-12-03); Simplify gets Trigonometry and Logarithm Auto / Collect / Expand, as in Derive (ADR 0024) | checked (S6): trig, Principal and Real supported; Any: owner's check pending (§2b) |
| D13 | Factor amounts (trivial … complex) | one Factor | **Decided**: all five amounts, default Rational (owner, 2026-12-03; ADR 0019) | S6: Trivial, Squarefree, Rational supported; raDical/Complex: the adapter finds the extension from the roots (ADR 0024; probe in P4.13) |
| D14 | Declare variable domain (positive, interval) | `assumptions` in settings | adopt (form → visible declaration entry) | Unverified |
| D15 | Character mode only for undeclared names | Q13 proposes LHS of `:=` read in word mode | adopt Derive's rule (it answers Q13/Q7) | — |
| D16 | `#e`, `#i`, plain `e`/`i` free | Q5 proposes e always reserved, i when complex | **Decided**: keep `e` always and `i` in the complex domain (input-syntax N5) | — |
| D17 | `sin x` without parentheses | F2: error "did you mean sin(x)?" | **Decided**: accept one simple argument; ambiguous cases are errors (input-syntax F2) | — |
| D18 | Stable labels | Positional `#n` + stable EntryId | keep positional (simpler; renumbering is a Derive chore) — README Q20 | — |
| D19 | soLve: each solution its own entry; numeric solve in interval; `@n` constants | Solve result shape unspecified | **Decided**: one entry per solution (ADR 0024); numeric solve later | one entry per solution checked by hand (§2a) |
| D20 | Calculus commands create unevaluated operator, then Simplify (or Ctrl-Enter) | F4: calculus functions stored unevaluated | adopt; add "and simplify" modifier (Ctrl+Enter) | — |
| D21 | Commands distribute over vectors; `VECTOR(u,k,m,n,s)` | absent | later (owner, 2026-12-02); first candidate after v1 | Unverified |
| D22 | Plot list with Delete Butlast; Plot distributes over list; families | several curves per plot (v1) | later (owner, 2026-12-02) | — |
| D23 | Trace with "not real and finite" | trace mode (v1) | v1 trace stays; reporting holes later (owner, 2026-12-02) | — |
| D24 | 1-2-5 zoom snapping, separate axis zoom, Center, microscope | +/- zoom, C centre (v1) | snapping and per-axis zoom later (owner, 2026-12-02) | — |
| D25 | Discrete parametric points; data points; polar; contours | later (plotting.md) | later (owner, 2026-12-02); see plotting.md §5 | — |
| D26 | Aspect-ratio control ("circle looks round") | aspect lock in the options form (v1, plotting.md §1) | already covered; a one-key toggle later | — |
| D27 | Cross coordinates copyable into the algebra window | absent | later (owner, 2026-12-02): key to insert cross x or (x, y) into the author line | — |
| D28 | Split windows, forked history | single document | skip (tabs/second document instead) | — |
| D29 | IF / ITERATES / CHI / FIT / TRUTH_TABLE / user programs, utility libraries | absent (`piecewise` plots pointwise, ADR 0059; whether Derive joins an `IF` jump is unverified, the plot windows cannot be captured headless) | later | Unverified |
| D30 | Export to Basic/C/Fortran/Pascal | LaTeX export | skip | — |
| D31 | 3D wireframe | out of v1 | later (ADR 0012) | — |
| D32 | Printable session record (input vs output styling) | LaTeX export | adopt: export marks input vs result | — |
| D33 | WordStar line-editing keys, DOS menus, colour numbers | — | skip | — |

## 11. Where the current docs disagree with Derive

| Doc | Current text | Derive fact | Action |
|---|---|---|---|
| vision §2 | "Nothing below was checked" | Owner's and Claude's memories are confirmed (A/P/S keys, word mode option, numbered list, subexpression highlighting, keyboard plot window, prompt-line options) | Done |
| input-syntax F2 | `sin x` is an error | Derive accepted it for one simple argument | **Decided**: accept one simple argument (F2) |
| input-syntax Q3/Q5 | `e`, `i` reserved | Derive kept them free and used `#e`, `#i` | **Decided**: keep `e`/`i` reserved as proposed |
| input-syntax Q7/Q13 | LHS of `:=` read in word mode | Declared names (value or domain) and functions are multi-letter in any mode | Proposed (README Q13) |
| interaction.md | Commands pick the highlighted entry | Same; also Enter-accepts-default dialogs, Ctrl-Enter "and simplify" | Added (interaction.md §5) |
| document-model.md | Settings in a session table | Settings as entries in the document | **Decided**: neither; command options (ADR 0019) |
| plotting.md | Polar, points/data, contours later | Central in the book (unit circle by 12 discrete points, data/FIT, polar roses) | **Decided**: later (plotting.md §5) |
