# AkinoCAS — Document model and session file

## 1. Concepts

- **Session**: the open document. Settings + an ordered list of entries + undo history (history is not
  saved).
- **Entry**: one line of the algebra window, displayed as `#n` where `n` is its **current position**
  (1-based). Each entry also has a **stable id** (`EntryId`, monotonically increasing `u64`) used for
  provenance and selection; ids never change when entries are inserted or deleted.
- **Entry kinds:** `expression`, `equation` (top-level relation), `definition` (`:=`), `comment`
  (text with a small markup, see [`input-syntax.md`](input-syntax.md) §10).
- **Provenance**: how an entry was produced: `authored` (typed) or `command` with the command id, the
  input entry ids, the selection path, the command arguments and a copy of the session settings used.

## 2. Semantics

1. **Snapshots.** An entry's expression never changes by itself. Re-evaluate (command
   `entry.reevaluate`) re-runs the recorded command on the recorded inputs **as they are now** and
   **appends** the result.
2. **Definitions environment.** The environment used for a command on entry `#k` = the `definition`
   entries and the declarations **above** `#k`; if a name is defined or declared twice, the
   **nearest** one above wins. Moving an entry below a definition makes the next command on it use
   that definition; results already in the session do not change. What acts with no source entry —
   a trailing `=` on the author line and every MCP call — uses the whole session, so the **last**
   definition or declaration of a name wins. Deleting the entry removes the definition. Definitions
   are applied when a command evaluates (they are substituted/expanded by the engine adapter), not
   when typing; a name is known to the parser wherever its definition stands.
3. **Applying a command to a selection.** With entry `#k` and selection path
   `p`, the result depends on the command's kind:
   - **rewriting commands** (Simplify, Expand, Factor, Approximate): the result entry is `#k` with
     the subtree at `p` replaced; the rest is untouched and the replaced part stays **nested**
     (`2 + 3 + (x + 1)`), so the entry is not in parser normal form. The session file keeps the
     nesting: the canonical text has the parentheses, and the canonical parser keeps a
     parenthesised same-head group (input-syntax C7);
   - **building commands** (Calculus, Solve): the result is built from the subexpression at `p`
     alone (`d/da (a + b)^2`).

   The new entry records `selection: p`; the status line shows the source primed (`Simplify(#18')`).
4. **Guess and check.** An `expr =` input is stored as an `equation` entry whose right
   side was filled in by Simplify; its provenance is `command` `algebra.simplify` with
   `args: { "side": "rhs" }`. Check (`algebra.check`) appends an `expression` entry holding the
   verdict (`true`, `false`, or `unknown`) and never changes the checked entry. Equation arithmetic
   (`#3 - 3`) produces an ordinary `equation` entry with `authored` provenance; the input text keeps
   the `#3`.
5. **Entry references.** `#n` in typed input is replaced by a copy of that entry's expression at
   parse time.
6. **Undo/redo.** Every state-changing operation (append, insert, delete, edit, move, settings
   change, load) is undoable. The implementation is snapshot-based: the entry list is stored as
   `Arc<[Arc<Entry>]>`-style shared structure, so a snapshot per operation is cheap; the stack is
   capped (e.g. 500 steps).

## 3. Session settings

| Setting | Values | Default |
|---|---|---|
| `input_mode` | `character` / `word` | `character` |
| `implicit_mul` | `normal` / `tight` | `normal` |
| `domain` | `real` / `complex` (the variables' domain; results may still be complex) | `real` |
| `angle_unit` | `radian` / `degree` | `radian` |
| `assumptions` | per-variable declarations, e.g. `x > 0`, `n integer`; a declaration entry of the same name replaces them for the entries below it | none |

Preferences (TOML) hold the defaults for new sessions; the session file holds the session's own
values.

Transformation choices (approximation digits, factor level, trig direction, branch) are **not**
session settings: they are options of each command, with defaults from the preferences, and are
recorded in the result's `provenance.args`.

## 4. Session file (`*.acas`, JSON) — schema, version 1

```json
{
  "format": "akinocas-session",
  "format_version": 1,
  "app_version": "1.0.0",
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

- `plots`: one plot in v1; each curve keeps a copy of its expression in
  canonical text, the source entry id (for the legend) and, for a parametric curve, `"range"`. A
  curve plotted from variables with a declared range has `"domain"`, a list of relations in canonical
  text (`["x > 0", "x <= 3"]`), and is drawn only where all of them hold; an older AkinoCAS ignores
  the field and draws the whole curve. The
  curve kind is classified again on load. The field is written only when the plot is not the
  default, so the format stays at version 1. The plot may also carry `"last_pane"`
  (`"beside"`/`"under"`), where the plot pane was last shown: it is left out when
  `"beside"` and missing in older files, both read as `"beside"`.
- A `comment` entry's `text` is its markup as stored (§10 of the input syntax). A link to
  another entry is stored as that entry's id, `#{12}`, so it survives moves and deletions; a
  literal `#{` is stored as `\#{`. A link whose entry is no longer in the file is shown as `#?`.
  Older text without `#{…}` reads as plain text, so `format_version` stays 1.
- `text` is the **canonical form** ([`input-syntax.md`](input-syntax.md) §8). `input` is optional.
- Round trip: an entry in normal form, or with nested groups, reloads exactly. An
  engine-only node reloads as its canonical text reads (C6: `Rational(3/4)` as `3/4`), so save →
  load → save gives the same file.
- Unknown fields are ignored when reading (forward tolerance); `format_version` higher than supported →
  refuse with a clear message.
- Migrations: `fn migrate(value: serde_json::Value, from: u32) -> Result<Value>` chain, each version
  step tested with a fixture file in `crates/acas-session/tests/fixtures/`.
- Writing is atomic (write to temp file, then rename).
- **Loading checks two limits:**
  - An entry id, provenance input or curve source above 2^53 refuses the file, so the id counter
    cannot overflow.
  - The lexer's caps hold for every text: a power of ten past ±100000, or a name longer than 255
    characters, makes the text one that cannot be read (below).
- **A plot view that cannot be drawn is reset.** That means a bound not finite, `min ≥ max`, or a
  span below float spacing. The file opens with the default view and says
  `Opened <name> (plot view reset)`.
- **Parts that cannot be read.** Three parts of a file can be unreadable on their own: an entry's
  text, a command option (an expression among the arguments in its provenance), and a curve of the
  plot (an expression that does not parse, or a discrete count outside 2 to 10000). This happens to
  a file edited by hand, or when a later version reserves a name that the session defines. Open
  then lists what failed and asks once for the whole file:

  | Unreadable part | Keep as comments | Ignore |
  |---|---|---|
  | An entry's text | a comment in the entry's place, with its id and the text | the entry is left out |
  | A command option | the entry stays, as if typed | the same |
  | A curve | the curve is left out | the same |

  The comment reads `Unreadable (this name is reserved): trace(v) := v^2`. Cancel leaves the open
  session as it is. After the other two answers the session is unsaved, and the file changes only
  when it is saved. Those two are refused if the open session has changed while the question was
  open, for example through an MCP edit, and the file has to be opened again. MCP `open` and
  `akinocas --mcp FILE.acas`, with or without a window, refuse such a file.
- **Anything else refuses the file:** text that is not JSON, another `format`, a newer
  `format_version`, a missing field or one of the wrong type, a setting out of range, a repeated
  id, or an id above the limit.

## 5. Preferences (`preferences.toml`)

```toml
[session_defaults]
input_mode = "character"
implicit_mul = "normal"
domain = "real"
angle_unit = "radian"

[command_defaults]      # defaults of command options, not session settings
approximate_digits = 6
copy_format = "latex"        # Copy entry's format: or "mathml", "text", "libreoffice"

[appearance]
math_font = "STIX Two Math"  # one of the bundled MATH fonts
math_size = 22
language = "auto"            # or "en-US", "es-ES"

[engine]
time_limit_seconds = 30
evaluation_order = "innermost_first"   # or "whole"

[plot]
simplify_first = false
```

- The preferences form writes the file, and the comments in it are lost. A malformed file, or an
  unknown value, gives the default for that key, with a message.
- `language` is the interface's language. `"auto"` follows the system locale: Spanish for any `es`
  locale, English otherwise.
- Recent files are kept in their own file, `recent.toml`, in the same config directory: at most
  10, newest first.

## 6. Key map overrides (`keymap.toml`)

```toml
# Command id = key sequence (space separated chords). Empty string unbinds.
"algebra.simplify" = "S"
"calculus.diff"    = "C D"
"session.save"     = "Ctrl+S"
```

Merged over the built-in defaults; conflicts are reported in the UI at startup.
