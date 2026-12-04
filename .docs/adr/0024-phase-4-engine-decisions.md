# ADR 0024 — Phase 4 mini-gate: engine decisions

- **Status:** Decided (owner, 2026-12-04, Phase 4 mini-gate). The details marked (P) in the plan's
  Phase 4 section are Proposed; the owner confirms each in its step's test commit.
- **Date:** 2026-12-04
- **Amends:** [ADR 0011](0011-engine-execution.md) (worker entry point, memory cap, depth limit),
  [ADR 0019](0019-command-options-not-global-settings.md) (option lists for Expand and Simplify;
  Factor raDical/Complex), [ADR 0021](0021-gate-g0-decisions.md) (Solve result shape)
- **Background:** [research/derive-reference.md](../research/derive-reference.md) §2a, §5, §7;
  spikes [S2](../research/spike-s2-cancel.md), [S4](../research/spike-s4-build.md),
  [S6](../research/spike-s6-relations.md); ADR 0020 (do what Derive did)

## Context

Phase 4 builds the full engine:

- the worker process;
- the full request with definitions and settings;
- the operations and their options;
- the presentation pass.

The plan left four questions for this gate. Detailing the steps raised four more. The owner
answered all eight. Following ADR 0020, each answer does what Derive did, wherever Derive's
behaviour is known.

## Decision

1. **Solve gives one entry per solution**, as in Derive (§2a: `x^2 − 4 = 0` gives `x = 2` and
   `x = −2`, both annotated `Solve(#n)`).
   - The engine returns one `x = value` per solution.
   - Each solution becomes its own entry, and all of them share the same provenance.
   - With no solution, no entry is added and the status line says "No solutions found" (Derive's
     message).
   - A system gives one entry per solution set (P: `[x = 2, y = 1]`).
2. **Factor raDical and Complex find their extension from the roots.**
   - Each irreducible rational factor is solved, and the square roots in its roots (and `i` for
     Complex) are passed to symplex's `factor_extension`.
   - A factor whose roots are not radicals stays unsplit, the echo Derive shows.
   - A probe step comes first. If the probe fails, the two amounts are not offered and stay
     **Unverified** (ADR 0020 item 4).
3. **Branch Any is checked in Derive first.** The owner runs the recipe in derive-reference §2b.
   Until then, Any is not offered.
4. **No memory cap on the engine worker in v1.**
   - The time limit, `Esc` cancel and kill bound a runaway job's memory (ADR 0011).
   - A cap would need a Job Object and `unsafe` FFI on Windows, which the workspace forbids (S4 §5).
5. **The worker is the app's own executable started with `--engine-worker`.**
   - `main` checks the flag before eframe starts. There is one executable to package.
   - The worker loop itself lives in `acas-engine`, which tests it with a small test-worker
     binary.
6. **The default time limit per engine job is 30 s.**
   - It is a preference (P8.2), and `Esc` always cancels (P6.7).
   - With no memory cap, it bounds a runaway job at a few GiB. S2 measured about 1.3 GiB in 10 s.
7. **Option layout as in Derive** (amends ADR 0019 Decision item 1):
   - **Expand** asks for variables only (Enter = all). A rational expression gives partial
     fractions (derive-reference §7).
   - **Simplify** has Derive's direction choices as options:
     - Trigonometry: Auto, Collect or Expand;
     - Logarithm: Auto, Collect or Expand;
     - Branch: Principal, Real or Any.

     The defaults are Auto, Auto and Principal.
   - ADR 0019's "Expand: what = all / trig / log / exp" is withdrawn.
8. **The owner checks two more Derive behaviours in DOSBox:** term order with several variables,
   and approX on an expression with free variables (derive-reference §2b). The presentation step
   (P4.9) and the Approximate step (P4.14) wait for the results.

## Consequences

- Plan, Phase 4:
  - `EngineOp` has six operations: Simplify, Expand, Factor, Approximate, Solve and Check.
  - Calculus nodes and matrix expressions are evaluated by Simplify, as in Derive (D20).
  - Substitute is a tree substitution in `acas-expr` (ADR 0018 item 5).
- The nesting limit stays at `MAX_DEPTH` = 100 (E3) on the wire and in files (P).
  - The worker refuses a result whose canonical text does not parse back, or that is over the
    size cap, with `EngineError::TooLarge`.
  - This replaces the "about 1000" levels of S2 §6 and ADR 0011, which were written before E3
    existed.
- **Gaps in the option layout (P, to confirm):** Derive also had an Exponential setting (Auto /
  Collect / Expand) and Trigonometry "toward Sines / Cosines" (derive-reference §5). Phase 4
  leaves both out and records them here (ADR 0020 item 4). Branch on Simplify follows Derive's
  Branch setting, under which `(−8)^(1/3)` simplifies to `−2` with Branch Real.
- **Gap recorded (ADR 0020 item 4):** Derive solves inequalities. symplex solves some, but the
  answer is a union of intervals, which needs logic heads (`or`/`and`) that our AST lacks. Phase 4
  returns `Unsupported` for an inequality. The gap is to be decided before Phase 6.
- `architecture.md` §4.3 is updated to the Phase 4 types.
