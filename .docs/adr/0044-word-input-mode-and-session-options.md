# ADR 0044 — `set_option`/`get_options` for MCP, a session `digits`, and the `deg` unit

- **Status:** Decided (owner confirmed 2026-12-13; drafted by Claude, revised the same day against the code and the Derive checks
  64–65 of [research/derive-reference.md](../research/derive-reference.md) §2j).
  **Amends** [ADR 0019](0019-command-options-not-global-settings.md) and the `digits` sentence of
  [ADR 0009](0009-file-formats.md) for `digits` only, on the owner's decision of 2026-12-13.
- **Amended by [ADR 0065](0065-session-precision-and-radix.md)** (2026-12-17): the precision modes, the tools as built (`settings`/`set_setting`, not `get_options`/`set_option`) and the digits resolution.
- **Date:** 2026-12-13

## Context

*Exploring Derive* P15 starts with `Options Input Word`, then authors `force=mass*acceleration`.
Word input mode, the angle unit, the domain and the precedence of implicit multiplication already are
session settings (`acas-session` `SessionSettings`): they are in the preferences, the Settings menu
and the `.acas` file. What is missing is the MCP side: no tool reads or sets them, so
`solve force=mass*acceleration` fails with a misleading error in an MCP session. `approximate` takes
`digits` per call, where Derive has a session `Options Precision` that the book changes and restores
repeatedly (chapters 1–2). Derive also has the constant `deg` (π/180): `sin(30 deg)` is `1/2`; with
`Angle := Degree` both `sin(30 deg)` and `sin(30)` are `1/2` (check 64), so `deg` does not convert twice.

## Decision (Proposed)

1. **MCP:** two tools, `set_option(name, value)` and `get_options`, covering the session settings that
   exist: `input` (`character`/`word`), `angle` (`rad`/`deg`), `domain` (`real`/`complex`),
   `implicit_mul`, and the new `digits`. Setting an option is an undoable session change (the
   session's own `set_settings` already is one). Trigonometry, Logarithm and Branch stay command
   options (ADR 0019) and are exposed as arguments of the MCP `simplify` tool, not as options.
2. **`digits`** is a session setting, an optional integer: absent means the surface's own default
   (the GUI preference, 6 as in Derive; the MCP, 10), so no existing result changes. It is saved in the
   `.acas` file only when set. An explicit `digits` argument of `approximate` overrides it for one call.
   This amends ADR 0019, whose list names "Approximate: digits" a command option: the argument stays,
   and the session value is the default the argument falls back to.
3. **`deg`** (**amended by [ADR 0047](0047-angle-unit-constants.md)**: also `°` and `rad`, resolved at the engine
   boundary) is a constant that stands for π/180 in radian mode and for 1 in degree mode, so
   `sin(30 deg)` is `1/2` in both. It is recognised in character mode as one name (it is not split into
   `d·e·g`), printed as `°`, and in the engine converted by the angle setting. The exact tree form is
   chosen by the step's spike.
4. **Word mode** is the existing `input_mode`; its semantics (a maximal run of letters is one name, known
   function names win) are unchanged. `set_option(input, word)` followed by
   `solve force=mass*acceleration` for `mass` is the acceptance case.

## Consequences

- `acas-session` gains `digits`; `acas-commands` the two requests; `acas-mcp` the two tools.
- Entries typed before a mode change keep their parsed tree; the typed text is shown as typed.
- Open (owner): whether the `.acas` format records the mode per file (today) or per entry.

## Tests

`acas-session`: the `digits` round trip and its absence from files that never set it; `acas-commands`
and `acas-mcp`: `set_option`/`get_options`, undo of an option, what `reset` does to options;
`acas-expr`/`acas-symplex`: `deg` in both angle modes; `acas-app`: P15 over the real engine.
