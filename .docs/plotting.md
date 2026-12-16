# AkinoCAS — Plotting

> v1 scope Decided (ADR 0012: 2D explicit, parametric, implicit). Design details **Proposed**.

## 1. v1 features

- Points and lists (ADR 0049, Proposed): a numeric pair is a point, a list of pairs a point set (dots), a 2-list in one
  variable a parametric curve (min/max prompt, default −π..π, optional Discrete count), `vector(…)` and any other list a
  family, one curve per element; `re`, `im`, `conj`, `phase` evaluate in complex f64 inside a real curve.
- Curve types:
  - **Explicit** `y = f(x)` (from an expression with one free variable, or an equation `y = …`).
  - **Parametric** `(x(t), y(t))`, `t ∈ [a, b]` (from a 2-vector `[x(t), y(t)]`, P).
  - **Implicit** `F(x, y) = 0` (from an equation or an expression in two variables).
- Several curves per plot, colours from a fixed palette in order; the legend shows the canonical text
  (a typeset legend and colour choice after v1, ADR 0028 §4 and §14).
- Plot window: axes, grid, ticks, crosshair with coordinates, trace mode, zoom/pan by keyboard and
  mouse, options form (ranges, aspect lock, grid on/off, colors).
- Export plot as SVG/PNG (P).

## 2. Architecture

- `acas-plot` (egui-free): `PlotSpec`, numeric evaluator, samplers → `Vec<Polyline>` in data
  coordinates.
- `acas-app`: draws polylines with `egui_plot` (axes, zoom, pan handled by `egui_plot`) plus our
  crosshair/trace overlay. If `egui_plot` keyboard control proves awkward, draw axes ourselves (P).
- Plots belong to the session (saved in the JSON file, `plots` array; one plot in v1, ADR 0028 §8).
  Curves are undoable; the view and the pane's place are saved but not undone (ADR 0028 §7).

## 3. Numeric evaluation (Proposed)

- **Decided (ADR 0028 §1):** a curve plots the expression **as written**, as Derive did: the command
  layer expands definitions in the AST (`Env::expand`, no engine), so the plotted expression
  contains only built-in functions and the plot variable(s). A preference (P8.2) switches to
  "engine-simplified first", which runs a Simplify job before the curve is added.
- A curve keeps a copy of that expression and its source entry id (ADR 0028 §2): later edits of the
  entry or of a definition leave it unchanged, as Derive's plot list.
- `acas-plot` compiles that AST into a small **f64 evaluator** (closure tree or stack bytecode) of its
  own. Reasons: no engine round trip per point, fast enough for 2D, independent of the engine.
  (symplex also offers `compile(&["x"])`, an alternative to evaluate in the spike.)
- Domain errors (log of a negative, division by zero) produce `NaN` → a gap in the curve.
- `piecewise(v1, c1, …)` evaluates pointwise (ADR 0059): the first case whose relation holds gives the value, no case gives `NaN` (a gap); a jump between cases cuts the line like a gap or a pole.
- What it cannot compute in real f64 (`erf`, `gamma`, `i`, calculus heads, …) is refused with
  `cannot plot …` (ADR 0028 §6).

## 4. Sampling

- **Explicit:** start with N uniform samples across the visible x-range (N ≈ plot width in pixels / 2);
  **adaptive subdivision** where the angle between consecutive segments exceeds a threshold or the
  segment's pixel length is large; recursion depth limit.
- **Discontinuities:** break the polyline when the function is non-finite or when consecutive values
  jump far beyond the visible y-range with a sign change of the slope (poles of `tan x`, `1/x`).
- **Parametric:** same adaptive scheme over `t`.
- **Implicit:** marching squares on a grid over the visible region (cell ≈ 4 px), with refinement of
  cells that contain sign changes; assemble segments into polylines.
- Resample on view change; sampling runs off the UI thread for implicit curves (P).

Test cases (TDD): `x^2` (smooth), `1/x` (pole at 0, no vertical line), `tan(x)` (many poles),
`sin(1/x)` (oscillation near 0, bounded effort), `sqrt(x)` (domain gap), circle `x^2+y^2=1`
(implicit closed curve), lemniscate (implicit with a self-crossing).

## 5. Later

- 3D surfaces `z = f(x, y)`: separate `acas-plot3d` (mesh generation) + wgpu paint callback; camera
  controls by keyboard. `egui_plot3d` exists but is immature (0.1.0, 25 downloads on 2026-12-02).
- Polar plots, slope fields, connected data lines.
- **Ideas from Derive and *Exploring Derive*** (research/derive-reference.md §8, D22–D27; not v1 by
  the owner's choice of 2026-12-02 unless listed in §1):
  - a **plot list** per plot window, with "delete all but the last" (Derive's Delete Butlast) to
    step through a family;
  - a list `[f, g, h]` (3 or more elements) plotted as several curves; `vector(…)` families;
  - **discrete parametric points** (`n` points instead of a curve: 12 dots on the unit circle);
    numeric 2-vectors as points, lists of points as data, connected or not;
  - trace that reports holes ("not real and finite") and shows `t` for parametric curves;
  - zoom snapping to 1-2-5 per tick and separate zoom per axis (v1 already has the aspect lock in
    the options form and "center on cross");
  - a key to insert the cross coordinates into the author line (solve graphically, then author the
    number);
  - polar curves `r = f(θ)`; contours as a family of implicit curves;
  - a curve restricted to a parameter interval by plotting `[x, f(x)]` parametrically.
