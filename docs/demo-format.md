# AkinoCAS — Guided demos and their format

## 1. What a demo is

- A **demo** is a bundled, keyboard-first guided tour. Help ▸ Demos lists the demos compiled into
  the binary; choosing one plays its steps into the **current session**.
- A step enters its `input` as an ordinary authored entry (input text kept, provenance authored,
  the new entry highlighted) and then runs its `action` — an ordinary command — on that entry
  through the shared command path: the same parsing, argument defaults, applicability checks,
  engine jobs, result append, provenance and error presentation as typed input and command forms.
  An `append` step stops after entering its input. A step whose input starts with `"` adds a
  **comment** instead, exactly as the author line takes it, and runs no command.
- The controls are commands like any other: the panel is a choice row of Next, All, Stop —
  Next selected at the start — with underlined mnemonics. `Tab`/`Shift+Tab` move the
  selection, `Enter`/`Space` activate the selected control, and `N`, `A`, `S` select and
  activate their control directly, as `Esc` does for Stop. All hides the explanations and
  pauses at an error; Stop cancels a running engine job through the ordinary cancel path and
  keeps every entry already created — they remain undoable and saveable. Finishing or stopping
  returns to the mode the demo was started from.
- A demo runs in the current session's context: existing entries, definitions and settings apply,
  and there is no snapshot, reset or rollback. Replacing the session (New, Open) ends the demo.
  While a demo is active, the Demos submenu is greyed and a second start is refused.
  What the format cannot represent yet is registered in [demo-gaps.md](demo-gaps.md).

## 2. Embedding

- Demo sources are versioned TOML files in `crates/acas-commands/demos/`, **one file per demo,
  named `<id>.toml`**, embedded with `include_str!` in the command layer's catalog module
  (`crates/acas-commands/src/demo.rs`). The compiled application reads no demo files at runtime
  and needs no demo assets in the installer or AppImage. The shipped catalog is `algebra`,
  `arithmetic`, `calculus`, `comments`, `functions`, `matrix` and `trigonometry`.
- Every file in the directory must be embedded, and the demo's `id` equals its file name; a test
  (`crates/acas-commands/tests/demo_catalog.rs`) compares the directory with the catalog.
- `cargo package` picks the embedded sources up automatically; no include list to maintain.

## 3. The format

```toml
[demo]
format = 1                  # the only version the decoder reads
id = "algebra"              # stable, unique across the catalog, nonempty; the file name
title = "Algebra"           # nonempty; shown in the Demos submenu and the playback panel
description = "…"           # nonempty; one line describing the demo's topic

[[demo.steps]]
input = "2*x + 3*x"         # required, nonempty: the AkinoCAS input text
action = "algebra.simplify" # optional: "append", a math command id, or absent = algebra.simplify
explanation = "…"           # required, nonempty: shown in manual mode, hidden during All
expected = "5*x"            # optional: the expected result, as canonical text
expected_error = false      # optional: the step demonstrates an error

[demo.steps.args]           # optional: explicit command arguments
trig = "Expand"
```

- **Comment steps:** an `input` that starts with `"` (after any whitespace) is a comment, written
  as in the author line: `input = '"# ->Title<-'` (a TOML literal string needs no escaping). A
  comment step takes no `action`, `args`, `expected` or `expected_error`; the explanation is
  still required. A link `#n` in it is stored as a link to the entry at that position **when the
  step runs**, so a link to an entry the demo made assumes a clean session; in a session that
  already holds entries the numbers shift, and a link to a missing entry stops the step with the
  ordinary error.
- **Languages:** a demo plays in the window's language: its title, description, explanations and
  comment lines are translated (`locales/<lang>/demos.ftl` in `acas-i18n`, keyed by the English),
  and a translated comment keeps the links of the English one.
- `action`: `"append"` enters the input and runs nothing; any other value must be the id of a
  **math** command (Rewrite or Build) in the registry — App commands are rejected. Absent means
  `algebra.simplify`.
- `args`: a table of explicit arguments. Names are checked against the command's argument specs,
  and values against their kinds: a choice takes one of its labels, an integer its range, a
  variable field a name, an expression field a parseable expression. The command's defaults fill
  whatever is left out. `Bindings` arguments (Substitute) are not supported in demos.
- `expected` and `expected_error` are mutually exclusive. `expected_error` marks a step that
  demonstrates an error and excuses an `input` that does not parse; the ordinary error is shown
  and playback waits (All pauses there too).

## 4. Validation

The catalog is decoded and validated when a demo starts, and in tests: the format version,
unique nonempty ids, nonempty title, description and steps, known actions, argument names and
kinds, `expected` parseable as canonical text. Every `input` must parse in the **default parse
context** — except a step that declares `expected_error`, and a comment step, which must be a
non-empty comment (a link past the end is accepted: it resolves at playback). Trailing-`=` guess inputs are rejected.

Playback parses each `input` in the **current session's** parse context, so a demo assumes the
default input settings; with different session settings a step can fail to parse and pauses with
the ordinary parse error.

## 5. Testing a demo

- `crates/acas-commands/tests/demo_catalog.rs` covers decoding, defaults and every validation
  rule, and that every `demos/*.toml` file is embedded.
- `crates/acas-app/tests/demo_catalog.rs` runs every shipped step in a clean default session
  through the playback controller with the real engine: a command step must declare `expected`
  and match it as canonical text — a rational comes only from the engine, so its quotient text
  is the comparison form — an expected-error step must error, a comment step must add exactly one comment that types
  back as its input, and any unexpected error fails the test (a link that does not resolve is
  one). A preservation case checks that a demo appends to a session that already holds
  entries and settings.
- Ship a demo only when both test files pass.
