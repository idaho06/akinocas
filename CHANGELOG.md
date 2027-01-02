# Changelog

## Unreleased

### Added

- `exp`, `ln` and `sqrt` of a square matrix are the matrix functions, as are `e^M` and `M^(1/2)`. An
  exact answer too long to read stays as typed, and for a matrix of numbers Approximate gives its
  numbers.
- `M^0` is the identity, and `M^n` gives a formula when `n` is declared a positive integer.
- `conj`, `re`, `im`, `floor`, `ceil` and `mod` go element by element over lists and matrices.
- `inverse(M)` is `M^-1` and `determinant(M)` is `det(M)`. Neither name is reserved.

### Changed

- Simplify says why a matrix operation cannot be carried out: shapes that do not fit, a singular or
  non-square matrix, a matrix plus a number, and eigenvalues left as roots of a polynomial. A
  product, sum or power of the wrong shapes is an error that names them.
- `M^n` with `n` undeclared asks for the declaration.

- `symplex` is updated to 0.66.0. More definite integrals have a value: `1/(x^2 + a*x + b)` and its
  relatives with `a, b > 0` answer a `piecewise` with a value for each case, and
  `(a^2 - x^2)^(3/2)` over `[0, a]` and `ln(x^2 - 1)` over `[0, 2]` are answered.
- The areas of circle arcs with a radius declared positive, such as `int(sqrt(a^2 - x^2), x, 0, a)`,
  answer without the "F(b) - F(a)" warning.
- A definite integral whose value is undefined for some value of a parameter warns where it holds:
  `int(sqrt(x^2 + a^2), x, 0, 1)` says "holds only where a /= 0".

### Fixed

- Roots and interval ends with logarithms that cancel are written as numbers:
  `2^(x^2 - 6x - 5/2) = 16 sqrt(2)` gives `x = 7` and `x = -1`.
- `2^(x^2 - 6x - 5/2) > 16 sqrt(2)` is solved; it ran out of time.

## 1.5.0 — 2027-01-01

### Added

- Conditions join with `and` and `or` (also `∧` and `∨`), which are now reserved words: in
  `piecewise` and `if`, in `solve`, `check`, the constraints of `maximize` and `minimize`, and
  plots of regions. A plot refuses a region with `or`.
- `check` and `piecewise` accept a chain such as `0 < x < 3`.
- `solve` handles `/=` inside a list or a condition in one unknown: `abs(x) <= 1 and x /= 1`.
- `solve` gives the roots that hold only for some values of the other letters, each with its
  condition: `sqrt(x) = a` answers `x = piecewise(a^2, a >= 0)`, and `T = 2*pi*sqrt(L/g)` is solved
  for `L`. A declaration such as `a > 0` gives the plain root. When the condition cannot be written,
  a warning names the letters whose sign to declare.
- A definite integral whose value needs a condition answers `piecewise`: `int(1/(x^2 + a^2), x, 0, 1)`
  is `atan(1/a)/a` where `a /= 0`.
- The branches of the Lambert W function can be typed: `LambertW(z, -1)`, shown as W with the branch
  as an index.
- Edit → Copy as → LibreOffice formula copies the entry, or the selected part, to paste into the
  command box of LibreOffice Math.
- Edit → Copy entry (`Ctrl+C`) copies in the format of the new preference Default copy entry format:
  LaTeX (the default), MathML, text or a LibreOffice formula. The four explicit formats are in
  Edit → Copy as.

### Changed

- Sums whose closed form holds under a combined condition answer it: `sum(x^k/k, k, 1, inf)` is
  `-ln(1 - x)` where `abs(x) <= 1 and x /= 1`.
- Conditions in answers are shorter: `y >= 0` for `y > 0 or y = 0`, `x /= 2` for `x - 1 /= 1`.
- `symplex` is updated to 0.65.0. Identities such as `asin(x) + acos(x)` and quotients of
  factorials simplify, more roots of powers have their antiderivative, and some numeric integrals
  with singular ends or over the whole line have their value.
- `sign(u)/abs(u)` is `1/u` for a real `u`, and constant sums such as
  `asin(sqrt(3)/3) + atan(sqrt(2))` add up.
- The antiderivative of `1/(x*ln(x))` is written `ln(ln(x))`, without `abs`.
- Some equations with a Lambert W answer need the sign of their letters: `x*ln(x) = a` is solved with
  `a > 0` declared, and its warning says so. `x^x = c` is shown unsolved.
- A definite integral of a circle arc with a symbolic radius is written with `pi`: the area
  `int(sqrt(a^2 - x^2), x, 0, a)` with `a` positive is `pi*a^2/4`.
- `check` says where a relation holds. One that is undefined at some values is `true` with a note:
  `(x^2 - y^2)/(x - y) = x + y` "holds only where x - y /= 0". An order whose sides are not always
  real depends on its variable: `sqrt(x) + 1 > sqrt(x)` "depends on x: true where x >= 0", and is
  `true` with `x >= 0` declared.
- Errors of the maths library are reported in AkinoCAS's own words, and in Spanish in the Spanish
  interface. A divergent integral names where it diverges: `int(1/(t - sin(t)), t, 0, 1)` says
  "the integral diverges at t = 0".

### Fixed

- The LaTeX, MathML and LibreOffice forms of a name ending in `_`, such as the index of the
  library's `fourier`, no longer hold an empty subscript, which broke the formula in LibreOffice.
- `Ctrl+C` copies the highlighted entry in the window: the key did not reach the application.
- A root in a denominator written as a power, such as `x^(-1/2)`, needs `x /= 0`: `solve` warns of it
  when `x` is a parameter.
- An order between values that are not real, such as `x + i > i`, is false and has no solutions.
- A definite integral that leaves the reals has its complex value, with a warning in the real
  domain: `int(sqrt(x^2 - 1), x, 0, 2)`. Some gave a wrong value.
- The antiderivative of `sqrt(x^3)` also holds for negative `x`.
- `solve` lists no false roots for `ln(a*x) + ln(x) = 1` with `a` positive.
- A conditional answer such as `int(ln(floor(x)), x)` no longer warns of an undefined case that
  its condition excludes.
- Copy as MathML copies a declaration, such as `p :∈ Real (0, ∞)`.
- Copy as LaTeX and the LaTeX export write the subscripts of a function name: `Z_rlc(R)` is Z
  with the subscript rlc.
- Copy as MathML declares the MathML namespace, so LibreOffice Math's "Import MathML from
  Clipboard" no longer imports an empty formula.

## 1.4.0 — 2026-12-31

### Added

- A Spanish interface: menus, commands, the palette, forms, messages, errors, the engine's notes
  and warnings, every help page, the demos and the library's descriptions and comments. File ▸
  Preferences has a Language setting: Auto (the default, which follows the system), English US or
  Spanish ES. Input syntax, function and constant names, library names, the MCP server and errors
  from the underlying maths library are in English.

### Changed

- A sum or product whose closed form holds only under a condition answers `piecewise`, keeping the
  sum or product itself for the other case: `sum(k*k!, k, m, n)` is `(n+1)! - m!` where `m >= 0`.
  A declaration that settles the condition gives the plain form.
- A numeric value that cannot be vouched for in an integral, as with `int(atanh(x)/x, x, 0, 1)`,
  is reported as such, with the advice to rewrite the integrand.
- `symplex` is updated to 0.61.0.

### Fixed

- A numeric integral counts every narrow part of its integrand, such as two Gaussian peaks far
  apart.
- A limit through a possible pole carries its condition: `lim(gamma(k+x), x, 0)`, with `k` declared
  an integer, holds where `k > 0`.
- A definite integral whose declared signs rule out a zero of the denominator answers plainly:
  with `a` and `b` positive, `int(1/(a*x + b*(1-x))^2, x, 0, 1)` is `1/(a*b)`.
- `solve` lists the roots of a polynomial of very high degree, such as `x^3000 + x + 1 = 0`.

## 1.3.2 — 2026-12-30

### Added

- The double factorial `n!!`. Write `(n!)!` for the factorial of a factorial.
- Bessel functions of the first kind, `BesselJ(n, z)`, which the library's `bessel_j` uses. Half
  orders up to ±21/2 have their `sin` and `cos` form.
- The constants `eulergamma` (also `EulerGamma` and `euler_gamma`, shown γ) and `catalanconstant`
  (also `Catalan`, shown G). These are reserved names: a saved session that defines one of them
  does not open.

### Changed

- Logarithms of constants are written in one normal form by Simplify, Solve, General solve and
  inequalities: `ln(9)/2` is `ln(3)`, and `solve e^(2x) = 9` answers `x = ln(3)`. The Logarithm
  Expand mode splits `ln(12)` into `2 ln(2) + ln(3)`.
- Simplify resolves `abs` of a constant of known sign: `abs(pi - 4)` is `4 - pi`.
- Simplify and Expand evaluate integer powers of complex numbers with surds:
  `(-1/2 + sqrt(3)/2 i)^12` is `1`.
- Quotients of related exponentials cancel in Simplify and Factor: `(e^(2x)-1)/(e^x-1)` is
  `e^x + 1`.
- Expand distributes powers of products above 10.
- A golden ratio in a result is written `(1 + sqrt(5))/2`.

### Fixed

- Exponential and hyperbolic equations give all their complex solutions, as families in `@n1`:
  `e^x = 1` answered only `x = 0`. With the real domain, `e^(x+i) = 1` has no solution.
- The derivative of a `piecewise` checks each breakpoint by its one-sided limits:
  `diff(piecewise(-x, x < 0, x), x)` is `nan` at 0.
- `bessel_j` gives right values at half orders. A session that loaded the old definition keeps it
  until the entry is removed and the topic is loaded again.
- Sums and products over `element`, `fibonacci` and `iterate` terms are evaluated over integer
  limits, and otherwise stay unevaluated where they failed with an error.

## 1.3.1 — 2026-12-29

### Fixed

- `solve` and General solve leave out a solution at which the typed equation is undefined, even
  when the terms that say so cancel: `x + 1/(x-1) = 1 + 1/(x-1)` has no solution, where it answered
  `x = 1`. The reply counts what is left out.
- With the unknown declared real, or narrower, the equation is read over the reals: `ln(x) = ln(2x+1)`
  has no solution, and `sqrt(3x+4) + sqrt(x-4) = 2 sqrt(x)` answers only `x = 4`. An unknown with no
  declaration keeps its complex solutions.
- An inequality keeps the domain of its terms: `x/x > 0` answers `x < 0` and `x > 0`, and
  `sqrt(x) - sqrt(x) >= 0` answers `x >= 0`.
- An equation that is an identity says where it holds: `x/x = 1` answers
  `x = piecewise(@1, @1 /= 0)`, and `ln(x) - ln(x) = 0`, with `x` declared real, answers `x > 0`.
- An identity with a declared range answers within it, `coth` and `csch` poles and a logarithm base of 1
  count as undefined, and an answer in the parameters says when its domain could not be checked.
- Words that read as products are warned about: `range(x^3)` and other runs of four or more letters
  before `(`, `ilog`, `nsolve`, `rsolve`, and `and`, `or`, `xor`, `not` between operands.
- A command written inside an expression keeps its warnings: `simplify(solve([a x+y=1, x+a y=1], [x,y]))`
  says "check a = 1 separately" as Solve does, and `solve`, `vector`, `iterate`, `iterates`,
  `maximize` and `minimize` no longer drop the warning of a divergent integral.
- `solve` and General solve name the parameter values at which every value of the unknown is a
  solution: `a x^2 = a` answers `x = 1` and `x = -1` with "check a = 0 separately", and so do
  `a e^x = 0` (no solutions) and `a sin(x) = a`.
- A call left unevaluated over an argument of the wrong kind says why: `abs([3, 4])` warns that
  `abs` takes a number and that the length of a vector is `norm`, and `vector`, `iterate` and
  `iterates` name a bound or count that cannot work.
- The functions page of the help gives its signatures the same column width as the library page.
- A plot of an equation in `y` alone is horizontal: `2y = 6` draws the line `y = 3`, not `x = 3`,
  and `y^2 = 4` the lines `y = -2` and `y = 2`.
- A definition of `x` no longer rewrites the roots of a polynomial in `x`: with `x := 3`,
  `x = RootOf(x^5+3x-5, 4)` keeps its polynomial.
- `solve`, General solve, inequalities and systems say where their answer holds when a parameter
  must not take some value and the answer does not show it: `x/a = 1` answers `x = a` with
  "holds only where a /= 0". They no longer ask to check a value at which the equation is
  undefined.
- When `solve` shows an equation or inequality back unsolved, it says so, and that this does not
  mean there are no solutions.
- `approximate`, and the decimal precisions, give numbers for the `RootOf` roots of a polynomial
  without parameters, and results holding `RootOf` or `Atan2` can be worked with again.
- `check` combines fractions before it gives up: `(x^2-y^2)/(x-y) = x+y` and
  `1/x + 1/y = (x+y)/(x*y)` answer `true`, and `>=`, `<=` and `≠` agree with `=`.

## 1.3.0 — 2026-12-28

### Added

- `solve` takes systems of inequalities and chains. In one unknown it answers where all hold, as in
  `solve(1 < x^2 < 4)` or `[x^2 > 1, x < 5]`. A linear system in several unknowns answers its corner
  points, and says whether the region is bounded, which corners a strict inequality leaves out and
  which inequalities are superfluous.
- `A . [x, y] <= b` and other relations between lists of equal length hold element by element.
- `maximize(f, constraints)` and `minimize(f, constraints)` for linear programming. Their names are
  reserved.
- Plot shades the region of an inequality, a chain or a list of them, with strict boundaries dashed.
  A list with one equation and some inequalities draws the part of the curve where they hold.
- A linear system with a parameter that has no solution in general says where it has one:
  `[x+y=1, x-y=1, 2x+y=a]` answers "No solutions found" with "check a = 2 separately". With several
  parameters the warning gives the condition.
- A linear system with a solution warns about a parameter value the answer does not show:
  `[a x+y=1, x+a y=1]` answers `x = y = 1/(a+1)` with "check a = 1 separately", where the
  solutions are a whole line.
- A definite integral that diverges says so, and where: `int(1/x, x, -1, 1)` warns "the integral
  diverges at x = 0 (inf - inf)".
- A name subscripted with the index of a `sum`, `prod`, `vector` or `lim` is warned about:
  `sum(a_k x^k, k, 0, 2)` says that `a_k` is one name, the same for every `k`.
- A name called like a function that is none is warned about: `int(f(x), x)`, with `f` undefined,
  says that `f(x)` is a product. A call with several arguments, as in `f(x, y)`, says how to
  define the function.

### Changed

- A divergent definite integral answers `inf` or `-inf` whenever every infinite part has the same
  sign, also over poles inside the interval and over both tails: `int(1/x^2, x, -1, 1)` and
  `int(x^2, x, -inf, inf)` are `inf`.

- A function called with a value, such as `g(2)` or `s(x+1)`, no longer writes it over the variable
  of a `diff`, `sum`, `lim`, `solve` and the like inside the body. With `g(x) := diff(x^3, x)`,
  `g(2)` is `12`, not `diff(8, 2)`; with `s(x) := sum(x^2, x, 1, 3)`, `s(5)` is `14`. A name as the
  argument works as before.
- `solve` and `check` evaluate `iterate`.
- The MCP `plot` asks to `simplify` a derivative, integral, sum or the like first, instead of
  naming the part it cannot draw.
- A `solve` inside an expression keeps its warnings and what a declaration leaves out:
  `simplify(solve(sin(x) = 1/2, x))` says that only the principal solutions are listed.
- A call of `fit` says that `fit_line` and `fit_poly` are in Library ▸ Statistics ▸ Regression.

### Fixed

- `iterate`, `iterates` and `vector` keep the call as typed when a `diff`, `taylor` or indefinite
  `int` on their variable cannot be evaluated: `iterate(int(x^x, x), x, 3, 1)` answered
  `int(x^x, x)`, without the `3`.
- A constant factor no longer turns a divergent integral into a number: `int(a/x^2, x, -1, 1)`
  answered `-(2a)`. It stays unevaluated with a warning.
- The logarithm of an exact power of its base is the exponent for large numbers too:
  `log(10^100, 10)` stayed `ln(10000…)/ln(10)`.
- `solve` answers trigonometric equations such as
  `4 cos(x)^4 - 4 cos(x)^2 + 2 sin(x)^2 + 2 cos(x)^2 + 1 = 0` instead of giving an internal error.
- An unbounded `maximize` or `minimize` lists its unknowns, so a parameter taken for one of them
  shows.
- General solve keeps an equation such as `sin(x)^3 + cos(x) = 1/3` unsolved, and says that
  its solutions in an interval are not known, instead of giving an internal error.
- General solve says "No solutions found" for a periodic equation with complex roots only, such as
  `cos(x)^2 + 1 = 0` over the reals: the answer was empty.
- Approximate says that an integral diverges instead of giving an internal error text, and the
  approximate and mixed precision modes keep such an integral with its warning.

## 1.2.1 — 2026-12-26

### Added

- `rank`, `nullspace`, `row_reduce` and `eigenvectors` warn when their answer is the one for
  general parameter values: `rank([[1,1],[1,a]])` is `2`, with "check a = 1 separately". With
  several parameters the warning gives the condition, as in "it can differ only where
  a*b - 1 = 0", and for large matrices or many parameters it says that special values can differ.
- A number glued to a variable, as in `x0`, is warned about: "did you mean a subscript `x_0`?".
  It still reads as `x*0`. The warning shows under the author line, on the status line and in MCP
  replies.
- A function of the library that is not loaded, as in `mean([1,3,2])`, is named with the topic to
  load it from.
- Warnings for a result that is `±∞` or `?` (as in `1/0` and `0/0`), for a definite integral that
  stays unevaluated because the integrand is not defined inside the interval, and for a principal
  root where a real one exists, as in `(-8)^(1/3)`.
- `arcsin`, `arccos`, `arctan` and the other `arc…` and `ar…` spellings of the inverse functions.
  `sen(x)`, `tg(x)` and `ctg(x)` are read as `sin`, `tan` and `cot` unless you define them.
- `m².v` is a product. The errors for `log10(x)`, `log2(x)` and `2.v` say what to write (for
  every such dot, as in `[m^2.v, m^3.v]`). In
  word mode, where `log10(x)` is a product, a warning says it.

### Changed

- `comb` with a variable is a binomial coefficient to the engine: with `n` declared a
  non-negative integer, `sum(comb(n,k), k, 0, n)` is `2^n`, and the sums of `k*comb(n,k)` and
  `comb(n,k)^2` have closed forms too.
- Approximate, and the mixed and approximate precision modes, value `mod`, `comb` and `perm` of
  numbers that are not integers: `mod(pi, 2)` is `1.141592654` and `comb(sqrt(2), 2)` is
  `0.2928932188`. In mixed precision a value
  that is rational keeps the call, as in `mod(7/2, 2)`. A `comb` or `perm` that takes more than 1000 factors is kept as a call.
- `perm` of a rational number with a whole `k` evaluates, as `comb` does: `perm(3/2, 2)` is `3/4`.

### Fixed

- `check` no longer compares infinities as values: `inf = inf + 1`, `1/0 = -1/0` and
  `sec(pi/2) = csc(0)` answered `true`, and are now undecided, "both sides are infinite".
  `inf = -inf` and an infinity against a number stay `false`.
- A `piecewise` condition with an undefined side, such as `0/0 = 0/0`, is decided by no command.
  `check(piecewise(1, 0/0 = 0/0, 2) = 2)` answered `true`, `int` and `sum` took one of the cases,
  and Approximate and Expand dropped or rewrote the condition. `solve` and the matrix functions decided
  it too: `solve(x = piecewise(1, 0/0 = 0/0, 2))` gave `x = 2`.
- Arithmetic on a matrix or vector `piecewise` answers, as in
  `piecewise([[1,2],[3,4]], 1=1) . [1,1]`, instead of `matrices have no symplex tree`. With a
  condition that cannot be decided it stays as typed, `check` says "could not decide" and `solve`
  says that it cannot evaluate the matrix.
- A `sum` or `prod` over a `rank` or another of these matrix functions takes each value of the
  index on its own: `sum(rank([[k,1],[1,1]]), k, 1, 3)` is `5`, not `6`. With limits that are not
  whole numbers, or more than 1000 terms, it stays as typed.
- `element` with indices from two nested `vector` lists builds the matrix. Both were known issues
  since 1.1.1.
- `gcd` or `lcm` of numbers that are not integers is kept as a call, instead of the error
  `cannot evaluate function 'gcd'`.
- `sum` and `prod` evaluate the `comb`, `perm`, `gcd` and `mod` terms they produce:
  `sum(comb(5,k), k, 0, 2)` is `16`.
- The minus sign in a declared interval such as `(-inf, 0)` is drawn as a sign, without the space of
  a subtraction.

## 1.2.0 — 2026-12-25

### Changed

- **Definitions and declarations apply to the entries below them.** The nearest one above an entry
  counts, for every kind: a domain, a constant, a function, a vector or a matrix. Move an entry below
  one with `Alt+↓` and the next command on it uses it. Results already in the session stay as they
  are. In an existing session, a name defined again at the end no longer changes what a command on
  an older entry gives: move the entry below the new definition, or type it again. Over MCP the
  last definition or declaration of a name is the one used, for every call.
- **Solve leaves out the solutions outside the declaration of the unknown** and says how many: with
  `x :∈ Real (0, inf)`, `x^2 = 4` gives `x = 2`. This covers ranges, integers, systems and
  `solve(eq, x)` inside an expression, and `x :∈ Real` leaves out complex solutions. A solution that
  cannot be decided stays, with a warning. An unknown with no declaration keeps every solution.
- An inequality is solved inside the declared range, both ends included: with `x` in `(0, 3)`,
  `x^2 > 1` gives `1 < x < 3`.
- General solve with no limits lists the solutions in the declared range when it has two finite
  ends, and leaves out the ones outside the declaration when limits are given.
- `check` decides `<`, `<=`, `>`, `>=` and `/=` with variables when the declarations prove them, as
  in `x > 0` with `x` declared in `(1, inf)`. `x^2 >= 0` is true for a real `x`. An equation with no
  solution in the declared range is false, as in `x = 5` with `x` in `(1, 3)`, and so is
  `sin(x) = 2` for a real `x`.
- A plot draws a curve only where its variables are in their declared ranges, and the legend shows
  the range: `x^3, x < 0`. A curve keeps the range it was plotted with.
- A declaration replaces the `assumptions` a session file has for the same name; the two are not
  combined.

## 1.1.2 — 2026-12-24

### Added

- Matrix functions `rank`, `nullspace`, `adjugate`, `minor`, `cofactor` and `eigenvectors`, and
  `rref` as a spelling of `row_reduce`. Eigenvectors, Rank, Null space and Adjugate are in the
  Matrix menu.
- Their names, `rref` and `eigenvects` included, are reserved. A saved entry that defines one of
  them, or uses one as a variable, is asked about when the session is opened.
- `solve` and `solve_general` refuse an unknown inside `rank`, `nullspace`, `row_reduce` or
  `eigenvectors`, whose value is the one for general parameters.
- `check` answers "could not decide" for a relation with a parameter inside one of these.

### Fixed

- The variable of a definite integral, a sum, a product, a limit or a `vector` list no longer takes
  the range declared for its name: with `x` declared positive, `int(abs(x), x, -1, 1)` is `1`, not
  `0`, and `sum(abs(x), x, -2, 2)` is `6`.
- A matrix times a vector stays a vector in a longer product: `M . v . w` and `M . v . M`
  answer instead of failing with a shape error.
- `check` compares vectors and matrices of different shapes (`[1,2] = [1,2,3]` is false), decides
  `/=` between them, and no longer answers them with an internal error. A relation whose shapes
  are not known says "could not decide", and `<`, `>`, `<=` and `>=` refuse lists in plain words.
- `comb(n, k)` evaluates when `k` is close to `n`, as in `comb(2000, 1999)`.
- Saving to a bare file name syncs the directory too.
- `mod`, `gcd`, `lcm`, `comb`, `perm` and the index arguments of `element` and `identity_matrix`
  evaluate an argument that holds a constant, as in `gcd(60*sin(pi/6), 45)`, and in degree mode
  one with an angle, as in `gcd(60*sin(30), 45)`.
- In degree mode, Approximate reads angles as degrees also where a value has no decimal form:
  `(abs(sin(pi)+i)-1)/0` answers `zoo`, and a `comb` of such an angle evaluates.

### Changed

- `det`, `trace` and `eigenvalues` of a matrix that is not square say so in the same words as
  the other square-matrix functions.
- `check` answers "undefined" when a side is undefined, so `0/0 = 0/0` is no longer true, and
  `simplify` leaves a `piecewise` with such a condition as typed.
- A matrix times a vector no longer acts as a column, so `M . v . [[1,1]]` is a shape error. For
  the outer product, write the column as a matrix: `[[1],[2]] . [[1,1]]`.

One case of a 1.1.1 known issue changes: a `check` that compares a `piecewise` with list values
directly, as in `check(piecewise([1,2], 1=1) = [1,2])`, says "could not decide". Arithmetic on
such a `piecewise` still shows the internal error.

## 1.1.1 — 2026-12-22

### Fixed

- A name passed to a defined function is not captured by the index of a `sum`, `prod` or
  `vector` in its body: with `h(p) := vector(r+p, r, 3)`, `h(r)` gave `[2, 4, 6]`.
- `solve`, `solve_general`, `factor`, `expand` and `check` evaluate matrix products, matrix
  functions and, where they apply, integrals and `vector(…)` lists before working, so
  `solve([[1,0],[0,1]] . [x,y] = [1,2])` and `solve(det([[k,1],[1,1]]) = 0)` answer.
- `solve` takes an equation between two matrices, and `check` compares matrices and vectors
  entry by entry.
- `det` of a matrix whose rows are computed (`[[1,0]*2, [0,1]]`), also through a definition, and
  `det` inside a `vector(…)` list.
- A vector or matrix divided by a number evaluates.
- `piecewise` with vector or matrix values no longer answers with an internal error.
- `solve` for a name that the equation does not hold says so instead of "No solutions found".
- MCP: `solve` and `solve_general` read a Greek letter as a variable name (`α` is `alpha`).
- A system of equations that cannot be solved says so without internal names.
- Without named unknowns, a vector or matrix equation solves for every name written in it, also
  one whose coefficients are all zero, and the Solve form leaves its Variables field empty for
  such an equation.
- MCP: a window that is minimized or covered answers calls at once instead of when it is shown
  again (a screenshot still waits for that), and closing it asks about unsaved changes.

### Changed

- The index of a `sum`, `prod` or `vector` in a definition is renamed when an argument holds its
  name. A definition that relied on the caller's variable being that index behaves differently.
- `eigenvalues` lists a repeated eigenvalue as many times as its multiplicity.
- `lambda` is a known name in character mode, as `alpha` and `mu` are: it is λ, not the product
  `l·a·m·b·d·a`.
- New built-in `charpoly(M)` and `charpoly(M, x)`: the characteristic polynomial
  `det(M - x*I)`, with `x` equal to `w` when left out.

### Known issues

Neither is new in 1.1.1. Both show an error such as `matrices have no symplex tree`.

- `check`, `expand`, `factor` and `solve` do not take a `piecewise` with vector or matrix values,
  as in `check(piecewise([[1,2],[3,4]], 1=1) . [1,1] = [3,7])`. Workaround: simplify the
  `piecewise` first and use the result.
- Vector or matrix arithmetic on a row of `element` calls fails inside two further `vector(…)`
  lists, as in `vector(vector(vector(element(A,r,k), k, 2) . [c,1], c, 2), r, 2)` with a
  matrix `A`. Workaround: write one of the outer lists out entry by entry.

## 1.1.0 — 2026-12-22

### New

- **Library**: a new menu (`Alt+L`) with ready-made, tested definitions by topic — geometry,
  calculus, differential equations, vectors, statistics, physics, numbers and finance. Picking a
  topic adds its constants and functions to the session as ordinary entries, as one undo step.
  Help ▸ Library lists them all, and the new MCP tool `library` lists and loads topics. See
  [docs/library-format.md](docs/library-format.md).
- **Comments**: type a line that starts with `"` to add text between the entries. A comment is
  one paragraph with `**bold**`, `*italic*`, `# ` and `## ` sizes, `->centered<-` text and `#n`
  links to other entries; a click on a link, or `Enter` on the comment, jumps to it (`Tab` and
  `Shift+Tab` choose the link). Links follow their entries when others move or are deleted. A `*`
  formats only where it touches its word, so a multiplication such as `6*x` stays plain.
  `F2` edits a comment in the author line, MCP `append` creates comments the same way (the MCP
  instructions describe them and, with the window open, encourage the client to comment its
  work), and Copy
  and Export LaTeX keep the markup. See [docs/input-syntax.md](docs/input-syntax.md) §10.
- **Move entry up / down** (`Alt+Up`, `Alt+Down`, Edit menu): puts an entry in another place.
- **Files with unreadable parts open**: when an entry, a command option or a plot curve of a
  session file cannot be read, for example after a hand edit, or because a later version reserves
  a name that the session defines, Open lists what failed and asks: Keep as comments, Ignore or
  Cancel. The file on disk changes only when you save. In 1.0 one such part refuses the whole
  file, and MCP `open` still does. See [docs/file-format.md](docs/file-format.md).
- **Guided demos**: Help ▸ Demos lists the seven demos bundled in the binary — Algebra,
  Arithmetic, Calculus, Comments, Functions, Matrix, Trigonometry — and plays the chosen one into the
  current session. The playback panel is a choice row of Next, All and Stop — Next selected at
  the start — with underlined mnemonics: `Tab`/`Shift+Tab` move the selection, `Enter`
  activates the selected control, and `N`, `A`, `S` (or `Esc`) select and activate their
  control directly. Demo
  steps enter ordinary entries and run ordinary commands on them (a step whose input starts
  with `"` adds a comment, as in the author line), and what they create stays in
  the session, undoable and saveable. While a demo plays, the Demos submenu is greyed and the
  menu stays usable. The authoring format is described in
  [docs/demo-format.md](docs/demo-format.md), the remaining capability gaps in
  [docs/demo-gaps.md](docs/demo-gaps.md).
- **General solve** (`G`, Algebra ▸ General solve…, MCP `solve_general`): every solution of a
  periodic equation, as families such as `x = 2*pi*@n1 + pi/6`. With a lower and an upper limit
  it lists the solutions in that interval instead.
- **Integer parameters**: `@n1`, `@n2`, … stand for any integer and can be typed, so
  `sin(pi/6 + 2*pi*@n1)` simplifies to `1/2`. Version 1.0 does not open an entry that holds one.

### Changed

- **Solve** of a periodic equation warns that only its principal solutions are listed. Its
  answers are the same; the MCP `solve` reply gains a `warning:` line for such an equation.

### Fixed

- **Solve and General solve** answer equations such as `sin(2*pi*x) = cos(pi*x)` and
  `sin(x*deg) = cos(x*deg)` in radian mode.
- **Check** answers `true` for more multiple-angle identities, such as
  `sin(4*x) = (4*sin(x) - 8*sin(x)^3)*cos(x)`.
- A command or a trailing `=` whose result typing would refuse, such as Substitute putting a
  relation inside a function, says so and adds no entry, so a saved session loads again.
- **Lists** that mix numbers and lists, have unequal rows or hold equations in rows are read as
  lists. A session holding one, which could be saved but not opened again, opens, and Simplify
  no longer answers an internal error for it. Such a list can also be typed, so a mistyped
  matrix is not reported on entry, only by an operation such as `det` that needs a matrix,
  which says that it is not one. A matrix cell cannot be an equation.
- **Approximate** simplifies first when it cannot evaluate an expression directly, so vectors,
  dot products and derivatives have a decimal value.
- **Solve, General solve, Check, Expand and Factor** accept a component of a vector, such as
  `element(projectile(v, theta, g, t), 2) = 0`.
- **Plot** (`P`) simplifies what it cannot draw, such as `diff(x^2, x)`, before refusing it.
- A defined variable no longer breaks a function that binds that name: with `x := 3`,
  a tangent-line helper still differentiates in `x`.
- Declaring an `@` name, such as `@1`, no longer makes every later evaluation of the session fail.
- An MCP `reset` while a form is open in the window no longer leaves the window in Form mode with
  no form.
- **Angles in degrees**: results are written in degrees, so they can be used again. `sin(20)` no
  longer becomes `sin(pi/9)`, whose value in degrees is another number, and derivatives and
  integrals of trigonometric functions are no longer wrong. Equations and Trigonometry Expand
  handle multiples of an angle, such as `sin(2*x) = cos(x)`, as in radians, when the variable
  occurs only inside the angles and has no declared bound and is not declared an integer.
- **Inverse trigonometric functions** answer in degrees in degree mode, also in plots:
  `asin(1/2)` is `30` (1.0 answers `pi/6`). Results such as `sin(pi*x/180)` that 1.0 saved in a
  degree session are read as they are written.
- **Open, New and MCP `reset`** clear the undo history, and a save that finishes after the
  session was replaced is ignored.
- **A result** records the settings its job ran with, also when they changed while it ran.
- **Forms** stay open when a required field is blank, and the answer of a parametric plot waits
  for an open form.
- **Substitute** on a selected part refuses a target other than that part.
- **Plots**: tracing refuses discrete curves.
- **Parser**: very long chains of `/` or very large inputs are refused instead of exhausting
  resources, a relation in an exponent is rejected, `chi(…)` is the function call
  in character mode too, and huge decimal exponents are written compactly.

## 1.0.1 — 2026-12-18

Bug fixes in the engine's definition expansion and innermost-first evaluation order.

### Fixed

- **Innermost first** no longer sends a binder body (derivative, integral, sum, …) as a
  standalone sub-request: the sub-request carried the definitions but not the enclosing binder,
  so a definition of the bound variable expanded inside the body and silently changed the
  answer. A binder is now sent as one request with its body; the parts around it, and its
  bounds, still reduce first.
- **Definitions** no longer expand inside a `solve` with a vector of unknowns: the binder walk
  now recognizes every bound name, not just a single symbol.
- **Innermost first** keeps the warnings a sub-expression raised (for example the singularity
  caveat of a definite integral) instead of dropping them when the sub-result replaces the node.
- **Definitions** refuse an expansion that visits too many nodes (`TooLarge`), so diamond
  definitions (`a1 := x + x`, `a2 := a1 + a1`, …) can no longer exhaust memory.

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
