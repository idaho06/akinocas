# ADR 0007 — Document model: numbered entry list; results are snapshots; whole-session undo

- **Status:** Decided
- **Date:** 2026-12-02
- **Details:** [`document-model.md`](../document-model.md)

## Decision

- A session is a **numbered list of entries** (`#1`, `#2`, …) like Derive's algebra window, not
  notebook cells. Commands act on the highlighted entry (or a selected subexpression of it) and append
  a new entry with the result.
- **Results are fixed snapshots** (option a). Changing a definition later does not change earlier
  results. A **re-evaluate** command recomputes an entry from its recorded origin.
- Every entry records its **provenance** (command id, input entry ids, selection path, settings), so
  live recalculation could be added later without a format break.
- **Definitions** with `:=` are in v1 (`f(x) := x^2`, `a := 3`).
- **Undo/redo** covers the whole session: inserting, deleting and editing entries, and session
  setting changes.

## Alternatives considered

- Live, spreadsheet-like recalculation: needs dependency tracking, can trigger slow recomputation.
  Rejected for v1, kept possible by provenance.
- Notebook cells (Jupyter/wxMaxima): heavier UI, weaker fit for keyboard navigation.
