# ADR 0029 — Phase 8 mini-gate: persistence UX and preferences

- **Status:** Decided (owner, 2026-12-07). Items 1–5 come from the owner's answers at the
  mini-gate. Items 6–16 are Claude's proposals, accepted with the plan; each is confirmed again in
  its step's test commit. The step details in implementation-plan Phase 8 are Proposed.
- **Date:** 2026-12-07
- **Amends:**
  - [interaction.md](../interaction.md) §4 (Edit menu items; Declare variable moves to Phase 9);
  - [document-model.md](../document-model.md) §5 (the preference keys; recent files in their own
    file);
  - [ADR 0027](0027-phase-6-app-ux.md) §17 (Declare variable is no longer tied to P8.2).
- **Background:** [ADR 0009](0009-file-formats.md), [ADR 0019](0019-command-options-not-global-settings.md),
  [ADR 0020](0020-derive-behaviour-by-default.md), [ADR 0026](0026-phase-5-commands-and-keys.md),
  [ADR 0028](0028-phase-7-plotting.md) §1.

## Context

Phase 8 makes the session a file on disk, adds preferences, LaTeX and plot export, and the rest of
the clipboard. Phase 8 ends at milestone M2, when v1 is feature-complete.

The code before Phase 8:

- `acas-session` converts a session to and from JSON text, but nothing writes or reads files.
- The file, export and preference commands are registered but greyed.
- `app.quit` closes the app at once, and the window's close button is not intercepted.
- There is no current file path and no dirty flag.
- The time limit, the Approximate digits, the plot's simplify-first flag and the math font and
  size are constants. `KeyMap::merge` exists, but nothing reads `keymap.toml`.

## Decision

1. **A native file dialog** (the `rfd` crate) chooses the file for Open, Save as and the exports.
   Derive typed a file name into a prompt. A native dialog can still be used from the keyboard.
2. **File ▸ Export LaTeX… writes the whole session** as a compilable document (`article` and
   `amsmath`). Edit ▸ Copy as LaTeX still copies one entry or selection.
3. **Unsaved changes are protected.** Before New, Open, Open recent, Quit or the window's close
   button drops a dirty session, a form asks **Save / Discard / Cancel**, and Enter saves. The
   wording follows Derive where the P8.0 check shows it.
4. **The clipboard gains four commands:**
   - Edit ▸ Copy as MathML;
   - Edit ▸ Copy session as text;
   - Edit ▸ Copy plot as image;
   - tests that pin how a paste into the author line and the form fields behaves.
5. **Declare variable moves to Phase 9** (P9.8; corrected from P9.7 at the Phase 9 mini-gate). `session.declare` stays greyed.
6. **The dirty flag is a revision counter (P).**
   - `Session::revision()` goes up on every recorded change: undo, redo, the plot view and the
     pane's place.
   - The session is dirty when the revision differs from the one last saved or opened. Undoing
     back to the saved state still counts as dirty.
   - Undoing an Open brings back the old entries. The path stays that of the opened file, and the
     session counts as dirty.
7. **The window title** is `AkinoCAS — name.acas`, with a `*` added when the session is dirty (P).
8. **Recent files (P).**
   - The list holds at most 10 entries, newest first, in `recent.toml` in the config directory.
     It is not kept in `preferences.toml`, because the app rewrites it and the user edits
     `preferences.toml`.
   - Opening a file from the list that no longer exists removes it from the list and shows a
     message.
9. **`preferences.toml` (P)** is written by the preferences form, and the comments in it are lost.
   It holds these keys:
   - `[session_defaults]`: `input_mode`, `implicit_mul`, `domain`, `angle_unit`;
   - `[command_defaults]`: `approximate_digits = 6`;
   - `[appearance]`: `math_font = "STIX Two Math"` (one of the three bundled MATH fonts) and
     `math_size = 22`;
   - `[engine]`: `time_limit_seconds = 30`;
   - `[plot]`: `simplify_first = false` (ADR 0028 §1).

   There is no `theme` key until P9.2. A malformed file, an unknown key value or an unknown font
   gives the defaults for that value, with a message in the message line.
10. **A preference sets a form's default (P).** The registry keeps Derive's defaults. When a form
    opens, it takes its defaults from `AppState`'s preferences. A changed preference never
    changes existing entries (ADR 0019 §4).
11. **No New, Open or Quit while an engine job runs (P).** They are refused as a second job is
    (ADR 0027): `Busy — Esc cancels`.
12. **`keymap.toml` is read from the config directory at start-up** (ADR 0026). Any conflicts go
    to the message line.
13. **SVG export is pure (P).** `acas-plot` writes the SVG from sampled polylines, the view, the
    grid and 1-2-5 ticks, at the pane's size.
14. **PNG export and Copy plot as image share one raster path (P).** Both take a screenshot of the
    plot pane, crop it to the pane and encode it as PNG, so the picture matches the screen. The
    P8.1b spike checks this route, and falls back to rasterising the SVG model with `tiny-skia`
    if it fails.
15. **Effects stay data (P).** `update()` asks for a file to be chosen, written or read, and
    parses the JSON itself. The runtime answers with actions. The file chooser and the config
    directory can be injected, so no test opens a dialog or touches the real config directory.
16. **Atomic writes (document-model §4).** Every file the app writes goes to a temporary file in
    the same directory, which is then renamed over the target. This covers sessions, exports,
    preferences and the recent list.

## Amendments

- **2026-12-07 (owner's P8.1d and P8.2c live checks):**
  - `←`/`→` step through the options of a choice field, and each option's letter is
    underlined (P8.1e).
  - A click on a form's text field makes it the focused field (P8.2d).
  - **File ▸ Reset preferences** (`app.reset_preferences`, also in the palette) asks Reset /
    Cancel, then applies and saves the defaults (P8.2d; the owner chose a command over a key in
    the form).
  - There is no `SetTitle` effect: the app reads `AppState::title()` every frame and sends the
    title when it changes.
  - A paste of several lines into the author line or a form field becomes one line, each line
    break character a space. egui's single-line text edit already does this, so P8.5 only pins
    it in tests (`tests/paste.rs`).

## Consequences

- `acas-session` gains:
  - `write_atomic`, `Session::save_to` and `load_from`;
  - `FileError::Io`;
  - `Session::revision()`.
- `acas-commands` gains:
  - the file commands and the unsaved-changes form;
  - the file effects and actions;
  - `Preferences` (with `toml`);
  - `export::latex_document`;
  - the clipboard commands.

  The Phase 8 ids leave `LATER_PHASES`.
- `acas-plot` gains `svg::render`.
- `acas-app` gains:
  - the `FileChooser` (rfd on its own thread) and the config directory (`directories`);
  - the preferences, key map and recent-file loading;
  - the close-button interception;
  - the window title;
  - plot export and image copy.
- After Phase 8, `LATER_PHASES` holds only Phase 9 ids: `view.theme`, `session.declare` and
  `help.*`.
