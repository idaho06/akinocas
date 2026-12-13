# ADR 0045 — Number base (`Options Radix`) for input and output

- **Status:** Proposed (Claude, 2026-12-13; confirm before relying on it).
- **Date:** 2026-12-13

## Context

*Exploring Derive* P23 sets Options Radix (input base, output base 2–36) and factors `x^4-1` in
base 2. A literal syntax such as `2#101` would clash with `#n` entry references (`#101` is read as
entry 101).

## Decision (Proposed)

1. **No literal syntax.** Like Derive, the base is an option, not part of the number: session
   options `radix_in` and `radix_out`, integers 2–36, default 10, set with ADR 0044's
   `set_option` and the GUI `Options ▸ Radix`.
2. **Input:** with `radix_in = b`, digit runs and letters `a–z` that are valid digits in base `b`
   read as integers; names that collide are unaffected unless the run is all valid digits. Decimal
   points are rejected when `b ≠ 10` (Derive allows them; unverified, check with `just derive`).
3. **Output:** integers and the integer parts of rationals print in base `radix_out`; the printer
   marks nothing else. Only the printer changes: engine results stay exact integers.
4. `acas-expr` owns both conversions, so canonical text, LaTeX and MathML follow.

## Consequences

- Canonical text is no longer re-feedable unless `radix_in = radix_out`; the MCP reply says so in a
  note when the options differ.
- Low priority: not needed by chapters 3+ except a few later exercises.

## Tests

`acas-expr`: round trips for 2, 8, 16, 36; P23 (`32` prints `100000`, `x^4-1` factors with
`11` and `101`) through `acas-mcp`.
