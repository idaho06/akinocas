# AkinoCAS — Interaction design

> Principles are **Decided** (ADR 0005). The key map (§3), the plot keys and the defaults (§7) were
> **Decided** at gate G0 (ADR 0021); the menu structure (§4) stays **Proposed**. Derive facts are checked in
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
- The status bar always shows the current mode and the parse-relevant session settings.
- **Provenance on the status bar (P).** As in Derive, the highlighted entry's origin is shown in the
  status bar: `typed`, `Simplify(#3)`, `Simplify(#3, part)`, `Substitute(#1)`, `Check(#5)`.
  (Derive: `User`, `Simp(#3)`, `Simp(#3')`, `Sub(#1)`.)

## 2. Modes

| Mode | Kind | Enter | Leave | Purpose |
|---|---|---|---|---|
| **Home** | base state | `Esc` from anywhere | — | one-shot commands, entry navigation |
| **Author** | persistent | `A` (or start typing, P) | `Enter` (accept), `Esc` (cancel) | edit the one-line input, live preview |
| **Select** | persistent | `Enter` / `→` on an entry | `Esc` | navigate subexpressions; commands apply to the selection |
| **Plot** | persistent | `P` (plot selection), or focus the plot pane | `Esc` | crosshair, zoom, trace |
| **Prefix pending** | transient | a prefix key (e.g. `C`) | the next key, or `Esc` | which-key popup shows the continuations |
| **Form** | transient | a command that needs arguments | `Enter` (run), `Esc` (cancel) | keyboard-first argument dialog |
| **Menu / Palette** | transient | `Alt`/`F10` / `Ctrl+P` | `Esc` | menus, fuzzy command search |

## 3. Proposed key map (Home and Select modes)

One-shot commands (return to Home, or stay in Select with the result selected — P):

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
| `P` | `plot.add` | plot the highlighted entry/selection (opens Plot mode) |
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
| any command key | apply the command to the selection |
| `Esc` | back to Home |

Selection is a `Path` into **our** AST; it is drawn by a `mathbackground` on the selected node's
own MathML element (ADR 0004, rendering.md §3 ML2). Range selection inside n-ary sums is not in v1.

### Plot mode keys (Decided, ADR 0021: Derive's keys, ours as aliases)

| Key | Action |
|---|---|
| arrows | move the crosshair (by one pixel step; `Shift` = ×10) |
| `F10` / `F9` (alias `+` / `-`) | zoom in/out, both axes, around the crosshair |
| `F8` / `F7` | zoom in/out vertically |
| `Shift+F8` / `Shift+F7` | zoom in/out horizontally |
| `C` | center the view on the crosshair |
| `F3` (alias `T`) | trace mode: crosshair follows the current curve; `Tab` cycles curves |
| `R` | reset the view |
| `O` | plot options form (ranges, aspect lock, grid, colors) |
| `Del` | remove the current curve |
| `Esc` | back to Home |

The mouse pans (drag), zooms (wheel) and places the crosshair (click) in the plot.

## 4. Menus (Proposed structure)

| Menu | Items |
|---|---|
| File | New, Open…, Open recent, Save, Save as…, Export LaTeX…, Export plot as SVG/PNG…, Preferences…, Quit |
| Edit | Undo, Redo, Copy as LaTeX, Copy as text, Delete entry, Insert entry into author line |
| View | Show/hide plot pane, Zoom math in/out, Theme |
| Algebra | Simplify, Expand, Factor, Solve…, Substitute…, Approximate… |
| Calculus | Differentiate…, Integrate…, Limit…, Taylor…, Sum…, Product… |
| Matrix | Determinant, Inverse, Transpose, Eigen…, Row reduce |
| Plot | Plot selection, Plot options…, Clear plot |
| Session | Input mode ▸ (Character / Word), Implicit multiplication ▸ (Normal / Tight), Domain ▸, Angles ▸, Declare variable… (no Digits: ADR 0019) |
| Help | Key reference, Input syntax, About |

Every menu item is a command (ADR 0006); its key binding is shown next to it. Menus must be fully
operable with the keyboard (mnemonics + arrows). egui 0.38 navigates inside an open menu; opening
the bar (`F10`, `Alt`), `Alt+letter`, `←`/`→` between menus, mnemonics and `Esc` one level back
are our own layer (spike S5, ADR 0017).

## 5. Forms (command arguments)

- Open with sensible defaults; `Enter` runs immediately when defaults are fine.
- Default variable = the only free variable of the target; if several, the first in alphabetical
  order (P) and the field is focused.
- `Tab`/`Shift+Tab` move between fields; fields accept expressions with the same parser (live preview
  for expression fields).
- **Every form can be completed with `Enter` alone (P)**, because every field has a default. The
  "one letter + Enter" rhythm of Derive's keystroke recipes depends on this.
- **`Ctrl+Enter` = run and simplify the result (P)**, in every form and on the author line, as in
  Derive. Example: Integrate + `Ctrl+Enter` evaluates it at once instead of leaving the unevaluated
  integral.
- **Option fields instead of global settings (ADR 0019).** Choices such as the Factor level or the
  trig direction are fields with defaults. A choice field can be set by typing its first letter,
  which also moves to the next field (Derive's selection fields).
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
