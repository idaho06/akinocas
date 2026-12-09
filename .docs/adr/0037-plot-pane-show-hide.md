# ADR 0037 — show/hide the plot pane on F6, location switch separate

- **Status:** Decided (owner, 2026-12-09, approving the plan in session: `F6` as the key, "Plot
  pane location" as the menu label, Home+Select+Plot modes, the last visible place remembered
  and persisted).
- **Date:** 2026-12-09

## Context

ADR 0028 §3 made View ▸ Show/hide plot pane cycle the pane Hidden → Beside → Under → Hidden, so
closing a pane opened with `P` took two menu runs. The owner wants an easy close: one key or one
menu item hides the pane and brings it back where it was.

## Decision

1. `view.plot_pane` (View ▸ **Show/hide plot pane**, default key **`F6`**) is a pure toggle:
   Hidden ↔ the place the pane was last visible at, Beside at first. It runs in Home, Select and
   Plot. Hiding while in Plot mode leaves Plot (back to Home) — there is no pane to plot on;
   showing the pane does not change the mode.
2. `view.plot_pane_location` (View ▸ **Plot pane location**, no key) switches a shown pane
   Beside ↔ Under; from Hidden it shows Beside. It never hides the pane. Same modes as (1).
3. The key is `F6`, not `Shift+P`: in `acas-keys` a Shift on a letter is the plain chord class
   (`chord.rs`), so `Shift+P` is the same chord as `P` (`plot.add`). F-keys are the window-chrome
   keys already (F1 help, F10 menu/zoom) and `F6` is free in both Home and Plot.
4. The last visible place is remembered in `Session::last_pane` (never Hidden, default Beside),
   saved but not undone like `pane`, and persisted as an optional `last_pane` field of the plot
   in the session file — left out when Beside and missing in older files, both read as Beside, so
   the format stays at version 1 and old files load and save unchanged. `P` (`plot.add`) reopens
   the pane at the last visible place too.
5. The help pages are built from the registry and the key map (`acas-keys/src/help.rs`), so `F6`
   shows next to "Show/hide plot pane" in the key reference, in the Home/Select/Plot context
   help and next to the menu item — no separate help wiring.

## Consequences

- `acas-commands`: `view.plot_pane` gains `F6`; new `view.plot_pane_location`; `cycle_pane`
  becomes `toggle_pane` + `switch_pane_location`; the View menu lists both items.
- `acas-session`: the `last_pane` field with `last_pane()`/`set_last_pane()`; `set_pane` remembers
  a visible place; `replace_all` carries it; `file.rs` reads/writes the optional `last_pane`.
- `plot.add` opens the pane at `last_pane` instead of always Beside.

## Tests

`acas-commands/tests/{registry,menus,mode_gating,update_plot}.rs` (the F6 binding, the new
command, the toggle/location/last-place behavior), `acas-session/tests/{plot,io}.rs` (the
`last_pane` model, the file round-trip, old files without the field, the golden plot file
byte-for-byte unchanged), `acas-keys/tests/keymap.rs` (F6 looks up in Home and Plot),
`acas-app/tests/{help,plot,plot_scenarios}.rs` (F6 on the Home and Plot key pages, F6
hides/shows the pane in the app, the location command moves it). Commits: `1526ca8` (tests),
`22b86f7` (feat).
