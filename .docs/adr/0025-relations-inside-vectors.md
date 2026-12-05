# ADR 0025 — Relations inside vectors

- **Status:** Decided (owner, 2026-12-05)
- **Date:** 2026-12-05
- **Amends:** [input-syntax.md](../input-syntax.md) R4 and E4;
  [ADR 0018](0018-guess-and-check.md)
- **Background:** derive-reference §2b check 3 (`EIGENVALUES` gives `[w = …, w = …]`) and the
  Solve step P4.15 (systems are a vector of equations)

## Context

Input-syntax R4 made a relation anywhere outside equation arithmetic an error, a vector
included: `[#4, 1]` was `RelationOperand`, and the grammar does not read `=` inside `[ … ]` at
all. R4 was written for equation arithmetic (R2, R3): its job is to stop a relation from landing
where arithmetic makes no sense of it, such as `(a < b) = c`. Vectors were caught by the same
broad rule.

Two Phase 4 features need a vector of relations:

- Solve's systems: Derive soLves `[x + y = 3, x - y = 1]`, and each solution is a vector of
  equations, `[x = 2, y = 1]`;
- Derive's `EIGENVALUES` returns one vector of equations in `w` (check 3).

The worker refuses a result whose canonical text does not parse back (implementation-plan
Phase 4, "Depth"), so such results cannot exist until the parser reads them. Modern systems agree
with Derive here (a list of equations is how Maxima, Mathematica and SymPy write a system), so
this is not a choice between imitating Derive and serving a modern user.

## Decision

1. **A vector may hold relations,** typed and in results: `[x + y = 3, x - y = 1]`,
   `[w = 2, w = 3]`. A mixed vector such as `[x = 1, 2]` is allowed too, as in Derive; an
   operation that cannot use it refuses it.
2. **Everything else R4 forbids stays forbidden:** a relation as an operand of arithmetic other
   than R2's equation arithmetic, inside a function of several arguments, as a side of another
   relation, as a matrix row's entry (matrices are unchanged), and so on.
3. Both `parse` and `parse_canonical` read relations inside vectors, and the canonical printer
   writes them, so a vector of equations round-trips through canonical text.

## Consequences

- Implementation-plan step P4.15b changes `acas-expr` (grammar, the R4 check, printers) and then
  lets Solve solve systems with symplex's `polysys::solve_system_ex`.
- P4.18b can return `EIGENVALUES` as Derive does.
- The E4 example `[#4, 1]` → `RelationOperand` is no longer an error. `[1, #5^2]` still is: the
  fault is `#5^2` (R2 allows `^` only on an equation), not the vector.
