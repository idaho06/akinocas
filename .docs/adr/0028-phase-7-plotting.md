# ADR 0028 — Phase 7 mini-gate: plotting

- **Status:** Decided (owner, 2026-12-07). Items 1–4 come from the owner's answers at the
  mini-gate. Items 5–14 are Claude's proposals, accepted with the plan. The step details in
  implementation-plan Phase 7 are Proposed.
- **Date:** 2026-12-07
- **Amends:**
  - [plotting.md](../plotting.md) §3 (what is evaluated);
  - [document-model.md](../document-model.md) §4 (the `plots` schema);
  - [interaction.md](../interaction.md) §3 (the plot keys reach the key machine).
- **Background:** [ADR 0012](0012-v1-scope.md), [ADR 0020](0020-derive-behaviour-by-default.md),
  [ADR 0021](0021-gate-g0-decisions.md) §6 and §8, research/derive-reference.md §8.

## Context

Phase 7 adds 2D plots: explicit, parametric and implicit curves, several per plot, a pane placed
Beside or Under, and Derive's plot keys. Several questions were still open:

- **What a curve plots.** Derive plots the expression as it stands, in floating point.
  plotting.md §3 proposed letting the engine simplify it first.
- **What a curve keeps.** document-model.md showed it holding a reference to its entry.
- **Where the pane opens.** Derive asked Beside, Under or Overlay each time.
- **What the options form holds,** in particular whether it includes colours.

Exploring the code also showed what the plot keys need. `+` cannot be bound, `F10` never reaches
the key machine, and an App command cannot open a form.

## Decision

1. **A curve plots the expression as written.** Definitions are expanded in the AST without the
   engine (`Env::expand`), and `acas-plot` evaluates the result in f64. This follows Derive.
   - A preference switches to "engine-simplified first", which runs a Simplify job before the
     curve is added.
   - Phase 7 builds that mechanism as an `AppState` flag, off by default. P8.2 exposes it in
     `preferences.toml` and the preferences form.
2. **A curve keeps a copy of its expression, plus the source entry id.**
   - The id is used only for the legend.
   - Deleting the entry, or changing a definition later, leaves the curve as it was, as in
     Derive's plot list.
3. **The first `P` opens the pane Beside.** View ▸ Show/hide plot pane cycles Beside → Under →
   hidden. The pane's place is saved in the session.
4. **The options form has no colours.** Curves take colours from a fixed palette, in order.
   Picking colours comes after v1.
5. **What can be plotted (P7.4).** P7.0 checks these rules against Derive.
   - An expression with no free variable is a horizontal line.
   - An expression with one free variable is explicit in that variable.
   - `y = f(x)` and `f(x) = y` are explicit.
   - Another equation with at most two free variables is implicit.
   - An expression in two variables is refused as `a surface`: Derive plots it in 3D
     (derive-reference §2e, found 2026-12-07 after the mini-gate), and 3D comes after v1.
   - A 2-vector with at most one free variable is parametric.
   - Anything else is refused with `cannot plot: …`.
   - In an implicit curve, `x` (when present) is the horizontal axis; otherwise the first variable
     in alphabetical order is.
6. **The evaluator refuses what it cannot compute in real f64** (P7.3). This covers:
   - `erf`, `gamma`, `comb`, `gcd`, `lcm`;
   - `inf` (`i` is evaluated inside `re`, `im`, `conj`, `phase` and `abs`, ADR 0049 §6);
   - the calculus heads;
   - unexpanded user calls and engine-only nodes (a vector or matrix is split into curves or points
     before compiling, ADR 0049 §1).
   - Domain errors give `NaN`, which leaves a gap in the curve.
   - Degrees convert trigonometric arguments as the symplex adapter does.
7. **Curves are undoable; the view is not.**
   - Adding, removing and clearing curves goes through the session's undo.
   - The view (ranges, aspect lock, grid) and the pane's place are saved, but they live outside
     the undo snapshots, so zoom keys cannot flood the history.
8. **One plot per session in v1.** The file keeps a `plots` array for later.
9. **The `plots` field is written only when the plot differs from the default.** The format stays
   at version 1, so existing files and the golden file are unchanged. The curve kind is not
   stored: it is classified again from the expression.
10. **The plot keys run through the key machine.**
    - `+` becomes bindable, and the cross and zoom commands repeat.
    - In Plot mode the menu layer leaves `F10` to the key machine, where it zooms.
    - Routing all the menu keys through the machine stays a follow-up.
11. **The cross moves by one pixel of the pane**, as in Derive. The app reports the pane's size
    to the command layer.
12. **App commands can open a form.** This form has no expression field. It is used by Plot
    options and by the t range of a parametric curve (Derive prompts for min and max, −π..π).
13. **Trace follows explicit and parametric curves.** On an implicit curve it says
    `Trace: not for implicit curves`.
14. **`egui_plot` 0.39.0 draws the pane, if the P7.1 spike shows it works.** It must:
    - accept bounds driven from our own state;
    - work with its own input turned off;
    - leave line shapes that kittest can see.
    If it fails, the app draws its own axes (plotting.md §2). The legend is text; a typeset legend
    comes after v1.

The open Phase 6 follow-ups move to Phase 9, except the `F10` part of item 10.

## Consequences

- There is a new crate, `acas-plot`, which depends on `acas-expr` only. It holds:
  - an f64 evaluator (`compile`, `eval`);
  - curve classification;
  - explicit, parametric and implicit samplers that produce polylines.
- `acas-session` gains a plot:
  - curves in `Document`;
  - the view and the pane's place in `Session`;
  - the `plots` field in the file.
- `acas-commands`:
  - depends on `acas-plot`;
  - gains the `PLOT` mode commands and plot state in `AppState`;
  - gains the mouse actions (`PlotResized`, `PlotPan`, `PlotZoomAt`, `PlotSetCross`);
  - gains forms for App commands and the simplify-first flag.
- `acas-keys` parses `+` and repeats the cross and zoom commands.
- `acas-app` adds the plot pane, a sample cache keyed by curves, view and pane size, and `F10` in
  Plot mode.

## Amendments

- **2026-12-09 (owner):** the default plot view locks the aspect — `PlotView::default()` has
  `lock_aspect: true`, so the Plot options form opens with Aspect lock `Yes` in a new session.
  Files that stored the view explicitly keep their value.
