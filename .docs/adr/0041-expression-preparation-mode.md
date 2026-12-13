# ADR 0041 — Expression preparation: whole or recursive

- **Status:** Proposed (the switch and the default are the owner's, 2026-12-13; the details below
  wait for confirmation)
- **Date:** 2026-12-13
- **Amends:** [ADR 0011](0011-engine-execution.md) (the worker's time limit);
  [document-model.md](../document-model.md) §5 (a new `[engine]` key)
- **Background:** `9^9^9` simplifies in Derive to `3^774840978`; in AkinoCAS it times out, because
  the whole tree reaches symplex and the final power is computed exactly (P4.5, `research/phase4-probes.md`).
  Selecting the inner power and simplifying works, so the work is split by the user by hand.

## Context

Today every operation hands symplex the whole expression, and a timeout throws the work away.
For Simplify, Expand and Approximate the value is preserved by every step, so any intermediate
tree is a correct answer, only less reduced. Working on the sub-expressions first, innermost
out, would give a usable partial result when the root step cannot finish.

The recursive order can give a different form than the whole-tree call (a cancellation that spans
levels may be missed), and it costs repeated work, so it must not change the default results the
Derive checks pin.

## Decision

1. **A preference `engine.preparation`** with two values, shown in the preferences form:
   - `whole` (default): the expression goes to the operation as it is, as today;
   - `recursive`: the operation runs on the sub-expressions first, innermost out (post-order). Each
     node is converted, run with its already-reduced children, and written back; the root step
     gives the final result.
2. **Operations.** `recursive` applies to Simplify, Expand and Approximate. Factor and Solve are
   not compositional and always use `whole`; the form says so.
3. **Partial results.** In `recursive` mode the worker reports the tree after each node. When the
   time limit stops the job, or an operation errors, the last reported tree is the result, with a
   note that it is partial (`stopped at <limit>; partial result`). In `whole` mode a timeout stays
   an error.
4. **Scope of the setting.** It is a command default (ADR 0019), not a session setting: it is not
   saved in the file, and MCP calls take an optional `preparation` argument that overrides it.
5. **Numeric blow-ups are a separate fix.** `recursive` does not make `9^9^9` give Derive's answer:
   the last power is one node. Keeping a power above a finite size symbolic, with the base
   rewritten to a prime power as Derive does, is its own step (P4.5 follow-up) and applies in both
   modes.

## Consequences

- `whole` keeps every golden result as it is.
- Protocol (ADR 0011): a `Partial` line before `Done`; `ProcessRunner` keeps the last one and
  returns it with the note when it kills the worker on the time limit.
- Preferences: `[engine] preparation = "whole"`, an unknown value gives the default with a
  message, as for the other keys.
- Tests: recursive and whole agree on a set of expressions that finish quickly; a recursive run
  that times out returns the last tree with the note; Factor ignores the setting.
- Open: the time budget of one node (none in v1: only the job's limit), and whether Approximate
  gains anything from it.
