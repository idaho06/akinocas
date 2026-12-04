# ADR 0023 — Nested groups in canonical text

- **Status:** Decided (owner, 2026-12-04, P3.0)
- **Date:** 2026-12-04
- **Amends:** [input-syntax.md](../input-syntax.md) §8 (C3, new C7),
  [document-model.md](../document-model.md) §2.3, §4
- **Background:** [ADR 0021](0021-gate-g0-decisions.md) §2 (the replaced part stays nested),
  [ADR 0009](0009-file-formats.md) (expressions stored as canonical text), input-syntax C3 and C6

## Context

A rewriting command on a part keeps the result nested, as in Derive (ADR 0021 §2). For example,
Expand on `3*(x + 1)` inside `2 + 3*(x + 1)` gives `Add[2, Add[3*x, 3]]`, shown as
`2 + (3*x + 3)`. That tree is valid but not in parser normal form.

The session file stores canonical text (ADR 0009). Two things lose the nesting today:

- the parser's `build` splices every operand with the same head as its parent, including one
  written in parentheses, so `2 + (3*x + 3)` reloads flat;
- the canonical printer writes the first factor of a product at product level, so
  `Mul[Mul[a, b], c]` prints `a*b*c` with no parentheses. A nested sum always gets its
  parentheses.

## Decision

1. **Parentheses group, in canonical text only.** When `parse_canonical` reads an operand written
   in explicit parentheses whose head is the same `Add` or `Mul` as its parent's, it keeps it as
   one child instead of splicing it. `2 + 3 + (x + 1)` reads back as `Add[2, 3, Add[x, 1]]`.
2. **Typed input is unchanged.** `parse` still flattens (normal form), so typing
   `2 + 3 + (x + 1)` gives `Add[2, 3, x, 1]`.
3. **The canonical printer parenthesises every same-head child**, the first factor of a product
   included: `Mul[Mul[a, b], c]` prints `(a*b)*c`. The LaTeX and MathML printers show the same
   grouping.
4. **Round trip, modulo C6.**
   - Trees in normal form plus same-head groups reload exactly:
     `parse_canonical(print_canonical(e)) == e`.
   - Engine-only nodes (C6) reach a text fixpoint: save → load → save gives the same file.
     `Rational(3/4)` reloads as `3/4` (division), `Int(-2)` as `-2` (negation), and an engine
     function such as `Si(x)` as a user call `Si(x)`. This is accepted.

## Consequences

- No file text changes: sums already printed their parentheses, and nested products now get them.
- `EngineRequest` serde (canonical text) also keeps the nesting. This is harmless because symplex
  flattens it.
- New step **P3.0b** in `acas-expr` (parser, canonical printer, tests), before the session steps.
- C3's property test generator adds same-head groups.

## Alternatives considered

- **A structural JSON tree next to `text`** for entries not in normal form. It is lossless for
  nesting, `Rational` and `Opaque` too, but it is the serialized AST that ADR 0009 avoids, so AST
  refactors would break files. Rejected.
- **A grouping marker function in the text** (`2 + 3 + group(x + 1)`). It is visible in the file
  and needs a reserved name. Rejected.
