# ADR 0051 — Trigonometry Expand to a fixed point, `trig` on MCP `simplify`, pi shifts

- **Status:** Decided (drafted by Claude 2026-12-15 from the windowed replay in
  [research/exploring-derive-ch1-14-windowed-replay-2026-12-14.md](../research/exploring-derive-ch1-14-windowed-replay-2026-12-14.md);
  the owner approved the plan on 2026-12-15, accepted that the written forms differ from Derive's, and confirmed this ADR). It refines
  [ADR 0019](0019-command-options-not-global-settings.md) and
  [ADR 0024](0024-phase-4-engine-decisions.md) (Trigonometry is a Simplify option; Expand has no trig).
- **Date:** 2026-12-15
- **Implementation:** done 2026-12-15 (plan P11.9); the phase check (`just ci`, `just doc`, `just mcp-smoke`, `just test-slow`) is green.
  Two remarks from the build: symplex prints `cot(x)` as `1/tan(x)` in every mode, so `cot(x+pi)` reads `1/tan(x)`; and `expand_trig()` opens
  integer multiples up to 20 only, so `sin(40*x)` stays as typed.

## Context

Chapters 1 (P24), 9 and 11 of *Exploring Derive* use Trigonometry Expand: `sin(x+y)`, `sin(2x)`, `sin(6x)`,
`vector(sin(n*x),n,4)`. AkinoCAS has the option end to end in the engine (`SimplifyOptions.trig`, the GUI form), but

- the MCP `simplify` tool has no `trig` argument, so a client cannot reach it;
- symplex's `expand_trig()` is one shallow pass: `sin(x-y)` keeps `cos(-y)`, `sin(x+pi/6)` keeps `cos(1/6*pi)`,
  `sin(2*x+y)` keeps `cos(2*x)`, and `tan`/`cot` are not expanded (derive-reference checks 97, 98);
- `sin(x+pi)` and `cos(x+pi)` are not reduced (Derive: `-SIN(x)`, `-COS(x)`; check 99), although `sin(x+pi/2)` and `tan(x+pi)` are.

## Decision

1. **MCP `simplify` gets `trig`** (`auto` | `collect` | `expand`, default `auto`), read by the commands layer as the existing `trig`
   argument. `log` and `branch` followed in Phase 22 (done 2026-12-17: `simplify` takes `log` and `branch`, the calculus tools take `branch`). `expand` stays trig-free; its description points to
   `simplify` with `trig: "expand"`.
2. **Trigonometry Expand runs to a fixed point** (`acas-symplex`, `ops/trig.rs`, replacing the bare `expand_trig()` call): `tan` and
   `cot` of a sum or an integer multiple become `sin/cos` and `cos/sin`; `expand_trig()`; parity (`sin(-a)`, `cos(-a)`) and the
   trig functions of numbers are folded on our AST; repeat until nothing changes, with a round cap and a size cap (over the cap
   the last result before the blow-up is kept). A global `simplify()` is never run after it, because it re-collects
   `2*sin(x)*cos(x)` into `sin(2*x)`.
3. **Pi shifts reduce in Auto:** in `sin`, `cos`, `tan` and `cot` a term `k*pi` (integer `k`) of a sum argument is removed with the sign
   `(-1)^k` for `sin` and `cos` (`deg` is already `pi/180` there). Only the `pi` term is touched.
4. **The written forms differ from Derive's, by decision.** Derive's text mixes sines and cosines per multiple (`cos 2x` is
   `2*COS(x)^2-1`, `cos 3x` is `COS(x)*(1-4*SIN(x)^2)`, `sin 6x` has `SIN^3*COS^3`); no single rule reproduces it. The acceptance is
   **mathematical equivalence** (a numeric check at fixed points) plus AkinoCAS's own golden forms. Derive's `toward Sines/Cosines`
   choice (ADR 0024) stays out of scope.

## Consequences

- The replay scenarios of chapters 1, 9 and 11 run with `simplify … trig: expand`.
- `expand sin(x+y)` is unchanged (decided in ADR 0024); the tool description says where to go.
- A result may be larger than the input (`sin(40*x)`): the size cap keeps the answer bounded.
