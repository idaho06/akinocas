# ADR 0002 — CAS engine: `symplex` behind an adapter

- **Status:** Decided (engine choice). Adapter details: Proposed.
- **Date:** 2026-12-02
- **Research:** [`research/2026-12-02-crate-evaluation.md`](../research/2026-12-02-crate-evaluation.md)

## Context

The initial idea was to use `symrust`. Inspection showed single-character variables, a fixed
independent variable `x` (no partial derivatives), no general solver, a closed expression tree and a
crate that was 10 days old. Alternatives were evaluated (symplex, alkahest-cas, symbolica, symengine,
external Giac/Maxima).

## Decision

- Use **`symplex`** (MIT OR Apache-2.0, pure Rust) as the CAS engine.
- The owner judged that symplex's known limitations do not prevent covering the Derive-inspired
  feature set.
- symplex is **only** used inside the crate `acas-symplex`, which implements the `Engine` trait of
  `acas-engine`. No symplex type appears in any other crate (see ADR 0003).
- Pin an exact version (`symplex = "=0.60.1"` or the version current at Phase 0); upgrades are
  deliberate, one commit each, guarded by golden tests.

## Consequences

- Positive: multivariate calculus, named variables, solve, limits, series, factor, matrices; pure Rust
  builds on Windows; the public, serde-enabled `ExprTree` (`Ex::to_tree`, `Context::from_tree`)
  enables a converter to our own AST. (The node enum `ExprNode` is crate-private; corrected after
  spike S1, which passed: [`spike-s1-symplex.md`](../research/spike-s1-symplex.md).)
- Risks: single maintainer, pre-1.0 with breaking changes and changing return values, fast release
  cadence (78 releases in ~10 weeks), large crate (~425k lines → build time).
- Mitigations: adapter boundary, exact version pin, golden math tests with independently checked
  answers, a Phase 0 spike that verifies the round-trip and a capability matrix.
- Lost vs symrust: narrated step-by-step solutions (deferred anyway, ADR 0013).

## Alternatives considered

| Option | Why not (now) |
|---|---|
| `symrust` | single-char vars, x-only derivative, closed tree, very young |
| `alkahest-cas` | GMP/MPFR native deps (Windows pain); could be a second `Engine` later |
| `symbolica` | source-available license, incompatible with GPL distribution |
| Giac / Maxima as child process | heavy distribution, text protocol; kept as emergency fallback |
| Write our own CAS | far beyond solo scope |
