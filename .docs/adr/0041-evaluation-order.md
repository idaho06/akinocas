# ADR 0041 — Evaluation order: whole or innermost first

- **Status:** Decided (owner, 2026-12-13)
- **Date:** 2026-12-13
- **Amends:** [ADR 0011](0011-engine-execution.md) (what a timeout returns);
  [document-model.md](../document-model.md) §5 (a new `[engine]` key)
- **Background:** `9^9^9` simplifies in Derive to `3^774840978`; in AkinoCAS it times out, because
  the whole tree reaches symplex and the final power is computed exactly (P4.5,
  `research/phase4-probes.md`). Selecting the inner power and simplifying works, so the user splits
  the work by hand.

## Context

Every operation hands symplex the whole expression, and a timeout throws the work away. For
Simplify and Expand every step preserves the value, so any intermediate tree is a correct answer,
only less reduced. Working on the sub-expressions first, innermost out, gives a usable partial
result when a later step cannot finish.

The innermost-first order can give a different form than the whole-tree call (a cancellation that
spans levels may be missed), and it costs repeated work, so it must not change the default results
the Derive checks pin.

## Decision

1. **A preference `evaluation_order`** under `[engine]`, shown in the preferences form as
   "Evaluation order", with two values:
   - `whole` (default, "Whole"): the expression goes to the operation as it is, as before;
   - `innermost_first` ("Innermost first"): every sub-expression is reduced before its parent, the
     leaves first and the root last.
2. **The walk runs in the client, not in the worker.** `acas_engine::run_ordered` takes any
   [`Engine`](../../crates/acas-engine/src/engine.rs) and sends one ordinary request per node
   that is not a leaf, putting each result in place, in post-order. The worker protocol does not
   change. A timeout on one node loses only that node, because the tree is held by the caller.
3. **Operations.**
   - Simplify and Expand follow the setting.
   - Approximate always uses `whole`: it already evaluates each maximal numeric subterm once, and
     evaluating node by node would compound rounding errors.
   - Factor, Solve and Check always use `whole`: they are not compositional.
4. **Expand's variable is chosen from the root.** When `vars` is empty and the root has exactly one
   free variable, every node request gets that variable, so a subtree is never split into partial
   fractions when the whole expression would not be.
5. **Time and errors.** One deadline covers the walk, and each node gets the time that is left.
   When a node ends with an error after at least one node has changed the tree, the result is the
   tree so far, with the note `<reason>; partial result` (`time limit reached` for a timeout, the
   error's message otherwise). An error before any progress is returned as it is, and
   `Cancelled` always is.
6. **A partial result is recorded as an ordinary entry**, with the note on the status line.
7. **Scope of the setting.** It is a command default (ADR 0019), not a session setting: it is
   not saved in the file. `EngineRequest` carries it as `order`. The MCP `simplify` and `expand`
   tools take an optional `evaluation_order` argument that overrides the preference.
8. **Numeric blow-ups are a separate fix.** `innermost_first` does not make `9^9^9` give Derive's
   answer: the last power is one node, so the result is `9^387420489` with the partial note.
   Keeping a power above a finite size symbolic, with the base rewritten to a prime power as
   Derive does, applies in both modes and has its own plan.

## Consequences

- `whole` keeps every golden result as it is.
- `EngineRequest` gains `order` with a serde default, so older request text still reads.
- Tests: `whole` goldens unchanged; `innermost_first` has fixed expected results and gives a value
  equal to the whole result; a run that times out returns the last tree with the note; Approximate
  and Factor ignore the setting.
- No time budget per node: only the job's limit applies.
