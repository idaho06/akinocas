# AkinoCAS — Interaction design

> Principles are **Decided** (ADR 0005). The key map (§3), the plot keys and the defaults (§7) were
> **Decided** at gate G0 (ADR 0021); the menu structure (§4) and the form rules (§5) at the Phase 6
> mini-gate (ADR 0027). Derive facts are checked in
> [research/derive-reference.md](research/derive-reference.md).

## 1. Screen layout (Proposed, v1)

```
┌ Menu bar: File  Edit  View  Algebra  Calculus  Matrix  Plot  Session  Help ───────────┐
│ ┌ Algebra window ──────────────────────────┐ ┌ Plot window (optional) ─────────────┐ │
│ │ #1  f(x) := x² sin x                       │ │                                     │ │
│ │ #2  d/dx f(x)                              │ │        (2D plot, crosshair)         │ │
│ │ #3  2x sin x + x² cos x   ◀ highlighted   │ │                                     │ │
│ │          ▔▔▔▔▔▔▔ selected subexpression    │ │                                     │ │
│ └───────────────────────────────────────────┘ └─────────────────────────────────────┘ │
│ Author: x^2/(1+x)▌                     preview:  x²/(1+x) (typeset)                  │
│ Status: HOME · char mode · normal · real · rad      which-key: S simplify  E expand … │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

- v1 uses plain egui panels (algebra left/center, optional plot pane right or bottom). Docking via
  `egui_dock`/`egui_tiles` later (they require egui 0.37 as of 2026-12-02; see research).
- On a bare start (no session file on the command line) the algebra window shows the welcome
  screen — name, version, copyright, repository, license, libraries, dedication — until the
  first user action (ADR 0036); opening a file shows the entries instead.
- The status bar always shows the current mode and the parse-relevant session settings.
- **Provenance on the status bar (P).** As in Derive, the highlighted entry's origin is shown in the
  status bar: `typed`, `Simplify(#3)`, `Simplify(#3, part)`, `Substitute(#1)`, `Check(#5)`.
  (Derive: `User`, `Simp(#3)`, `Simp(#3')`, `Sub(#1)`.)

## 2. Modes

| Mode | Kind | Enter | Leave | Purpose |
|---|---|---|---|---|
| **Home** | base state | `Esc` from anywhere | — | one-shot commands, entry navigation |
| **Author** | persistent | `A` (or start typing, P) | `Enter` (accept), `Esc` (cancel) | edit the one-line input, live preview |
| **Select** | persistent | `Enter` / `→` on an entry | `Esc`, or any command (back to Home, ADR 0027 §8) | navigate subexpressions; commands apply to the selection |
| **Plot** | persistent | `P` (plot selection), or focus the plot pane | `Esc` | crosshair, zoom, trace |
| **Prefix pending** | transient | a prefix key (e.g. `C`) | the next key, or `Esc` | which-key popup shows the continuations |
| **Form** | transient | every math command (ADR 0027 §5) | `Enter` (run), `Esc` (cancel) | keyboard-first argument dialog |
| **Menu / Palette** | transient | `Alt`/`F10` / `Ctrl+P` | `Esc` | menus, fuzzy command search |

**Commands are gated by mode (ADR 0030 §1–2).**
- `update()` runs a command only in the modes it is registered for. Anything else is refused
  with `<Name>: not in <MODE> mode`.
- In Select a Home command leaves Select first and then runs, which is the "any command" rule
  above.
- Exception (ADR 0034): `author.start` (`A`) is registered for Select itself — it enters Author
  mode and keeps the selection, so F3/F4 paste the selected part into the author line. `Esc`
  there returns to Select with the part kept; accepting the line returns to Home and clears the
  selection.
- The palette lists only the commands that can run in the mode it returns to, and the menus grey
  the others.
- File, View and the copy items also run in Plot mode. The math, author, entry and Select
  commands do not.
- A click on the menu bar opens it from any mode, Plot included. `F10` is the key map's
  `menu.open` and works in Home and Select.

## 3. Key map (Home and Select modes)

One-shot commands. Every math command opens its form first (§5), so `S Enter` simplifies. After a
command the app is in Home with the whole new entry highlighted, also when it ran on a selection
(ADR 0021 §1, ADR 0027 §8):

| Key | Command id | Meaning |
|---|---|---|
| `A` | `author.start` | focus the author line |
| `S` | `algebra.simplify` | simplify |
| `E` | `algebra.expand` | expand |
| `F` | `algebra.factor` | factor |
| `L` | `algebra.solve` | solve (form: variable(s)); Derive's soLve |
| `U` | `algebra.substitute` | substitute (form: one field per variable, pre-filled with its name; result **not** simplified, `Ctrl+Enter` simplifies — ADR 0018) |
| `X` | `algebra.approximate` | numeric approximation (form: digits, preference default 6); Derive's approX |
| `K` | `algebra.check` | check a relation: true / false / unknown, guess left untouched (ADR 0018) |
| `C` → `D` | `calculus.diff` | differentiate (form: variable, order) |
| `C` → `I` | `calculus.integrate` | integrate (form: variable, optional bounds) |
| `C` → `L` | `calculus.limit` | limit (form: variable, point, direction) |
| `C` → `T` | `calculus.taylor` | Taylor series (form: variable, point, order) |
| `C` → `S` | `calculus.sum` | sum (form: variable, from, to) |
| `C` → `P` | `calculus.product` | product (form: variable, from, to) |
| `M` → `D/I/T/E/R` | `matrix.det` / `.inverse` / `.transpose` / `.eigen` / `.rref` | matrix operations |
| `D` → `V` | `declare.variable` | declare a variable (form: name, domain, interval, value) |
| `D` → `F` | `declare.function` | define a function (form: name, parameters, definition) |
| `D` → `R` | `declare.vector` | define a vector (forms: name, size; then one field per component) |
| `D` → `M` | `declare.matrix` | define a matrix (forms: name, rows, cols; then one field per cell) |
| `P` | `plot.add` | plot the highlighted entry/selection (opens Plot mode) |
| `F6` | `view.plot_pane` | show/hide the plot pane — reopens where it was last shown (ADR 0037) |
| `R` | `entry.reevaluate` | re-evaluate the entry from its provenance |
| `↑` / `↓` | `nav.prev` / `nav.next` | previous/next entry (Home) |
| `Home` / `End` | `nav.first` / `nav.last` | first/last entry |
| `Enter` / `→` | `select.start` | enter Select mode on the highlighted entry |
| `Del` | `entry.delete` | delete the highlighted entry |
| `F3` (P) | `author.insert_entry` | copy the highlighted entry (or selection) into the author line (or into the focused form field) |
| `F4` (P) | `author.insert_entry_paren` | the same, wrapped in parentheses |
| `Ctrl+C` | `entry.copy_latex` (P) | copy as LaTeX |
| `Ctrl+S` / `Ctrl+O` / `Ctrl+N` | `session.save` / `.open` / `.new` | files |
| `Ctrl+Z` / `Ctrl+Y` | `edit.undo` / `edit.redo` | undo/redo |
| `Ctrl+P` | `palette.open` | command palette |
| `Alt` / `F10` | `menu.open` | menu bar |
| `F1` | `help.context` | help for the current mode/command |
| `?` | `help.keys` | full key reference |

The `S` key means Simplify at the top level and Sum under the `C` prefix — prefixes give each letter a
fresh namespace, which is what fixes the original `A`-for-Author vs `A`-for-Algebra clash.

### Select mode keys

| Key | Action |
|---|---|
| `←` / `→` | previous / next sibling |
| `↑` | widen: select the parent |
| `↓` | narrow: select the first child |
| `Home` / `End` | first / last sibling |
| `Space` (P) | select the whole entry |
| `A` | Author mode, keeping the selection so F3/F4 paste the part (ADR 0034) |
| any command key | apply the command to the selection (then back to Home) |
| `Esc` | back to Home |

A form, the menu or the palette opened from Select returns to Select on `Esc`, with the selection
kept (ADR 0027 §9).

### `Esc` (ADR 0027 §12)

The first that applies wins: cancel a pending prefix; close the palette or the menu (one level);
cancel a form; cancel the author line (back to Select when it was entered from Select, with the
selection kept — ADR 0034); cancel a running engine job (from Home or Select); leave Select.

Selection is a `Path` into **our** AST; it is drawn by a `mathbackground` on the selected node's
own MathML element (ADR 0004, rendering.md §3 ML2). Range selection inside n-ary sums is not in v1.

### Plot mode keys (Decided, ADR 0021: Derive's keys, ours as aliases)

| Key | Action |
|---|---|
| arrows | move the crosshair (by one pixel step; `Shift` = ×10); while tracing, `←`/`→` move along the curve and `↑`/`↓` change the traced curve, as in Derive |
| `F9` / `F10` (alias `+` / `-`) | zoom in/out ×2, both axes, around the view's centre (Derive: F9 in, F10 out, derive-reference §2e) |
| `F7` / `F8` | zoom in/out vertically (P, to check in Derive) |
| `Shift+F7` / `Shift+F8` | zoom in/out horizontally (P, to check in Derive) |
| `C` | center the view on the crosshair |
| `F3` (alias `T`) | trace mode: crosshair follows the current curve; `Tab` cycles curves |
| `R` | reset the view |
| `O` | plot options form (ranges, aspect lock, grid, colors) |
| `Del` | remove the current curve |
| `F6` | show/hide the plot pane; hiding leaves Plot mode (ADR 0037) |
| `Esc` | back to Home |

The mouse pans (drag), zooms (wheel) and places the crosshair (click) in the plot. `+` is bindable
and the cross and zoom keys repeat; `F10` always goes to the key machine, which opens the menu
bar in Home and Select (`menu.open`) and zooms out in Plot (ADR 0028 §10; ADR 0030 §4). The first `P` opens the pane at its last visible place (Beside at first); `F6` or View ▸ Show/hide plot pane toggles it hidden and back, and View ▸ Plot pane location switches Beside ↔ Under (ADR 0037).

## 4. Menus (Decided, ADR 0027 §4)

| Menu | Items |
|---|---|
| File | New, Open…, Open recent, Save, Save as…, Export LaTeX…, Export plot as SVG/PNG…, Preferences…, Reset preferences, Quit |
| Edit | Undo, Redo, Copy as LaTeX, Copy as text, Copy as MathML, Copy session as text, Copy plot as image, Delete entry, Insert entry into author line |
| View | Show/hide plot pane (`F6`), Plot pane location, Zoom math in/out, Theme (ADR 0037) |
| Algebra | Simplify, Expand, Factor, Solve…, Substitute…, Approximate…, Check |
| Calculus | Differentiate…, Integrate…, Limit…, Taylor…, Sum…, Product… |
| Matrix | Determinant, Inverse, Transpose, Eigenvalues, Row reduce |
| Declare | Variable…, Function…, Vector…, Matrix… (`D V` / `D F` / `D R` / `D M`) |
| Plot | Plot selection, Plot options…, Clear plot |
| Session | Input mode ▸ (Character / Word), Implicit multiplication ▸ (Normal / Tight), Domain ▸, Angles ▸ |
| Help | Key reference, Input syntax, About |

The three Copy items after Copy as text come with P8.5 (ADR 0029 §4).

Items whose command belongs to a later phase (export, preferences, plot, themes, help pages) are
shown greyed and say "not available yet". The Session submenus pick a setting's value,
with undo; their commands cycle the value from the keys or the palette. Every menu item is a command (ADR 0006); its key binding is shown next to it. New App
commands for the items: `session.save_as`, `app.quit`, `entry.copy_text`, `view.plot_pane`,
`view.plot_pane_location`, `view.zoom_in`, `view.zoom_out`, `view.theme`, `session.input_mode`, `session.multiplication`,
`session.domain`, `session.angles`, `declare.variable`, `declare.function`, `declare.vector`,
`declare.matrix`, `help.about`. Menus must be fully
operable with the keyboard (mnemonics + arrows). egui 0.38 navigates inside an open menu; opening
the bar (`Alt`; `F10` is the key map's `menu.open`, so `keymap.toml` can move it, ADR 0030 §4),
`Alt+letter`, `←`/`→` between menus, mnemonics and `Esc` one level back
are our own layer (spike S5, ADR 0017).

Implemented in P6.4 (Proposed where marked P):
- Algebra gains Check, which the table first left out, and the Matrix item reads `Eigenvalues`
  (its form has no field) (P).
- Mnemonics (P): a menu's letter is its title's first; an item's is its command's own key
  letter when the label has it (Derive's capitals: `soLve`, `sUbstitute`, `approXimate`), else
  the label's first letter not yet taken in that menu. The letter is underlined.
- Each item shows its active key on the right (`C D`, `Ctrl+Q`); menu-only commands show none.
- `app.quit` is `Ctrl+Q` (P). Zoom has no default keys; a step scales the math by 10 %, from
  −4 to +8 steps (P).
- `Esc` in a Session submenu closes only the submenu; a second `Esc` closes the menu. A click
  on a title opens its menu in Menu mode; a click outside closes it.

## 5. Forms (command arguments)

- **Every math command opens a form (ADR 0027 §5)**, as Derive's prompts did, so the recipes read
  `S Enter`, `F R Enter`. A preference to run at once may come after v1.
- **The first field is the expression**, pre-filled with `#n`, the highlighted entry. Left as it is,
  it keeps the selected part; `#k` or a typed expression targets that instead (ADR 0027 §6).
- **`Enter` runs the form from any field.** Focus starts on the first option field, or on the
  expression field when there is none (ADR 0027 §7).
- Open with sensible defaults; `Enter` runs immediately when defaults are fine.
- Default variable = the only free variable of the target; if several, `x`, then `y`, then `z`,
  then the first in alphabetical order (derive-reference §2c check 14).
- `Tab`/`Shift+Tab` move between fields (registry commands `form.next`, `form.prev`, `form.submit`,
  `form.submit_simplify`, `form.cancel`, ADR 0027 §11); fields accept expressions with the same parser (live preview
  for expression fields).
- **Every form can be completed with `Enter` alone (P)**, because every field has a default. The
  "one letter + Enter" rhythm of Derive's keystroke recipes depends on this.
- **The Declare forms (ADR 0040)** are App commands' forms without an expression field:
  Variable… keeps Derive's prompts (name, domain, interval, value), and its Interval choice has a Range entry
  with a Bounds field, `(1, inf)` (**Proposed**, ADR 0061); Bounds is editable only with the Range interval, and Value only with the
  Value domain, a disabled field being greyed and skipped by Tab; Function… asks name,
  parameters, definition and appends `f(x, y) := body`; Vector…/Matrix… ask the dimensions
  first (size, or rows and cols), then open a second form with one field per component/cell
  (`v[1]`, `A[1,2]`, pre-filled `0`), and append `v := […]` / `A := [[…]]` — one undo step each.
- **`Ctrl+Enter` = run and simplify the result (P)**, in every form and on the author line, as in
  Derive. Example: Integrate + `Ctrl+Enter` evaluates it at once instead of leaving the unevaluated
  integral.
- **Option fields instead of global settings (ADR 0019).** Choices such as the Factor level or the
  trig direction are fields with defaults. A choice field can be set by typing its option letter,
  which also moves to the next field (Derive's selection fields) — and on the **last** field the
  letter accepts the form at once, so e.g. `D` in the Quit dialog discards and quits immediately
  (ADR 0035). Clicking an option does the same.
- **Picking from the document (P).** While a form field or the author line has focus, `F3`/`F4`
  insert the highlighted entry or selection. A later idea (Derive's F6) is a key to move the
  highlight in the algebra window without leaving the field.
- **Author line: trailing `=` (ADR 0018).** `38*42 =` + Enter stores `38·42 = 1596`.
  `38*42 = 1596` + `K` checks a guess.

## 6. Which-key popup

After a prefix key (e.g. `C`), a small popup lists the continuations (`D Differentiate`,
`I Integrate`, …). It is generated from the command registry and the active key map. (Proposed:
show it after a short delay, e.g. 300 ms, so fast typists don't see it flash.)

## 7. Defaults (Decided at gate G0, ADR 0021)

| Topic | Proposal |
|---|---|
| Window layout | algebra window + optional plot pane **Beside or Under** (switchable, as Derive's Plot offered); no overlay, no split algebra windows; plain egui panels in v1 |
| Domain | **Decided (owner, 2026-12-03):** variables are real by default (`i` is a variable, N5); complex per session. As in Derive, results are not restricted to the domain: Solve and Simplify return complex values (`x^3 = −8` → `−2, 1 ± √3·î`; Principal branch, ADR 0019) |
| Angles | **radians**, as Derive 3.14 (`sin(30)` ≈ `−0.988032`, checked by hand); `deg` constant as in Derive |
| Exact vs approximate | exact; `X` approximates with a digits option (preference default 6, as Derive; ADR 0019, 0021) |
| 2D plots v1 | explicit, parametric, implicit; several curves per plot (ADR 0012) |
| Plot mode keys | table in §3 (Derive's F-keys, `+`/`-`/`T` aliases) |
| Help | which-key popup + `F1` context help + `?` key reference |
| Key map | table in §3 (`L` Solve, `X` Approximate, `K` Check) |
