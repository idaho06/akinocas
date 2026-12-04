# ADR 0011 — Engine execution: off the UI thread, serializable requests, cancellable

- **Status:** Decided (owner confirmed the child-process worker after spike S2, 2026-12-02)
- **Date:** 2026-12-02 (proposed); 2026-12-02 (decided)

## Context

Symbolic operations (integration, solving, simplification of big expressions) can take very long or
never finish. Rust cannot kill a thread. symplex's `Budget` does not limit calculus/simplify calls
(spike S1).

> **Note from spike S1 (2026-12-02):** symplex calls (simplify, integrate, solve, limit, …) accept no
> `Budget` and have no cancellation; internal caps return `SymplexError::BudgetExhausted`. So a time
> limit can only be enforced by abandoning the worker thread or by a child process. Status stays
> Proposed until S2. See [`spike-s1-symplex.md`](../research/spike-s1-symplex.md).

> **Result of spike S2 (2026-12-02):** a thread worker meets the timing goal (control back within
> ~5 ms) but cannot stop a runaway job's memory: an abandoned job kept allocating inside the app
> (78 → 281 MiB in 10 s; `expand(…^60)` reaches 1.27 GiB in 10 s). A child-process worker kills in
> < 1 ms, releases the memory, isolates crashes, and costs a few ms per spawn and < 1 ms per request.
> **Recommended, then confirmed by the owner: child-process worker in v1**, canonical text
> on the wire, a nesting-depth limit in our parser, a result-size cap. See
> [`spike-s2-cancel.md`](../research/spike-s2-cancel.md) §5–6 (including the packaging and
> serialization costs).

## Decision

- The `Engine` trait is expressed as **serializable request/response types** (`EngineRequest`,
  `EngineResponse`, serde). Expressions inside them serialize as **canonical text** (the optional
  `serde` feature of `acas-expr`), so the wire format is the same stable syntax as the session file
  (this also avoids `serde_json`'s nesting limit of 128 for JSON trees). Numeric evaluation for
  plotting is **not** an engine operation: `acas-plot` has its own f64 evaluator (see `plotting.md`).
- **v1 runs symplex in a child process** (Decided after S2): the app binary started with an
  engine-worker flag, or a separate worker binary (P, decide in Phase 4). Requests/responses go over
  stdin/stdout; a reader thread on each side; each job on a large-stack thread inside the worker.
- One warm worker is kept ready. Each job has a time limit and a cancel token; on timeout, cancel or
  crash the worker is **killed** and a fresh one is spawned; the UI shows "timed out"/"cancelled".
- Memory: killing on timeout/cancel bounds a runaway job in v1. A hard per-worker memory cap
  (`setrlimit`/`prlimit` on Linux, a Job Object on Windows) is optional later, decided with its
  dependency/`unsafe` cost.
- Our parser limits nesting depth (P: 1000 levels); the adapter caps result size before sending and
  displaying.
- An in-process runner (thread) stays for tests and `FakeEngine`.

## Amendments

- **2026-12-04 (owner, Phase 4 mini-gate, [ADR 0024](0024-phase-4-engine-decisions.md)).**
  - The worker is the app binary started with `--engine-worker`, not a separate binary.
  - There is no hard memory cap in v1.
  - The default time limit is 30 s.
  - The nesting limit is `acas-expr`'s `MAX_DEPTH` = 100 (E3, P), not 1000. The worker refuses
    deeper or larger results with `EngineError::TooLarge`.

## Consequences

- The UI never blocks; a "computing…" indicator and `Esc` to cancel are part of v1.
- No CPU or memory leak from stuck jobs: a killed worker releases everything (S2: kill < 1 ms).
- Cost: a few ms per worker spawn, < 1 ms per request; packaging of the worker entry point; every
  request and result shape must be serializable.
- Windows (verified in S4, 2026-12-03, 4-vCPU VM): spawn + first job ~11 ms, ~1.7 ms per request,
  kill ~6 ms; workers exit within ~8 ms when the parent is killed, through stdin EOF alone (no
  Job Object needed). A Job Object memory cap works (the worker aborts with `0xC0000409`) but
  needs `windows-sys` and `unsafe` FFI, which the workspace forbids; it caps committed memory,
  while Linux `prlimit --as` caps address space. The cap stays optional, as decided above. See
  [`spike-s4-build.md`](../research/spike-s4-build.md) §4–5.
