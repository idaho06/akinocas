# ADR 0006 — One command registry drives keys, menus, palette and help

- **Status:** Decided
- **Date:** 2026-12-02

## Decision

- Every user action is a **command** registered in `acas-commands` with metadata:
  stable id (`calculus.diff`), display name, description, key path (default), menu path, argument
  schema (with defaults), applicability predicate (e.g. "needs a selected entry", "selection is an
  equation"), and its effect.
- Key map (`acas-keys`), menu bar, command palette and the which-key popup are all **views** of the
  registry. A feature is added once and appears everywhere.
- Commands are **described as data** (metadata + argument schema are plain serializable structs) so
  that user scripts / plugins can register commands in a later version (owner: "yes, for later
  versions"). The scripting language itself is out of scope for v1.

## Consequences

- No hard-coded key handling in UI code; UI dispatches command ids.
- Key bindings can be overridden in a TOML key map file without code changes.
