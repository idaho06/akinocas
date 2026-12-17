# Changelog

## 1.0.0 — 2026-12-17

The first stable release. Session files (`*.acas`) keep opening in every 1.x version, and the
[MCP interface](docs/mcp.md) is frozen for 1.x.

### New since 0.1.0

- **Solve inequalities**, one entry per piece of the solution, with chained relations
  (`-3 < x < 3`) and symbolic coefficients.
- **Piecewise values**: `piecewise(…)` and `if(r, t, f)`, answers of sums and integrals that split
  into cases, and plots drawn case by case.
- **More calculus**: definite integrals with symbolic bounds (`F(b) - F(a)` with a warning),
  improper integrals that diverge to `inf`, `declare` with an interval, and the real branch of
  roots and logarithms.
- **Complex numbers**: `re`, `im`, `conj`, `phase`, rectangular form, and Simplify evaluating
  functions of a complex constant.
- **Trigonometry**: exact values at rational multiples of π, Trigonometry Expand to a fixed point,
  and the angle units `deg` and `rad`.
- **Lists and iteration**: `vector`, `iterate`, `iterates`, commands applied to each element, and
  `solve`, `factor` and `expand` as expressions.
- **Linear systems** with symbolic coefficients and arbitrary constants (`@1`, `@2`, …).
- **Precision and radix**: session digits, the Exact, Mixed and Approximate modes, and numbers typed
  and shown in another base.
- **Plots** of lists, families of curves, point sets and parametric curves drawn as dots.
- **Help ▸ Functions**: every built-in function and constant with a checked example, and the same
  functions, in alphabetical order with all their argument forms, on the Author mode help page.
- **Innermost first** is the default evaluation order: sub-expressions are reduced before their
  parents. With angles in degrees the expression is sent whole.
- **The MCP server** (`akinocas --mcp`): one session driven by an LLM, with a window that mirrors it.
- **Linux AppImage**, next to the Windows installer.

### Known limitations

3D plots, plots in the complex plane, step-by-step solutions, differential equations and statistics
are not there yet. [ROADMAP.md](ROADMAP.md) lists them.
