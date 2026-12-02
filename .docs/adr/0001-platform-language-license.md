# ADR 0001 — Platform, language, license and audience

- **Status:** Decided
- **Date:** 2026-12-02

## Context

AkinoCAS is a solo, open-source project inspired by the MS-DOS computer algebra system Derive (1990s).
The owner works with a Claude Pro subscription and a Mistral Vibe subscription and has no timeline.

## Decision

- Language: **Rust** (edition 2024), toolchain pinned with `rust-toolchain.toml`.
- Targets: **Linux and Windows** desktops (native, not web).
- GUI: **egui / eframe**.
- License: **GPL-3.0-or-later**. GPL-3 was explicitly accepted ("I don't plan to make this a
  commercial product"). Every dependency must be GPL-3 compatible; `cargo deny` checks this.
- Primary audience for v1: **mathematicians and math students**, exact symbolic work.
  Data-science features (CSV, statistics, multi-letter-variable-heavy workflows) are secondary and
  later.

## Consequences

- Source-available engines (Symbolica) are excluded.
- Windows support favors pure-Rust dependencies (no GMP/MPFR/C++ toolchains).
- `just ci` must pass on both Linux and Windows (local, no hosted CI: ADR 0015).

## Note on the license choice

GPL-3.0-**or-later** vs **-only** was not discussed explicitly; "-or-later" is the common default
(**Proposed**, confirm).
