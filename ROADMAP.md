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
- **Lines, polygons and arrows from points**: a list of points draws dots only.
- **Removable holes**, as of `(x-1)/(x^2-1)`, marked instead of drawn through.
- **A polar equation** `r = f(x)` says that it is drawn as a Cartesian one.
- **Plot housekeeping**: clear the plot without resetting the session, keep a large legend inside
  the pane and in entry order, and keep the axis labels at every zoom width. Over MCP, separate x
  and y scales and the removal of one curve.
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
- **Better solving**: more closed forms, nonlinear and parametric inequality systems. Among the
  equations that stay unsolved: radical equations, `abs(x-2) = abs(x+1)`, many exponential and
  logarithmic ones, systems with fractions, roots or unknown exponents, `perm` and `comb`
  equations, `re` and `im` of an expression in the unknown, trigonometric inequalities such as
  `sin(x) > 0`, lists of vector equations and `M^-1 = -M` for a matrix `M` with unknowns.
- **Numeric solving**: a command for equations without a closed form, such as
  `cos(2x) = x^2 + 1`.
- **Faster inequalities**: `2^(x^2 - 6x - 5/2) > 16 sqrt(2)` takes most of a minute.
- **Simpler results**: surd cancellation as in `(x-1)/(sqrt(x)-1)`, logarithm identities,
  composed trigonometry such as `sin(atan(2))`, ratios of factorials, complex square roots,
  readable trigonometric solutions, decimal factors with their constants added, and large
  integers rounded by `approximate`.
- **More verdicts from `check`**: true identities in trigonometry, complex numbers and
  inequalities that it cannot decide.
- **Results that can be typed back**: `lambertw` with a branch and `Atan2`.
- **Optimization with parameters**: `maximize(x+y, [x+y<=k, x>=0, y>=0])` answering `k` where
  `k >= 0`; every free name is an unknown.
- **Complex solutions over the reals**: `solve(cos(x)^2 + 1 = 0)` lists them and points to General
  solve, which answers "No solutions found"; the two commands can agree.
- **Identities in a variable**: the unknown coefficients that make an equation hold for every
  `x`, as in `a*sin(x) + b*cos(x) = 0` or two polynomials compared coefficient by coefficient.
- **Systems of trigonometric equations**.
- **Calculus in the MCP `plot`**: `g(2x)`, with `g(x) := diff(x^3, x)`, plots in the window, while
  the MCP tool runs no engine job and asks for `simplify` first.
- **Row operations and LU**: swap, scale and add rows to follow Gaussian elimination by hand.
- **Solving by cases**: a parameter inside `rank`, `nullspace`, `row_reduce` or `eigenvectors`
  solved for the special values where a pivot vanishes, instead of refused.
- **More built-ins**: a real n-th root, polynomial quotient, remainder, `coeff`, `degree` and
  `discriminant`, sum-to-product, domain and range, greatest and least value on an interval,
  divisors, sums over the roots of an equation and antidifferences.
- **Unknown functions** `g(x)`, and quoted names such as `"[H2A]"`.
- **A verdict for numeric relations**: simplifying a relation between numbers says true or false,
  as `check` does.
- **Subscripted names** such as `x0` and `a1` read as one name in character mode.
- **A "value at" function**, `at(u, x, a)`, instead of `iterate(u, x, a, 1)`.
- **Definitions that call themselves**, with a stop condition.
- **Numeric methods** beyond the library: splines and Romberg integration.
- **`i` as an ordinary name** (an index) outside the complex domain, and `?` as a list element.
  A name that shadows a definition says which entry defines it.
- **Boolean operators** in conditions.
- **Numeric values of integrals that cancel near a point**: `approximate` has none for
  `atanh(x)/x`, `x^2/(1-cos(x))` or `(1-x/tan(x))/x^2` from 0 to 1.
- **Constants that are not real in inequalities**: `t + acos(2) > 2t + acos(2)` answers `t < 0`,
  although neither side is real.
- **Operations on a sum or product with a condition**: a limit in `n` of
  `sum(1/(k*(k+1)), k, m, n)` stays unevaluated until `m` is declared.

## Messages and the window

- **Clearer messages**: `and` and `or` say that they are read as letters, an inverse of a
  non-square matrix says why it stays as typed, `normal` also points to `normal_cdf`, and a
  parameter warning appears once.
- **A `check` entry shows what was tested**, not only `true` or `false`.
- **Status line**: long messages stay clear of the compute time, and `reset` clears them.

## Library

- **Your own topics**, and picking single functions of a topic.

## Files and sharing

- **Importing** plain-text expression files from other computer algebra systems, and data files.
- **Export** of a whole session to a document with the plots in place.

## Platforms and distribution

- **macOS**.
- **Signed Windows installers** and Linux packages beyond the AppImage (Flatpak, `.deb`).
- **More translations:** further languages, and the messages, errors and help pages that are in
  English only. A review of the keyboard shortcuts for non-US layouts.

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
