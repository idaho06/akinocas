# ADR 0044 — Word input mode, a session precision, and an options tool for MCP

- **Status:** Proposed (Claude, 2026-12-13; confirm before relying on it). Touches the input-syntax
  rules N2, N3 and N4 and the open-behaviour rule of [ADR 0020](0020-derive-behaviour-by-default.md).
- **Date:** 2026-12-13

## Context

*Exploring Derive* P15 starts with `Options Input Word`, then authors `force=mass*acceleration`.
AkinoCAS only has Character mode: a run of letters is split into single-letter names, so
`force` parses as f·o·r·c·e and `solve … vars=["mass"]` fails with a misleading error; only a
subscripted name (`F=m_a*a`) works. `approximate` takes `digits` per call, where Derive has a
session `Options Precision` the book changes and restores repeatedly (chapters 1–2).

## Decision (Proposed)

1. **Input mode** is a session option `input = character | word`, default `character` (Derive's
   default, ADR 0020). In `word`, a maximal run of letters is one name (rule N2 is skipped), `2xy`
   becomes the name `xy` times 2 as in Derive; known function names (`sin`, `sqrt`, …) still win.
   Rules N3, N4 and M1 are otherwise unchanged. The mode is saved in the `.acas` session (see
   [document-model.md](../document-model.md)).
2. **Precision** is a session option, `digits` (default 6 in the GUI as in Derive; the MCP default
   stays 10 and `approximate`'s `digits` argument overrides it for one call).
3. **MCP:** one new tool, `set_option(name, value)` for `input` (`character`/`word`), `digits`
   (integer), `angle` (`rad`/`deg`, see the plan's degree step) and `radix` (ADR 0045), and
   `get_options`. Options are session state, so `undo` and `reset` treat them like entries.
4. **GUI:** the same options appear in `Options` (Input, Precision), which already exists as menu
   names; this ADR only fixes their semantics.

## Consequences

- The parser takes a mode argument; every call site of `parse` passes the session's mode.
- Entries typed before a mode change keep their parsed tree; the typed text is shown as typed.
- Open (owner): whether the `.acas` format records the mode per file or per entry.

## Tests

`acas-expr`: N2 in both modes; `acas-session`: save/open round trip of options;
`acas-mcp`: P15 (`solve force=mass*acceleration` for `mass`) after `set_option(input, word)`.
