# Wester's computer algebra problems

Michael Wester's review of computer algebra systems is a list of problems across the whole field.
AkinoCAS runs them, as written in SymPy's
[`test_wester.py`](https://github.com/sympy/sympy/blob/master/sympy/utilities/tests/test_wester.py),
through its headless MCP server with the real engine. Passing all of them is not a goal: the
survey shows what AkinoCAS can do and what changes from one version to the next.

## Results

The development version after AkinoCAS 1.3.1, with `symplex` 0.60.1, answers **185 of 393 problems (47%)**: 162 as typed and 23
after rewording.

| Section | Problems | Pass | Reworded | Partly | Unevaluated | Error | Wrong | Missing |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| B. Sets | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| C. Numbers | 24 | 15 | 0 | 2 | 5 | 0 | 0 | 2 |
| D. Numerical analysis | 13 | 3 | 0 | 0 | 0 | 1 | 0 | 9 |
| F. Combinatorics | 9 | 2 | 1 | 0 | 2 | 0 | 0 | 4 |
| G. Number theory | 10 | 1 | 0 | 3 | 2 | 0 | 0 | 4 |
| H. Algebra | 33 | 14 | 0 | 1 | 10 | 1 | 0 | 7 |
| I. Trigonometry | 12 | 7 | 0 | 1 | 3 | 1 | 0 | 0 |
| J. Special functions | 18 | 5 | 1 | 0 | 5 | 1 | 0 | 6 |
| K. Complex numbers | 10 | 7 | 0 | 1 | 1 | 0 | 0 | 1 |
| L. Zero equivalence | 9 | 2 | 3 | 0 | 4 | 0 | 0 | 0 |
| M. Equations | 37 | 19 | 2 | 2 | 14 | 0 | 0 | 0 |
| N. Inequalities | 17 | 8 | 3 | 0 | 5 | 0 | 0 | 1 |
| O. Vector analysis | 6 | 2 | 2 | 0 | 1 | 0 | 0 | 1 |
| P. Matrices | 45 | 21 | 3 | 0 | 8 | 1 | 0 | 12 |
| R. Sums | 23 | 5 | 0 | 0 | 11 | 3 | 0 | 4 |
| S. Products | 10 | 4 | 0 | 1 | 5 | 0 | 0 | 0 |
| T. Limits | 14 | 10 | 0 | 0 | 2 | 1 | 0 | 1 |
| U. Differential calculus | 14 | 3 | 5 | 0 | 1 | 1 | 0 | 4 |
| V. Indefinite integrals | 16 | 13 | 0 | 0 | 2 | 0 | 0 | 1 |
| W. Definite integrals | 28 | 12 | 0 | 0 | 14 | 0 | 0 | 2 |
| X. Series | 22 | 8 | 1 | 1 | 6 | 0 | 0 | 6 |
| Y. Transforms | 13 | 1 | 1 | 0 | 3 | 0 | 0 | 8 |
| Z. Recurrences and differential equations | 6 | 0 | 1 | 0 | 0 | 0 | 0 | 5 |
| **All** | **393** | **162** | **23** | **12** | **104** | **10** | **0** | **82** |

- **Pass**: the answer is correct for the input a user would type.
- **Reworded**: it is correct only for an input the user has to work out, such as a determinant in
  place of a wedge product.
- **Partly**: a correct value left unsimplified, an incomplete answer, or one given as `RootOf`.
- **Unevaluated**: the input comes back unsolved.
- **Error**: an error or more than 10 seconds.
- **Missing**: AkinoCAS has no notation or command for the question.

Three problems (U15 to U17) state nothing to solve and are not counted.

## What works

Determinants, rank, null space, row reduction, eigenvalues and eigenvectors; most indefinite
integrals and limits; arithmetic with complex numbers; the complex solution families of exponential and hyperbolic
equations; big integers, number bases and factoring;
inequalities in one unknown; continued fractions of numbers.

## What is missing

- **Transforms and recurrences**: inverse Laplace, Fourier, Mellin and z-transforms; a solver for
  recurrences and for differential equations.
- **Number theory and combinatorics**: primes, totient, partitions, Stirling numbers, modular
  arithmetic.
- **Matrices**: block matrices, norms, LU and singular value decompositions, Jordan and Smith
  forms, generalized eigenvectors.
- **Special functions**: hypergeometric, polylogarithm, Jacobi elliptic, associated Legendre.
- **Algebra**: resultants, factorization modulo a prime, symbols that do not commute.
- **Notation**: sets, undefined functions such as `f(g(t))`.
- **Other**: FORTRAN and C export, interval arithmetic, splines, Padé approximants, series
  reversion.

## What fails

- **Unevaluated**: many definite integrals, symbolic and infinite sums and products, harder
  equations, polynomial `gcd`, functions of a matrix, and denesting of cube and fifth roots.
- **Wrong answers**: none among the recorded replies.
- **Errors**: some limits and sums end in `opaque node "EulerGamma"`, solving for `f(x)` in an
  internal engine error, and some sums over vector elements or `fibonacci` in
  `vectors have no symplex tree`.

## Where the answers differ from SymPy's

The expected answer is not SymPy's where that one is inconsistent with its own problem or comment:
K3, L9, R23, W10 and Y12, and U2 and U3, where SymPy gives the derivative a value at a point where
the function has none: AkinoCAS replies `nan` there. For P21 it is `det(m - x*I)`, the sign
convention of `charpoly`.
The survey covers SymPy's version of the list, which has no problems for sections A, E and Q and
leaves out some in G, K and O.

## Running it

```sh
just wester            # the whole survey, under a minute
just wester-window 3   # one window, 3 seconds on each case
```

`just ci` does not run it. The cases are in `crates/acas-app/tests/wester/`, and each recorded
reply is compared as exact text, so a change in the order of terms also fails the run. Read each
change before calling it a regression or a fix.

- A case that records a failure has a `known` field. When its reply becomes correct, delete
  `known`; a reply that is correct but written differently also needs a new `expect`.
- A `missing` case runs nothing. A new function or command needs its case written with it.
- After updating the cases, update the table and the lists on this page.
