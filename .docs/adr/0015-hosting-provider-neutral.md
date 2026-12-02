# ADR 0015 — Hosting on GitHub, provider-neutral (no GitHub CI or features)

- **Status:** Decided (owner, 2026-12-02)
- **Date:** 2026-12-02

## Context

The plan had an optional step P0.4 adding GitHub Actions CI (Linux + Windows), and ADR 0001 said
"CI must build and test on both Linux and Windows".

## Decision

- The repository is published on GitHub under the owner's account (`idaho06`), as a **plain git
  remote**.
- **No provider-specific features:** no GitHub Actions or other hosted CI runners, no
  `.github/` directory, no reliance on GitHub issues/PRs/releases as part of the workflow. The owner
  must be able to move to another git provider without losing anything.
- **CI is local:** `just ci` (fmt check, clippy, tests, cargo-deny) is the check, run on the dev
  machine (Linux) before pushing. Windows is checked by building and testing on a Windows machine
  when available (see spike S4).

## Consequences

- Plan step P0.4 is dropped.
- ADR 0001's "CI must build and test on Linux and Windows" becomes "`just ci` must pass on Linux and
  Windows"; nothing enforces it automatically, so Windows regressions surface only on manual checks.
- Everything a CI system would run stays in the `justfile`, so adding a provider-neutral runner later
  (any provider, or a self-hosted one) is a thin wrapper around `just ci`.
