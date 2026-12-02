# ADR 0010 — Workspace architecture: layered `acas-*` crates, one-way data flow

- **Status:** Decided (crate names `acas-*` requested by the owner; layering accepted)
- **Date:** 2026-12-02
- **Details:** [`architecture.md`](../architecture.md)

## Decision

- Cargo workspace with crates `acas-expr`, `acas-session`, `acas-engine`, `acas-symplex`,
  `acas-commands`, `acas-keys`, `acas-render`, `acas-plot`, `acas-app`.
- Dependencies only point downward; only `acas-app` depends on egui; only `acas-symplex` depends on
  symplex.
- Elm-style one-way data flow: the UI renders state and emits actions;
  `update(state, action) -> effects` lives in egui-free crates and is unit-tested.
- symplex is isolated in its own crate partly for **build time** (it is ~425k lines).

## Consequences

- Most logic is testable without a window (TDD-friendly).
- egui upgrades touch only `acas-app`.
- Nine crates is the upper bound; merge `acas-keys` into `acas-commands` or `acas-session` into
  `acas-expr` if the overhead hurts.
