# ADR 0011 — Engine execution: off the UI thread, serializable requests, cancellable

- **Status:** Proposed
- **Date:** 2026-12-02

## Context

Symbolic operations (integration, solving, simplification of big expressions) can take very long or
never finish. Rust cannot kill a thread. Whether symplex's `Budget` limits calculus/simplify calls via
the public API is **Unverified**.

> **Note from spike S1 (2026-12-02):** symplex calls (simplify, integrate, solve, limit, …) accept no
> `Budget` and have no cancellation; internal caps return `SymplexError::BudgetExhausted`. So a time
> limit can only be enforced by abandoning the worker thread or by a child process. Status stays
> Proposed until S2. See [`spike-s1-symplex.md`](../research/spike-s1-symplex.md).

> **Result of spike S2 (2026-12-02):** a thread worker meets the timing goal (control back within
> ~5 ms) but cannot stop a runaway job's memory: an abandoned job kept allocating inside the app
> (78 → 281 MiB in 10 s; `expand(…^60)` reaches 1.27 GiB in 10 s). A child-process worker kills in
> < 1 ms, releases the memory, isolates crashes, and costs a few ms per spawn and < 1 ms per request.
> **Recommended (Proposed, awaiting owner confirmation): child-process worker in v1**, canonical text
> on the wire, a nesting-depth limit in our parser, a result-size cap. See
> [`spike-s2-cancel.md`](../research/spike-s2-cancel.md) §5–6 (including the packaging and
> serialization costs).

## Decision (proposed)

- The `Engine` trait is expressed as **serializable request/response types** (`EngineRequest`,
  `EngineResponse`, serde). Expressions inside them serialize as **canonical text** (the optional
  `serde` feature of `acas-expr`), so the wire format is the same stable syntax as the session file.
  Numeric evaluation for plotting is **not** an engine operation: `acas-plot` has its own f64
  evaluator (see `plotting.md`).
- v1 runs the engine on a **worker thread**; the UI sends requests over a channel and receives
  responses as messages (and calls `ctx.request_repaint()`).
- Each job has a time limit (passed to symplex as a `Budget` where supported) and a cancel token.
- If a job ignores cancellation, the worker thread is **abandoned** (detached) and a fresh worker is
  started; the UI shows "cancelled".
- Because requests are serializable, the engine can later move to a **child process** (true kill)
  without touching other crates.

## Consequences

- The UI never blocks; a "computing…" indicator and `Esc` to cancel are part of v1.
- Abandoned threads leak CPU until they finish — acceptable for v1, solved by the child-process option.
