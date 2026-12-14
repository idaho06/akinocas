# ADR 0047 — Angle-unit constants `deg`, `°` and `rad`

- **Status:** Decided (the owner proposed the feature and chose "unit constants" over a number-literal suffix on
  2026-12-14; drafted by Claude). **Amends** [ADR 0044](0044-word-input-mode-and-session-options.md) §3 (the `deg`
  constant), which this ADR replaces.
- **Date:** 2026-12-14

## Context

Angles are numbers in the session's angle unit (the `angle_unit` setting, radian by default; in degree mode the
argument of `sin cos tan cot sec csc` is scaled by π/180). There is no way to write an angle in the other unit:
`30deg` reads as `30·d·e·g`, `30°` is a lexer error, `rad` is `r·a·d`. *Exploring Derive* writes `deg` as a factor
everywhere, not only after a number: `sin(n*30deg)`, `cos(xdeg)`, `cos(2xdeg)`, `sin((30deg)+(60deg))`,
`cos((360+180)deg)`. Derive 3.14 (checks 64 and 78–80 of
[research/derive-reference.md](../research/derive-reference.md) §2j): `deg` is the constant π/180 (`deg` alone gives
`pi/180`, `COS(x deg)` gives `COS(pi*x/180)`, `1/30deg` gives `pi/5400`); with `Angle:=Degree` it is 1; `rad` does not
exist there (a free variable).

## Decision

1. **Two reserved constants, three spellings.** `deg` and `rad` are reserved constants (in `CONSTANTS`, used like
   `pi`: after a number, a name or a group); `°` (U+00B0) is an input glyph for `deg`, lexed to the name `deg` as `∞`
   is lexed to `inf`. The AST holds `Sym("deg")` and `Sym("rad")`; canonical text is `30*deg`, `2*rad`.
2. **The owner's rule, symmetric:** the unit of the current mode is 1 and the other unit converts.

   | | `deg` | `rad` |
   |---|---|---|
   | radian mode | π/180 | 1 |
   | degree mode | 1 | 180/π |

   In degree mode the number that results is then scaled by π/180 when it reaches a trigonometric argument, as every
   degree-mode number is, so `sin(30deg)` is `1/2` in both modes and nothing converts twice.
3. **Resolved in the engine, at its boundary, not in the parser.** Entries and files stay mode-neutral
   (`a := 30°` keeps meaning the same angle after a mode switch, the typed text is shown as typed). The symplex
   adapter replaces the two leaves by their values once, in `SymplexEngine::run` after the definitions are expanded
   and before the list generators are evaluated, and again before the second simplify of a result. The plot
   evaluator does the same with its own `Angle`. Results never contain the units.
4. **Precedence is implicit multiplication**, as in Derive: `xdeg` is x·deg in character mode, `1/30deg` is
   (1/30)·deg in normal mode and 1/(30·deg) in tight mode, `pi/6 rad` works in normal mode (write `(pi/6) rad` to be
   safe in tight mode). An unparenthesised call followed by more tokens is already an error (`sin 30deg`: "use
   parentheses"), so write `sin(30°)`. In word mode a letter run is one name (N1): `xdeg` is a name; write
   `x deg`, `x°` or `30deg`.
5. **Display** always uses the nice forms. `deg` prints as the degree sign only as the last factor of a product
   (`30°`, `x°`, `(a+b)°`): LaTeX `30{}^{\circ}` (the empty base avoids a double superscript after a power), MathML
   `<mo>°</mo>`; anywhere else it prints the word (`\mathrm{deg}`). `rad` prints `\mathrm{rad}`, after a thin space
   when it follows a factor. Canonical text stays ASCII.
6. **Reserved names:** `deg` and `rad` can no longer be defined, declared or used as parameters; in character mode
   they are known names (`deg` is no longer `d·e·g`; an explicit `d*e*g` still is).

## Out of scope

- In degree mode a symbolic trig argument keeps the π/180 factor in the result (`simplify sin(x)` gives
  `sin(pi*x/180)`, and simplifying that again scales twice), and inverse functions answer in radians
  (`asin(1/2)` gives `pi/6`, while `solve sin(x)=1/2` gives `30`). Both predate this ADR and want their own decision:
  results in the session unit.

## Tests

`acas-expr`: lexing and parsing in both input modes, reserved names, canonical round trip, LaTeX and MathML.
`acas-symplex`: both modes, numeric and exact results, `check`, `solve`, `expand`, `factor`, `derivative`, a defined
angle, a list with an angle bound. `acas-plot`: `sin(x deg)` in both modes. `acas-app`: P7's trig table as typed in the
book.
