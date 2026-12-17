# AkinoCAS — Document model and session file

> Decisions: ADR 0007 (entries, snapshots, undo), ADR 0009 (formats). Schema details are **Proposed**.

## 1. Concepts

- **Session**: the open document. Settings + an ordered list of entries + undo history (history is not
  saved).
- **Entry**: one line of the algebra window, displayed as `#n` where `n` is its **current position** (Decided, ADR 0021)
  (1-based). Each entry also has a **stable id** (`EntryId`, monotonically increasing `u64`) used for
  provenance and selection; ids never change when entries are inserted or deleted.
- **Entry kinds:** `expression`, `equation` (top-level relation), `definition` (`:=`), `comment`
  (free text; P).
- **Provenance**: how an entry was produced: `authored` (typed) or `command` with the command id, the
  input entry ids, the selection path, the command arguments and a copy of the session settings used.

## 2. Semantics

1. **Snapshots (D).** An entry's expression never changes by itself. Re-evaluate (command
   `entry.reevaluate`, P) re-runs the recorded command on the recorded inputs **as they are now** and
   **appends** the result (Decided, ADR 0021; Derive never replaced entries).
2. **Definitions environment (P).** The environment used for an evaluation = all `definition` entries
   currently in the session; if a name is defined twice, the **later entry** (higher position) wins.
   Deleting a definition entry removes the definition. Definitions are applied when a command
   evaluates (they are substituted/expanded by the engine adapter), not when typing.
3. **Applying a command to a selection (Decided, ADR 0021).** With entry `#k` and selection path
   `p`, the result depends on the command's kind, as in Derive (checked by hand,
   research/derive-reference.md §2a):
   - **rewriting commands** (Simplify, Expand, Factor, Approximate): the result entry is `#k` with
     the subtree at `p` replaced; the rest is untouched and the replaced part stays **nested**
     (`2 + 3 + (x + 1)`), so the entry is not in parser normal form. The session file keeps the
     nesting: the canonical text has the parentheses, and the canonical parser keeps a
     parenthesised same-head group (input-syntax C7, ADR 0023);
   - **building commands** (Calculus, Solve): the result is built from the subexpression at `p`
     alone (`d/da (a + b)^2`).

   The new entry records `selection: p`; the status line shows the source primed (`Simplify(#18')`).
4. **Guess and check (ADR 0018).** An `expr =` input is stored as an `equation` entry whose right
   side was filled in by Simplify; its provenance is `command` `algebra.simplify` with
   `args: { "side": "rhs" }` (P). Check (`algebra.check`) appends an `expression` entry holding the
   verdict (`true`, `false`, or `unknown`) and never changes the checked entry. Equation arithmetic
   (`#3 - 3`) produces an ordinary `equation` entry with `authored` provenance; the input text keeps
   the `#3`.
5. **Entry references (P).** `#n` in typed input is replaced by a copy of that entry's expression at
   parse time.
6. **Undo/redo (D).** Every state-changing operation (append, insert, delete, edit, move, settings
   change, load) is undoable. Proposed implementation: snapshot-based — the entry list is stored as
   `Arc<[Arc<Entry>]>`-style shared structure, so a snapshot per operation is cheap; the stack is
   capped (e.g. 500 steps).

## 3. Session settings

| Setting | Values | Default | Label |
|---|---|---|---|
| `input_mode` | `character` / `word` | `character` | D |
| `implicit_mul` | `normal` / `tight` | `normal` | D |
| `domain` | `real` / `complex` (the variables' domain; results may still be complex, as in Derive) | `real` | D |
| `angle_unit` | `radian` / `degree` | `radian` | P |
| `assumptions` | per-variable declarations, e.g. `x > 0`, `n integer` | none | P (maps to symplex assumptions; U) |

Preferences (TOML) hold the defaults for new sessions; the session file holds the session's own
values.

Transformation choices (approximation digits, factor level, trig direction, branch) are **not**
session settings: they are options of each command, with defaults from the preferences, and are
recorded in the result's `provenance.args` (ADR 0019). Derive recorded setting changes as entries in
the worksheet instead (`Precision := Approximate`); this was rejected because the settings were
sticky and easy to forget.

## 4. Session file (`*.acas`, JSON) — Proposed schema, version 1

```json
{
  "format": "akinocas-session",
  "format_version": 1,
  "app_version": "0.1.0",
  "settings": {
    "input_mode": "character",
    "implicit_mul": "normal",
    "domain": "real",
    "angle_unit": "radian",
    "assumptions": []
  },
  "entries": [
    { "id": 1, "kind": "definition", "text": "f(x) := x^2*sin(x)",
      "input": "f(x):=x^2sin(x)",
      "provenance": { "type": "authored" } },
    { "id": 2, "kind": "expression", "text": "diff(f(x), x, 1)",
      "provenance": { "type": "command", "command": "calculus.diff",
                      "inputs": [1], "selection": null,
                      "args": { "var": "x", "order": 1 } } },
    { "id": 3, "kind": "expression", "text": "2*x*sin(x) + x^2*cos(x)",
      "provenance": { "type": "command", "command": "algebra.simplify",
                      "inputs": [2], "selection": [] } }
  ],
  "plots": [
    { "curves": [ { "expr": "2*x*sin(x) + x^2*cos(x)", "source": 3 } ],
      "view": { "x": [-10, 10], "y": [-10, 10], "lock_aspect": false, "grid": true },
      "pane": "beside" }
  ]
}
```

Rules:

- `plots` (ADR 0028 §2, §8–9): one plot in v1; each curve keeps a copy of its expression in
  canonical text, the source entry id (for the legend) and, for a parametric curve, `"range"`. The
  curve kind is classified again on load. The field is written only when the plot is not the
  default, so the format stays at version 1. The plot may also carry `"last_pane"`
  (`"beside"`/`"under"`), where the plot pane was last shown (ADR 0037): it is left out when
  `"beside"` and missing in older files, both read as `"beside"`.
- `text` is the **canonical form** ([`input-syntax.md`](input-syntax.md) §8). `input` is optional.
- Round trip (ADR 0023): an entry in normal form, or with nested groups, reloads exactly. An
  engine-only node reloads as its canonical text reads (C6: `Rational(3/4)` as `3/4`), so save →
  load → save gives the same file.
- Unknown fields are ignored when reading (forward tolerance); `format_version` higher than supported →
  refuse with a clear message.
- Migrations: `fn migrate(value: serde_json::Value, from: u32) -> Result<Value>` chain, each version
  step tested with a fixture file in `crates/acas-session/tests/fixtures/`.
- Writing is atomic (write to temp file, then rename).
- **Loading checks two limits (ADR 0030 §3, §5–6):**
  - An entry id, provenance input or curve source above 2^53 refuses the file, so the id counter
    cannot overflow.
  - The lexer's caps hold for every text: a power of ten past ±100000, or a name longer than 255
    characters, refuses the file.
- **A plot view that cannot be drawn is reset.** That means a bound not finite, `min ≥ max`, or a
  span below float spacing. The file opens with the default view and says
  `Opened <name> (plot view reset)`.

## 5. Preferences (`preferences.toml`) — Decided keys (ADR 0029 §9)

```toml
[session_defaults]
input_mode = "character"
implicit_mul = "normal"
domain = "real"
angle_unit = "radian"

[command_defaults]      # ADR 0019: defaults of command options, not session settings
approximate_digits = 6      # Derive's default (ADR 0021)

[appearance]
math_font = "STIX Two Math"  # one of the bundled MATH fonts (ADR 0016)
math_size = 22

[engine]
time_limit_seconds = 30
evaluation_order = "whole"   # or "innermost_first" (ADR 0041)

[plot]
simplify_first = false       # ADR 0028 §1
```

- The preferences form writes the file, and the comments in it are lost. A malformed file, or an
  unknown value, gives the default for that key, with a message.
- `theme` comes with P9.2.
- Recent files are kept in their own file, `recent.toml`, in the same config directory: at most
  10, newest first (ADR 0029 §8).

## 6. Key map overrides (`keymap.toml`) — Proposed

```toml
# Command id = key sequence (space separated chords). Empty string unbinds.
"algebra.simplify" = "S"
"calculus.diff"    = "C D"
"session.save"     = "Ctrl+S"
```

Merged over the built-in defaults; conflicts are reported in the UI at startup.
