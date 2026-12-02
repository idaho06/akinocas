# ADR 0009 — File formats: JSON sessions, TOML preferences and key map

- **Status:** Decided ("No compatibility with Derive is required. Let's use structured standard
  formats instead." — owner). Concrete schema: Proposed.
- **Date:** 2026-12-02

## Decision

| Artifact | Format | Location |
|---|---|---|
| Session (`*.acas`, Proposed extension) | JSON, with `format_version` and migration code for old versions | user-chosen |
| Preferences | TOML | platform config dir (via the `directories` crate) |
| Key map overrides | TOML | platform config dir |
| Export | LaTeX, MathML; plots as SVG/PNG | user-chosen |

- Expressions are stored **as canonical text in our own syntax**, not as a serialized AST, so that
  internal AST refactors do not break files.
- Every session file carries the session settings (input mode, precedence, domain, angle unit).
  `digits` was removed on 2026-12-02: it is an option of the Approximate command (ADR 0019).
- No Derive `.MTH` compatibility.

## Consequences

- One canonical printer + parser pair must round-trip exactly (a property test).
- Schema in [`document-model.md`](../document-model.md).
