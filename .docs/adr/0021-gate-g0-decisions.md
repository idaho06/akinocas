# ADR 0021 — Gate G0 decisions

- **Status:** Decided (owner, 2026-12-03, at gate G0)
- **Date:** 2026-12-03
- **Amends:** [ADR 0019](0019-command-options-not-global-settings.md) (default digits),
  [interaction.md](../interaction.md) §3, §7, [document-model.md](../document-model.md) §1–2
- **Background:** [research/derive-reference.md](../research/derive-reference.md) §2a (the owner
  ran these checks by hand in Derive 3.14 under DOSBox), D2, D18, D19; ADR 0020 (do what Derive did)

## Context

Gate G0 closes Phase 0. Before Phases 2–9 are planned in detail, the open questions in the README,
`interaction.md` §7 and `input-syntax.md` §10 must be answered. Most of them were settled by doing
what Derive does (ADR 0020). The owner checked the unclear ones in a real Derive 3.14.

## Decision

1. **Commands on a highlighted part** (README Q6). There are two kinds of command, as in Derive
   (derive-reference §2a), and each command in the registry declares which kind it is.
   - **Rewriting commands** (Simplify, Expand, Factor, Approximate; Substitute probably too, but untested) produce a new entry
     that is a copy of the whole entry, with only the selected part replaced. The rest of the entry
     is not touched.
   - **Building commands** (Differentiate, Integrate, Limit, Taylor, Sum, Product, Solve) produce a
     new entry from the selected part alone.

   In both cases:
   - provenance records the selection, and the status line shows the source primed, for example
     `Simplify(#18')`;
   - afterwards the whole new entry is highlighted.
2. **The replaced part stays nested** (`2 + 3 + (x + 1)`, not `2 + 3 + x + 1`), as in Derive.
   - Such an entry is a valid tree but not in parser normal form, like engine results.
   - The printers show the grouping.
   - The session file must keep it when the session is saved and loaded again (Phase 3).
3. **Re-evaluate appends** a new entry (README Q7). Entries are snapshots and never change. Derive
   had no way to replace an entry either.
4. **Entry numbers are positional** (README Q20, D18). `#n` is the entry's current position, and a
   hidden stable id carries provenance. There is no Renumber command.
5. **Exact large integers** (README Q19). Derive computes `1000!` exactly. In Phase 4 we:
   - probe symplex's caps (`max_pow_exponent`, `max_result_digits`, the factorial limit) and raise
     them;
   - stop runaway jobs (`9^9^9`) with the worker's time limit, kill and result-size cap
     (ADR 0011), instead of low caps.
6. **Keys follow Derive's menu letters where ours differed:**
   - `L` is Solve (soLve) and `X` is Approximate (approX);
   - `V` and `N` are free;
   - in plot mode, Derive's keys are primary: F9/F10 zoom both axes, F7/F8 vertical,
     Shift+F7/F8 horizontal, F3 Trace;
   - our `+`/`-` and `T` are extra bindings for the same actions.

   The rest of the draft key map stands, including `K` for Check (README Q21).
7. **Approximate's default is 6 significant digits**, as in Derive (`1.41421`). It is a preference
   (ADR 0019), so this amends the earlier proposal of 10.
8. **Layout:** an algebra window plus an optional plot pane, placed Beside or Under (switchable),
   as Derive's Plot offered. There is no overlay and no split algebra windows (D28).
9. **Help:** a which-key popup after a prefix key, context help on `F1` and a key reference on `?`.
   A syntax reference page follows in Phase 9.
10. **Smaller items:**
    - the licence is GPL-3.0-or-later (README Q8);
    - sessions are saved as `*.acas` (README Q9);
    - the math font is STIX Two Math, as already decided in ADR 0016 (README Q11);
    - `×` and other Unicode operator synonyms are accepted (input-syntax Q4);
    - there is no range selection inside sums in v1 (Q5);
    - the *Exploring Derive* activities become Phase 6 acceptance scenarios, and tutorials come
      later (README Q22, D9).
11. **Angles are in radians by default**, as in Derive 3.14. Checked by hand: `sin(30)` approximates to
    `−0.988032`. `deg` is a constant, as in Derive.

## Consequences

- `acas-commands`: `CommandSpec` gains a `kind: Rewrite | Build` field, and applying a rewriting
  command means replacing the subtree at the selection `Path`.
- Phase 3 (P3.7): canonical text must keep a nested sum or product. Plain text such as
  `2+3+(x+1)` is flattened by the parser (normal form), so the session format needs a way to keep
  the grouping. Options are an explicit grouping marker in the canonical form, or a structural JSON
  form for non-normal trees. To be designed in Phase 3.
  Resolved by [ADR 0023](0023-nested-groups-in-canonical-text.md) (P3.0, 2026-12-04): the canonical
  parser keeps a parenthesised group.
- Derive puts each Solve solution in its own entry (§2a; D19). Decided at the Phase 4 gate:
  one entry per solution ([ADR 0024](0024-phase-4-engine-decisions.md) §1).
- `interaction.md`, `document-model.md`, `input-syntax.md` and the README are updated to match.
