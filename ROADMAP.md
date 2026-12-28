# Roadmap to 2.0

AkinoCAS 1.x covers algebra, calculus, matrices, lists, definitions, 2D plots, a library of
definitions, comments, guided demos, files and the MCP server. This is what is missing and where the project could go for 2.0. It is a list of directions,
not a schedule or a promise; the order inside a group is not a priority.

Versions 1.x stay compatible: session files keep opening and the [MCP interface](docs/mcp.md) is
frozen. Anything that would break either of them waits for 2.0.

## Plots

- **3D plots**: surfaces `z = f(x, y)` and space curves, with a rotating view. This needs a custom
  renderer next to the 2D plot pane.
- **Plots in the complex plane**: a complex function drawn as its domain colouring or as the image
  of a grid, and complex values drawn as points of the plane.
- **Polar plots** and tangent lines drawn from the plot cross.
- **More functions in plots**: `erf`, `gamma`, sums and integrals, so that `normal_cdf` and
  `bessel_j` can be drawn; slope fields.
- **Polygons and arrows from points**: a list of points draws dots only.
- **Data plots**: a table of points as a scatter plot, with the fit of a curve through it.

## The expression view

- **Selecting a part with the mouse**, as the arrows do today.
- **A docking layout**: entries, plots and help as panes you can rearrange.
- **A queue of engine jobs**: start a second command while one runs, instead of waiting.
- **Run a command at once**, without its form, as a preference.

## Algebra and calculus

- **Step-by-step solutions**: how a result was reached, one rule at a time.
- **Differential equations**: a solver that chooses the method itself, and systems.
- **Vector calculus**: `grad`, `div` and `curl` as built-ins in any variables, potentials, tensors
  and curvilinear coordinates.
- **Statistics**: the median and quartiles (which need a list sort), nonlinear fits.
- **Number theory and randomness**: `prime`, `next_prime`, `random`, `mods`.
- **Expression parts and list editing**: `numerator`, `denominator`, `lhs`, `rhs`, `terms`,
  `factors`, and `append`, `select`, `insert_element`, `replace_element`, `reverse_vector`.
- **Better solving**: more closed forms, nonlinear and parametric inequality systems.
- **Optimization with parameters**: `maximize(x+y, [x+y<=k, x>=0, y>=0])` answering `k` where
  `k >= 0`; every free name is an unknown.
- **Warnings from inside `solve`**: `solve(x*int(a/t^2, t, -1, 1) = 0, x)`, written inside another
  expression, answers `[x = 0]` without saying that the integral diverges.
- **Logarithms with a rational exponent**: `log(8, 4)` answering `3/2`, as `log(8, 2)` answers `3`.
- **Complex solutions over the reals**: `solve(cos(x)^2 + 1 = 0)` lists them and points to General
  solve, which answers "No solutions found"; the two commands can agree.
- **Identities in a variable**: the unknown coefficients that make an equation hold for every
  `x`, as in `a*sin(x) + b*cos(x) = 0` or two polynomials compared coefficient by coefficient.
- **Systems of trigonometric equations**.
- **Special values of a parameter in nonlinear solutions**: `a x^2 = a` answers `x = 1` and
  `x = -1` with no warning that every `x` solves it at `a = 0`, and the same holds for `solve`
  written inside another expression.
- **Calculus in the MCP `plot`**: `g(2x)`, with `g(x) := diff(x^3, x)`, plots in the window, while
  the MCP tool runs no engine job and asks for `simplify` first.
- **Row operations and LU**: swap, scale and add rows to follow Gaussian elimination by hand.
- **Solving by cases**: a parameter inside `rank`, `nullspace`, `row_reduce` or `eigenvectors`
  solved for the special values where a pivot vanishes, instead of refused.
- **A verdict for numeric relations**: simplifying a relation between numbers says true or false,
  as `check` does.
- **Subscripted names** such as `x0` and `a1` read as one name in character mode.
- **A "value at" function**, `at(u, x, a)`, instead of `iterate(u, x, a, 1)`.
- **Definitions that call themselves**, with a stop condition.
- **Numeric methods** beyond the library: splines and Romberg integration.
- **`i` as an ordinary name** (an index) outside the complex domain, and `?` as a list element.
  A name that shadows a definition says which entry defines it.
- **Boolean operators** in conditions.

## Library

- **Your own topics**, and picking single functions of a topic.

## Files and sharing

- **Importing** plain-text expression files from other computer algebra systems, and data files.
- **Export** of a whole session to a document with the plots in place.

## Platforms and distribution

- **macOS**.
- **Signed Windows installers** and Linux packages beyond the AppImage (Flatpak, `.deb`).
- **Translations** of the interface, and a review of the keyboard shortcuts for non-US layouts.

## Teaching

- **More guided demos**: further topics beyond the seven bundled ones (Help ▸ Demos), as the
  capabilities they show land — [docs/demo-gaps.md](docs/demo-gaps.md) registers what blocks
  them; eventually user-authored demo files.

## Internals

- **Exact logarithms**: an evaluation step of their own, apart from the integer functions, and a
  faster search for huge powers (`log(2^100000, 2)` takes about half a second).
- **Symbols internal to the engine**: one check where the engine answers, covering systems and the
  scaled retry of General solve as well.
- **Aliases of library functions** such as `fit`, declared in the topic files.

## Extensibility

- **User scripts and plugins**: new commands registered through the command registry.
- **More MCP tools**, added in minor releases as optional additions to the frozen interface.
