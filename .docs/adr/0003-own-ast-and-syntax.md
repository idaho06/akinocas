# ADR 0003 — We own the expression tree (AST) and the input syntax

- **Status:** Decided (architecture accepted by the owner, 2026-12-02)
- **Date:** 2026-12-02

## Context

Rendering with subexpression selection, session files, tests and the input language must not depend
on an engine that is pre-1.0 and may be replaced.

## Decision

- `acas-expr` defines AkinoCAS's own AST, own parser (with error spans and hints), own plain-text
  printer, and own LaTeX/MathML printers.
- The engine adapter converts **AST → engine → AST**. Nothing else converts.
- The AST has a generic **head + arguments** node (`Node(Head, Vec<Expr>)`), with an
  `Unknown(String)`/opaque head for engine results we cannot classify, so unevaluated results
  (`Integral`, `Limit`, piecewise, special functions) survive the round trip.
- The AST keeps **presentation-friendly** structure (explicit division, subtraction/negation) because
  selection and display follow what the user sees; the adapter normalizes for the engine and a
  "presentation normalizer" turns engine results back into natural notation (e.g. `x·y^-1` → `x/y`).
  (**Proposed** detail, settle in Phase 1 design.)

## Consequences

- One conversion layer to write and test (the main cost).
- The input syntax, file format and rendering stay stable across engine upgrades.
- A second engine (e.g. alkahest) is possible later.
- **Unverified:** the symplex → AST direction depends on resolving `NumId`/`SymbolId` from outside the
  crate. Fallback if impossible: print symplex results in a stable text form and parse them with our
  own parser.
