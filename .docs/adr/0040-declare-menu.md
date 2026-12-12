# ADR 0040 — Declare menu: variable, function, vector and matrix declarations on the `D` prefix

- **Status:** Decided (owner, 2026-12-12)
- **Date:** 2026-12-12

## Context

The only declaration action was Session ▸ Declare variable… (`session.declare`, no key), a form
with Derive's prompts (name — domain — interval — value) appending `x :∈ Real Positive` or
`x := v`. Functions, vectors and matrices had no declare action: a function could only be
introduced by typing `f(x) := …` on the author line, a vector/matrix by typing `v := [a, b]`.
The AST supports all of them (`Head::Define` with a `Sym`, `Call`, `Vector` or `Matrix` value;
`definitions.rs` records `UserName::Function { arity }` so `f(…)` then parses as a call), and the
MCP server had only a `declare` tool for domains.

## Decision

A new **Declare** menu between Matrix and Plot, one command per action on the `D` prefix (free in
Home/Select), as the Calculus (`C …`) and Matrix (`M …`) menus do:

| Item | Command | Key | Form appends |
|---|---|---|---|
| Variable… | `declare.variable` (renamed from `session.declare`) | `D V` | `x :∈ Real Positive` / `x := v` (unchanged form) |
| Function… | `declare.function` | `D F` | `f(x, y) := body` |
| Vector… | `declare.vector` | `D R` | `v := [a, b, …]` |
| Matrix… | `declare.matrix` | `D M` | `A := [[…], …]` |

- **Menu mnemonics come from the keys** as before: the bar takes `d`, the items `v`/`f`/`r`/`m`
  ("vecto**r**"), Derive's letters.
- **Vector/Matrix are two consecutive forms**, as in Derive: the first asks name + size
  (default 2, 1..=100) or rows + cols (default 2×2, 1..=10 each); submitting it opens a second form
  with one field per component (`v[1]…`) or cell (`A[1,2]…`), pre-filled `0`. The dimensions form
  and the components form share the command id; they are told apart by the cell fields' `e:…`
  name prefix. Chosen over one form with live-rebuilt cells because expanding one argument into
  N fields at open time already exists (Substitute's bindings fields), while mutating the field
  list mid-form (focus clamping, last-field-submit, value carry-over) had no precedent.
- **Validation mirrors the variable form**: the name parses (in word mode) to one `Sym` that is
  not a reserved constant — a function's name also not a built-in function; parameters are
  distinct variable names; every cell/body must parse. A bad field gets its error and the
  submit is refused with the form staying open. Each submit appends one `Provenance::Authored`
  entry with its canonical text as input — one undo step — highlighted.
- **MCP**: `declare` stays for variable domains; new tools `declare_function`
  (`name`, `params`, `body`), `declare_vector` (`name`, `values`), `declare_matrix` (`name`,
  `rows`) map to new `McpRequestKind` variants and share the forms' name validation. Over MCP
  there are no phases: `values`/`rows` carry the dimensions directly.
- The form panel sizes to its form's content (egui bottom panels do that natively); the
  vector/matrix dimension fields are capped (size 1..=16, rows/cols 1..=4) so the largest
  components form still fits a normal window — a panel clips what exceeds the window, and a
  scroll area inside a content-sized panel defeats the sizing, so there is none.

## Consequences

- The rename `session.declare` → `declare.variable` is safe: menu paths come from the `MENUS`
  table, declare entries record `Provenance::Authored` (no command id in saved files), and the
  command has no args (no preference keys). Only key-override files referencing the old id change
  meaning.
- `declare.function` makes the parser accept calls: after `f(x, y) := …`, `f(3, 4)` parses as
  `Call`, and redefining the name with another arity replaces it (as `Definitions` already did
  for typed definitions).
- Palette, which-key, and the help key pages pick the four commands up from the registry; the
  menu table test (`tests/menus.rs`) pins the bar against `.docs/interaction.md` §4.
