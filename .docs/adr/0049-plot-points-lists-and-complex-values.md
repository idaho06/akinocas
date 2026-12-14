# ADR 0049 — Plot: points, lists and `vector` families, Discrete mode, the `t` range over MCP, complex values

- **Status:** Proposed (drafted by Claude 2026-12-14 from the replay in
  [research/exploring-derive-ch2-14-replay-2026-12-14.md](../research/exploring-derive-ch2-14-replay-2026-12-14.md);
  the owner chose on 2026-12-14: `plot` expands `vector`, complex values last, Discrete mode yes; confirm before relying on it).
  It supersedes the "vectors … are refused" part of [ADR 0028](0028-phase-7-plotting.md) §5–§6, the plot sentence of
  [ADR 0043](0043-list-generators-and-elementwise-commands.md) §5 ("plotting the result of `vector` stays append, simplify,
  plot") and [ADR 0048](0048-complex-part-functions-and-rectangular-form.md) §5 ("a curve is real-valued").
- **Date:** 2026-12-14
- **Implementation:** done 2026-12-14 (steps P11.8a–e of the plan); the owner's live GUI check is open.

## Context

Replaying chapters 2–14 of *Exploring Derive* left the plots as the largest open gap. Through MCP a parametric curve is
refused ("needs a parameter range"), a numeric pair and a list of pairs are "cannot plot a point/matrix", `vector(…)` is
"cannot plot vector", and `re`, `im`, `abs(x+i)` are "cannot plot". The GUI already has parametric curves and a range
form. Derive (reference §8): a 2-vector `[x(t),y(t)]` is parametric with a min/max prompt (default −π..π) and
**Continuous or Discrete with n points**; a numeric 2-vector is a point; a vector of points is data; a vector of three or
more expressions is a family; commands distribute over `vector`. Check 88: `ASIN(2)` is `π/2 − 1.317i`.

## Decision (Proposed)

1. **Plot targets.** One typed expression gives the things Derive draws (`acas_plot::plot_targets`, engine-free):
   - `vector(body,k,a,b[,step])` and `vector(body,k,n)` with numeric bounds (integers, rationals, decimals, negations) are
     expanded by substituting exact values for `k` (cap 1 000 elements, ADR 0043), then split as a list. `iterates` is not
     expanded: append, simplify, plot `#n`. Non-numeric bounds are `cannot plot a vector with non-numeric bounds`.
   - A list of numeric pairs is **one point set**; a lone numeric pair is a point.
   - A 2-element list with exactly one free variable is **one parametric curve**, also when both parts are functions of one
     variable (`[sin x, cos x]`, as in Derive); `[1,y]` is a vertical line. Two variables are refused.
   - Any other list (one element, or three and more) is one curve per element, each split again; at most 100 curves per
     call, an error that names the cap.
   Each curve keeps its element's expression, so the legend names the element.
2. **Dots.** A point set and a Discrete parametric curve are drawn as dots (egui `Points`, SVG circles, PNG discs), in the
   curve's palette colour. A point set is a curve kind of its own (`CurveKind::Points`); lines between data points are not
   part of this ADR.
3. **Discrete mode.** `Curve.discrete: Option<u32>` (2..=10 000): the parametric curve is sampled at that many uniform
   parameters over its range and drawn as dots. The range form gets a `points` field (empty is continuous). The session
   file stays version 1; the field is written only when set.
4. **MCP.** `plot` takes optional `t_min`, `t_max` (strings in the input syntax, default `-pi` and `pi`) and `points`, for
   every parametric element of the call. The refusal "parametric curves need a parameter range" goes.
5. **GUI.** `P` splits the entry the same way. When any element is parametric, one range form is opened and its answer
   applies to all of them; the rest is added at once; the whole add is one undo step.
6. **Complex values.** The f64 evaluator gains a complex path (`num-complex` 0.4.6, already in the dependency tree through
   symplex) used inside `re`, `im`, `conj`, `phase` (also `arg`) and for `i`. A curve stays real: the value of a curve
   that is not real at a point is a gap, so `asin(x)` plots only on −1..1, as in the book, while `re(asin(x))` and
   `im(asin(x))` plot beyond it with Derive's branch (check 88).

## Consequences

- New: `acas-plot` `targets.rs`, `complex.rs`, a dots style in the renderers; `acas-session` `Curve.discrete`,
  `Session::add_curves`; `acas-commands` and `acas-mcp` plot arguments; `num-complex` as a direct dependency of
  `acas-plot` only.
- The plot-only rules (a pair as a point, a 2-list as a parametric curve, family of 3 or more) are **Unverified**: a
  headless Derive does not draw; the owner's GUI check settles them.

## Tests

`acas-plot`: generator expansion, the splitting table, points, the discrete sampler, the complex path (`re(asin(x))`
flat at π/2 beyond ±1, `im(sin(x+k*i))` against `sinh(k)*cos(x)`, a non-real value is a gap); `acas-session`: file round
trip and undo of one add; `acas-commands`, `acas-mcp`, `acas-app`: the chapter 8, 9 and 11 plots as typed.
