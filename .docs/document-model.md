# AkinoCAS — Document model and session file

> Decisions: ADR 0007 (entries, snapshots, undo), ADR 0009 (formats). Schema details are **Proposed**.

## 1. Concepts

- **Session**: the open document. Settings + an ordered list of entries + undo history (history is not
  saved).
- **Entry**: one line of the algebra window, displayed as `#n` where `n` is its **current position**
  (1-based). Each entry also has a **stable id** (`EntryId`, monotonically increasing `u64`) used for
  provenance and selection; ids never change when entries are inserted or deleted.
- **Entry kinds:** `expression`, `equation` (top-level relation), `definition` (`:=`), `comment`
  (free text; P).
- **Provenance**: how an entry was produced: `authored` (typed) or `command` with the command id, the
  input entry ids, the selection path, the command arguments and a copy of the session settings used.

## 2. Semantics

1. **Snapshots (D).** An entry's expression never changes by itself. Re-evaluate (command
   `entry.reevaluate`, P) re-runs the recorded command on the recorded inputs **as they are now** and
   appends (P) or replaces (open) the result.
2. **Definitions environment (P).** The environment used for an evaluation = all `definition` entries
   currently in the session; if a name is defined twice, the **later entry** (higher position) wins.
   Deleting a definition entry removes the definition. Definitions are applied when a command
   evaluates (they are substituted/expanded by the engine adapter), not when typing.
3. **Applying a command to a selection (P; open question in README).** With entry `#k` and
   selection path `p`:
   the command transforms the subexpression at `p`; the result entry is `#k` with that subtree
   replaced (Derive-like). The new entry records `selection: p`.
   (P: a command option to output only the transformed subexpression instead.)
   Derive behaved exactly this way: "a copy of the whole expression in which only the highlighted
   portion is" transformed (Derive manual §4.2; research/derive-reference.md §2).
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
    { "id": 1, "curves": [ { "type": "explicit", "entry": 3, "var": "x" } ],
      "view": { "x": [-10, 10], "y": [-10, 10], "lock_aspect": false } }
  ]
}
```

Rules:

- `text` is the **canonical form** ([`input-syntax.md`](input-syntax.md) §8). `input` is optional.
- Unknown fields are ignored when reading (forward tolerance); `format_version` higher than supported →
  refuse with a clear message.
- Migrations: `fn migrate(value: serde_json::Value, from: u32) -> Result<Value>` chain, each version
  step tested with a fixture file in `crates/acas-session/tests/fixtures/`.
- Writing is atomic (write to temp file, then rename).

## 5. Preferences (`preferences.toml`) — Proposed

```toml
[session_defaults]
input_mode = "character"
implicit_mul = "normal"
domain = "real"
angle_unit = "radian"

[command_defaults]      # ADR 0019: defaults of command options, not session settings
approximate_digits = 10
factor_level = "rational"   # rational | radical | complex (P; engine Unverified)

[appearance]
math_font = "Latin Modern Math"
math_size = 20
theme = "dark"          # dark | light | system

[engine]
time_limit_seconds = 30

[files]
recent = []
```

## 6. Key map overrides (`keymap.toml`) — Proposed

```toml
# Command id = key sequence (space separated chords). Empty string unbinds.
"algebra.simplify" = "S"
"calculus.diff"    = "C D"
"session.save"     = "Ctrl+S"
```

Merged over the built-in defaults; conflicts are reported in the UI at startup.
