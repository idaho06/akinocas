# ADR 0045 — Number base (`Options Radix`) for input and output

- **Status:** **Superseded by [ADR 0065](0065-session-precision-and-radix.md)** (2026-12-17), which decides radix with Derive's checked behaviour (output of exponents, fractions and decimals; input of `0ff` and `10.8`).
  Was: Proposed (Claude, 2026-12-13), deferred out of Phase 11's scope.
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
   marks nothing else. Only the display printers change (LaTeX, MathML, the entries pane); engine
   results stay exact integers.
4. **Canonical text stays base 10.** It is the serde and engine-protocol format and every MCP reply
   shows it, so it must keep round-tripping whatever the options are. The reply shows the converted
   form beside it, and says so in a note when the options differ from base 10.

## Consequences

- Low priority: not needed by chapters 3+ except a few later exercises.

## Tests

`acas-expr`: round trips for 2, 8, 16, 36 and that canonical text does not move; P23 (`32` prints
`100000`, `x^4-1` factors with `11` and `101`) through `acas-mcp`.
