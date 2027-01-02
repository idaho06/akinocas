//! The help pane's model: which page the pane shows, how it scrolls, and the pages as
//! data the app draws. The key pages are built by `acas_keys::help::page` from the registry and
//! the effective key map, so a keymap rebind shows; the syntax page is static text,
//! [`syntax_page`], with a rule id per example. The `Keys in AUTHOR mode`
//! page appends [`author_sections`]: how to define and declare, the reserved names and the
//! built-in functions.
//! The functions page, [`functions_page`], lists every built-in function and constant, one row
//! each with a signature, a sentence and an example. The library page, [`library_page`], is
//! built from the embedded library catalog, so it lists exactly what the Library menu loads.

use acas_expr::names::CONSTANTS;

use acas_i18n::Lang;

use crate::library::{Item, Library, area_in};
use crate::spec::Mode;
use crate::update::{enter_mode, leave_mode};

/// The page the help pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpKind {
    /// `F1`: the keys of the mode help was opened from.
    Context(Mode),
    /// `?`: every key, grouped by mode.
    Keys,
    /// Help ▸ Input syntax: the syntax reference.
    Syntax,
    /// Help ▸ Functions: the built-in functions.
    Functions,
    /// Help ▸ Library: the definitions of the Library menu's topics.
    Library,
}

/// A scroll step of the help pane ([`crate::Effect::ScrollHelp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpScroll {
    /// `↑`: one line up.
    LineUp,
    /// `↓`: one line down.
    LineDown,
    /// `PgUp`: one pane height up.
    PageUp,
    /// `PgDn`: one pane height down.
    PageDown,
}

/// One page of help: a title and its sections, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpPage {
    /// The page's title.
    pub title: String,
    /// The sections, in order.
    pub sections: Vec<HelpSection>,
}

/// A section of a help page: a heading, what it is about and its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpSection {
    /// The section's heading.
    pub heading: String,
    /// A line under the heading; empty for a section that has none.
    pub description: String,
    /// The rows, in order.
    pub rows: Vec<HelpRow>,
}

/// One row of a help section. On a key page: the keys (`S`, `F9, +`), the command's name and
/// its description. On the syntax page: an input example, what it means, and its rule id,
/// or an empty string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    /// The keys, or the typed example.
    pub keys: String,
    /// The command's name, or the meaning of the example.
    pub label: String,
    /// The command's description, or the rule id.
    pub detail: String,
}

/// One row of a help table: `(the keys or typed example, the label or meaning, the detail)`.
type TableRow = (&'static str, &'static str, &'static str);

/// One section of a help table: `(heading, rows)`.
type TableSection = (&'static str, &'static [TableRow]);

/// The heading of the functions page's constants section; [`built_in_functions_section`]
/// skips that section, so the heading lives in one place.
const CONSTANTS_HEADING: &str = "Constants";

/// The page a `(heading, rows)` table builds: each row's three strings become the owned
/// fields of a [`HelpRow`].
fn table_page(title: &str, sections: &[TableSection]) -> HelpPage {
    HelpPage {
        title: title.to_string(),
        sections: sections
            .iter()
            .map(|(heading, rows)| HelpSection {
                heading: heading.to_string(),
                description: String::new(),
                rows: rows
                    .iter()
                    .map(|&(keys, label, detail)| HelpRow {
                        keys: keys.to_string(),
                        label: label.to_string(),
                        detail: detail.to_string(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The syntax reference page: each row is `(example as typed, what it means, the rule id)`,
/// the rule id empty when no rule names the example. Every example parses in the default
/// (character mode) context, a trailing `=` through `parse_input`.
pub fn syntax_page() -> HelpPage {
    #[rustfmt::skip]
    const SECTIONS: &[TableSection] = &[
        ("Numbers and names", &[
            ("123", "An integer.", "L2"),
            ("1.5", "A decimal is exact: 3/2.", "L2a"),
            ("1.5e3", "Scientific notation: 1500.", "L2"),
            ("0ff", "With the input base 16 (Session ▸ Radix…): the number 255; a number starts with a digit, a name with a letter.", "L2c"),
            ("x_1", "One name with a subscript; a name with `_` is never split.", "N3"),
            ("2xy", "Character mode splits a run of letters: 2·x·y. A word splits too, but `and` and `or` are operators.", "N2"),
            ("xtg(x)", "In character mode a spelling before `(` ends a longer letter run: x·tan(x); without `(` the letters stay letters, tg = t·g.", "N6"),
            ("x2", "Digits after a letter are a number factor: x·2.", "N4"),
            ("alpha", "A Greek letter name in character mode: α.", "N6"),
            ("α", "A typed Greek letter is the same name as its spelling.", "N6a"),
            ("pi", "A constant, with e, i and inf.", "N5"),
            ("eulergamma", "Euler's constant, shown γ; EulerGamma and euler_gamma are accepted too.", "N5"),
            ("catalanconstant", "Catalan's constant, shown G; Catalan is accepted too.", "N5"),
            ("zoo", "The undirected infinity ±∞, what 1/0 gives; uinf is accepted too.", "N5"),
            ("nan", "Undefined ?, what 0/0 gives; undef is accepted too.", "N5"),
            ("deg", "The angle unit degrees, also typed °: π/180 in radian mode, as in 30°.", "N5"),
            ("rad", "The angle unit radians: 1 in radian mode, 180/π in degree mode.", "N5"),
            ("@n1", "Any integer, as General solve writes it in x = pi*@n1; @1, in Solve's answers, is any value.", "N8"),
        ]),
        ("Multiplication", &[
            ("2x", "Implicit multiplication: 2·x.", "M1"),
            ("x y", "A space between operands multiplies: x·y.", "M1"),
            ("2(x+1)", "A factor before parentheses multiplies.", "M1"),
            ("2 3", "Two adjacent numbers multiply: 2·3.", "M3"),
            ("a*b", "`*`, `·` and juxtaposition are the same operation.", "M2"),
            ("m².v", "A `.` with no digit after it is the product, as `*`: m·m, and m²·v after a superscript power, which holds no decimal point.", "M3a"),
        ]),
        ("Functions", &[
            ("sin(x)", "A function application.", "F1"),
            ("sin x", "A built-in function takes one simple argument without parentheses.", "F2"),
            ("arcsin(x)", "The inverse sine; arcsin, arccos, arctan and the other arc… spellings are reserved aliases of asin, acos, atan and print as them.", "F5"),
            ("tg(x)", "A spelling of tan(x), like sen(x) for sin(x) and ctg(x) for cot(x): read only directly before `(`, only while the user has not defined the name; a definition wins.", "F7"),
            ("inverse(M)", "The inverse, M^-1; determinant(M) is det(M). Both are read only directly before `(`, only while the user has not defined the name; a definition wins.", "F7"),
            ("sqrt(x)", "The square root.", "F5"),
            ("ln(x)", "The natural logarithm; log(x) is the same.", "F5"),
            ("abs(x)", "The absolute value.", "F5"),
            ("step(x)", "The unit step, sign(x)/2 + 1/2; chi(a, x, b) is 1 between a and b and 0 outside.", "F5"),
            ("if(x > 0, x, 0)", "The conditional, a piecewise with the condition first; if(r) is 1 when r holds and 0 otherwise.", "F6b"),
            ("sech(x)", "Also csch, asec, acsc, acoth, asech and acsch; trace, charpoly, rank, nullspace, adjugate, minor, cofactor, eigenvectors, dimension, element, identity_matrix, cross and perm.", "F5"),
            ("grad(f)", "A function AkinoCAS lacks (grad, numerator, random, …) is an error that names it.", "F7"),
            ("f(x) := x^2", "Define a user function.", "S3"),
        ]),
        ("Operators", &[
            ("x^2", "A power.", ""),
            ("x²", "A superscript is the power, as if typed x^2.", "L3a"),
            ("2^3^2", "Powers associate to the right: 2^(3^2).", "P2"),
            ("-x^2", "Prefix minus binds looser than `^`: −(x^2).", "P1"),
            ("n!", "Factorial, postfix.", "L3"),
            ("n!!", "Double factorial, postfix: two adjacent marks are one operator.", "L3c"),
            ("a/b", "Division.", ""),
            ("A`", "The postfix transpose of a matrix.", ""),
            ("a≤b", "Unicode synonyms: ≤ ≥ ≠ ×, as <= >= /= *.", "L3"),
        ]),
        ("Entries and structures", &[
            ("#3", "A copy of entry 3's expression, taken at parse time.", "L5"),
            ("[1, 2, 3]", "A vector.", "S1"),
            ("[[1, 2], [3, 4]]", "A matrix, by rows.", "S1"),
        ]),
        ("Complex numbers", &[
            ("re(z)", "The real part of z; conj(z) is the complex conjugate, also typed conjugate(z).", "F5"),
            ("im(z)", "The imaginary part of z.", "F5"),
            ("conj(z)", "The complex conjugate of z; conjugate(z) is accepted too.", "F5"),
            ("phase(z)", "The argument of z, in radians; arg(z) is accepted too.", "F5"),
            ("(3+4i)/(1-2i)", "Simplify gives a complex quotient as re + im·i: -1 + 2i.", "F5"),
        ]),
        ("Lists", &[
            ("vector(k^2, k, 1, 5)", "The list of k^2 for k from 1 to 5.", "F6"),
            ("vector(k, k, 2, 10, 4)", "The same with a step: 2, 6, 10.", "F6"),
            ("vector(k, k, 5)", "The list 1 to 5.", "F6"),
            ("iterates(1 + 1/x, x, 1, 4)", "The start value and four applications of the function.", "F6"),
            ("diff([x, x^2], x)", "Differentiate, integrate, limit, taylor, sum and prod map over a list.", "F6"),
            ("iterate(5 - 6/x, x, 1.8, 6)", "The 6th term: the function applied six times to 1.8.", "F6a"),
            ("iterates(5 - 6/x, x, 2)", "The terms up to the first repeat: [2, 2].", "F6a"),
            ("solve(sin(x) = 1/2, x)", "The solutions as equations: [x = pi/6, x = 5*pi/6].", "F6a"),
            ("solve(sqrt(x) = a, x)", "A root that needs a condition: [x = piecewise(a^2, a >= 0)].", "F6a"),
            ("solve([x + y = 27, x - y = 5], [x, y])", "The system's solution vector: [x = 16, y = 11].", "F6a"),
            ("factor(x^2 - 1)", "The factored form: (x + 1)*(x - 1).", "F6a"),
            ("expand((x + 1)^3)", "The expanded form: x^3 + 3*x^2 + 3*x + 1.", "F6a"),
            ("[]", "The empty list.", "F6a"),
            ("piecewise(m, r = 1, f)", "The value of the first case whose condition holds; a final value without a condition is the else.", "F6b"),
            ("maximize(3x + 2y, [x + y <= 4, x >= 0, y >= 0])", "The optimal corner points then the value: [[x = 4, y = 0], 12]; minimize likewise.", "F6c"),
            ("solve([x + y <= 4, x >= 0, y >= 0], [x, y])", "A linear system of inequalities answers its corner points.", "F6d"),
            ("sum(r^n, n, 1, m)", "A case split on the ratio: the answer is a piecewise.", "F6b"),
        ]),
        ("Definitions and relations", &[
            ("a := 2", "Define the name a.", "S3"),
            ("x^2 = 4", "An equation.", "S2"),
            ("x < 1", "An inequality: Solve answers one entry per piece of its solution.", "S2"),
            ("-3 < x < 3", "A chained relation, what Solve answers for a bounded piece.", "R6"),
            ("x > 0 and y > 0", "Both conditions; `or` for either one. `and` binds tighter than `or`.", "R7"),
            ("38*42 = 1596", "A relation, to check with K (Check).", "S2"),
            ("38*42 =", "A trailing `=` stores expr = Simplify(expr).", "R1"),
        ]),
        ("Comments", &[
            ("\"A note", "A leading `\"` makes the line a comment instead of an expression; the closing `\"` is optional.", "T1"),
            ("\"A long note wraps to the width of the list.", "A comment is one paragraph, wrapped to the entry list; several paragraphs are several comments.", "T2"),
            ("\"# Title", "`# ` at the start makes the whole comment large; `## ` makes it medium.", "T3"),
            ("\"->Centered<-", "`->` and `<-` around the text center the comment.", "T4"),
            ("\"**bold** and *italic*", "`**` is bold and `*` italic where the marker touches its word; any other `*` is plain text, as in 6*x or a * b.", "T5"),
            ("\"see #1", "`#n` links to entry n, and a click or Enter follows it; the link tracks its entry, shows #? when the entry is deleted, and a missing entry is an error. `\\` makes the next character plain: \\*, \\#, \\\\.", "T6"),
        ]),
        ("Calculus", &[
            ("diff(x^2, x)", "Differentiate; stored unevaluated until a command runs it.", "F4"),
            ("int(x^2, x)", "The indefinite integral.", "F4"),
            ("int(x^2, x, 0, 1)", "The definite integral from 0 to 1.", "F4"),
            ("lim(sin(x)/x, x, 0)", "The limit at a point.", "F4"),
            ("sum(k, k, 1, n)", "The sum over k from 1 to n.", "F4"),
            ("taylor(sin(x), x, 0, 5)", "The Taylor polynomial at 0, degree 5.", "F4"),
        ]),
    ];

    table_page("Input syntax", SECTIONS)
}

/// The functions page: every built-in function and constant, one row each with its signature
/// as typed, a one-sentence description and an `example → result` pair that Simplify gives
/// exactly.
pub fn functions_page() -> HelpPage {
    #[rustfmt::skip]
    const SECTIONS: &[TableSection] = &[
        ("Elementary", &[
            ("sqrt(x)", "The square root of x.", "sqrt(8) → 2*sqrt(2)"),
            ("exp(x)", "The exponential of x, e^x.", "exp(1) → e"),
            ("ln(x)", "The natural logarithm of x.", "ln(e) → 1"),
            ("log(x)\nlog(x, b)", "The natural logarithm of x, or the logarithm of x to base b.", "log(8, 2) → 3"),
            ("abs(x)", "The absolute value of x.", "abs(-3) → 3"),
            ("sign(x)", "The sign of x: 1, -1 or 0.", "sign(-4) → -1"),
            ("floor(x)", "The greatest integer not above x.", "floor(7/2) → 3"),
            ("ceil(x)", "The least integer not below x.", "ceil(7/2) → 4"),
        ]),
        ("Trigonometric", &[
            ("sin(x)", "The sine of x, in the current angle unit.", "sin(pi/6) → 1/2"),
            ("cos(x)", "The cosine of x, in the current angle unit.", "cos(pi/3) → 1/2"),
            ("tan(x)", "The tangent of x, in the current angle unit.", "tan(pi/4) → 1"),
            ("cot(x)", "The cotangent of x, in the current angle unit.", "cot(pi/4) → 1"),
            ("sec(x)", "The secant of x, in the current angle unit.", "sec(0) → 1"),
            ("csc(x)", "The cosecant of x, in the current angle unit.", "csc(pi/2) → 1"),
            ("asin(x)", "The arcsine of x, in the current angle unit: 30 for 1/2 in degrees.", "asin(1/2) → pi/6"),
            ("acos(x)", "The arccosine of x, in the current angle unit.", "acos(1/2) → pi/3"),
            ("atan(x)", "The arctangent of x, in the current angle unit.", "atan(1) → pi/4"),
            ("acot(x)", "The arccotangent of x, in the current angle unit.", "acot(1) → pi/4"),
            ("asec(x)", "The arcsecant of x, in the current angle unit.", "asec(2) → pi/3"),
            ("acsc(x)", "The arccosecant of x, in the current angle unit.", "acsc(2) → pi/6"),
        ]),
        ("Hyperbolic", &[
            ("sinh(x)", "The hyperbolic sine of x.", "sinh(0) → 0"),
            ("cosh(x)", "The hyperbolic cosine of x.", "cosh(0) → 1"),
            ("tanh(x)", "The hyperbolic tangent of x.", "tanh(0) → 0"),
            ("coth(x)", "The hyperbolic cotangent of x.", "coth(2) → 1/tanh(2)"),
            ("sech(x)", "The hyperbolic secant of x.", "sech(0) → 1"),
            ("csch(x)", "The hyperbolic cosecant of x.", "csch(1) → 1/sinh(1)"),
            ("asinh(x)", "The inverse hyperbolic sine of x.", "asinh(0) → 0"),
            ("acosh(x)", "The inverse hyperbolic cosine of x.", "acosh(1) → 0"),
            ("atanh(x)", "The inverse hyperbolic tangent of x.", "atanh(0) → 0"),
            ("acoth(x)", "The inverse hyperbolic cotangent of x.", "acoth(2) → atanh(1/2)"),
            ("asech(x)", "The inverse hyperbolic secant of x.", "asech(1/2) → acosh(2)"),
            ("acsch(x)", "The inverse hyperbolic cosecant of x.", "acsch(1) → asinh(1)"),
        ]),
        ("Integers and special functions", &[
            ("erf(x)", "The error function of x.", "erf(0) → 0"),
            ("gamma(x)", "The gamma function of x.", "gamma(5) → 24"),
            ("comb(n, k)", "The binomial coefficient, n choose k.", "comb(5, 2) → 10"),
            ("perm(n, k)", "The number of permutations, n!/(n-k)!.", "perm(5, 2) → 20"),
            ("max(x, y, …)", "The largest of its arguments.", "max(3, 7, 2) → 7"),
            ("min(x, y, …)", "The smallest of its arguments.", "min(3, 7, 2) → 2"),
            ("mod(a, b)", "The floor modulo of a by b.", "mod(17, 5) → 2"),
            ("gcd(a, b, …)", "The greatest common divisor of its arguments.", "gcd(12, 18) → 6"),
            ("lcm(a, b, …)", "The least common multiple of its arguments.", "lcm(4, 6) → 12"),
        ]),
        ("Piecewise and conditions", &[
            ("step(x)", "The unit step: 1 above 0, 1/2 at 0, 0 below.", "step(2) → 1"),
            ("chi(a, x, b)", "1 for x between a and b, 0 outside.", "chi(1, 2, 3) → 1"),
            ("piecewise(v, c, …)", "The value of the first case whose condition holds.", "piecewise(1, 2 = 1, 3) → 3"),
            ("if(r)\nif(r, t, f)", "t when the relation r holds, else f; with r alone, 1 or 0.", "if(2 > 1, 5, 0) → 5"),
        ]),
        ("Calculus", &[
            ("diff(f, x)\ndiff(f, x, n)", "The derivative of f with respect to x, or the n-th derivative.", "diff(x^2, x) → 2*x"),
            ("int(f, x)\nint(f, x, a, b)", "The integral of f: indefinite, or definite from a to b.", "int(x^2, x, 0, 1) → 1/3"),
            ("lim(f, x, p)\nlim(f, x, p, left)\nlim(f, x, p, right)", "The limit of f as x approaches p, from both sides, the left or the right.", "lim(sin(x)/x, x, 0) → 1"),
            ("sum(f, k, a, b)", "The sum of f over k from a to b.", "sum(k, k, 1, 100) → 5050"),
            ("prod(f, k, a, b)", "The product of f over k from a to b.", "prod(k, k, 1, 5) → 120"),
            ("taylor(f, x, p, n)", "The Taylor polynomial of f at p, degree n.", "taylor(sin(x), x, 0, 5) → x^5/120 - x^3/6 + x"),
        ]),
        ("Complex numbers", &[
            ("re(z)", "The real part of z.", "re(3 + 4*i) → 3"),
            ("im(z)", "The imaginary part of z.", "im(3 + 4*i) → 4"),
            ("conj(z)", "The complex conjugate of z; conjugate(z) is accepted too.", "conj(1 + i) → 1 - i"),
            ("phase(z)", "The argument of z in radians; arg(z) is accepted too.", "phase(1 + i) → pi/4"),
        ]),
        ("Vectors and matrices", &[
            ("det(A)", "The determinant of the matrix A.", "det([[1, 2], [3, 4]]) → -2"),
            ("row_reduce(A)", "The row-reduced form of the matrix A, also typed rref(A); with parameters the answer is the general one, and a warning names the values to check.", "row_reduce([[1, 2], [3, 4]]) → [[1, 0], [0, 1]]"),
            ("rank(A)", "The rank of the matrix A, the number of its independent rows; with parameters the answer is the general one, and a warning names the values to check.", "rank([[1, 2], [2, 4]]) → 1"),
            ("nullspace(A)", "The basis vectors of the null space of A, as the rows of the result; with parameters the answer is the general one, and a warning names the values to check.", "nullspace([[1, 2], [2, 4]]) → [[-2, 1]]"),
            ("adjugate(A)", "The adjugate of the square matrix A, the transpose of its cofactor matrix.", "adjugate([[1, 2], [3, 4]]) → [[4, -2], [-3, 1]]"),
            ("minor(A, i, j)", "The determinant of A with row i and column j deleted; rows and columns count from 1.", "minor([[1, 2], [3, 4]], 1, 1) → 4"),
            ("cofactor(A, i, j)", "The cofactor of A at row i and column j; rows and columns count from 1.", "cofactor([[1, 2], [3, 4]], 1, 2) → -3"),
            ("eigenvalues(A)", "The eigenvalues of A, as equations in w.", "eigenvalues([[2, 0], [0, 3]]) → [w = 3, w = 2]"),
            ("eigenvectors(A)", "The eigenvectors of A: each item pairs an eigenvalue, as an equation in w, with one basis vector of its eigenspace; also typed eigenvects(A); with parameters the answer is the general one, and a warning names the values to check.", "eigenvectors([[2, 0], [0, 3]]) → [[w = 3, [0, 1]], [w = 2, [1, 0]]]"),
            ("charpoly(A)\ncharpoly(A, x)", "The characteristic polynomial det(A - x*I); x is w when left out.", "charpoly([[2, 0], [0, 3]]) → w^2 - 5*w + 6"),
            ("transpose(A)", "The transpose of A, also typed with a postfix backquote.", "transpose([[1, 2], [3, 4]]) → [[1, 3], [2, 4]]"),
            ("trace(A)", "The trace of the matrix A.", "trace([[1, 2], [3, 4]]) → 5"),
            ("dimension(v)", "The row count of a matrix or the length of a vector.", "dimension([1, 2, 3]) → 3"),
            ("identity_matrix(n)", "The n by n identity matrix.", "identity_matrix(2) → [[1, 0], [0, 1]]"),
            ("element(v, i)\nelement(m, i, j)", "The element at index i of a vector, or at row i, column j of a matrix.", "element([7, 8, 9], 2) → 8"),
            ("cross(u, v)", "The cross product of the 3-vectors u and v.", "cross([1, 0, 0], [0, 1, 0]) → [0, 0, 1]"),
        ]),
        ("Lists and solving", &[
            ("vector(expr, k, n)\nvector(expr, k, a, b)\nvector(expr, k, a, b, s)", "The list of expr for k from 1 to n, from a to b, or from a to b in steps of s.", "vector(k^2, k, 1, 5) → [1, 4, 9, 16, 25]"),
            ("iterates(f, x, x0)\niterates(f, x, x0, n)", "The iterates of f from x0: up to the first repeat, or n applications.", "iterates(1 + 1/x, x, 1, 4) → [1, 2, 3/2, 5/3, 8/5]"),
            ("iterate(f, x, x0, n)", "The n-th iterate of f starting at x0.", "iterate(2*x, x, 1, 10) → 1024"),
            ("solve(eq, x)\nsolve([eq1, eq2], [x, y])", "The solutions of an equation in x, or of a system in several unknowns.", "solve(sin(x) = 1/2, x) → [x = pi/6, x = 5*pi/6]"),
            ("maximize(f, c)\nminimize(f, c)", "The best value of the linear f under the linear constraints c, after the corner points that reach it.", "maximize(3x, [x <= 2]) → [[x = 2], 6]"),
            ("factor(u)", "The factored form of u.", "factor(x^2 - 1) → (x + 1)*(x - 1)"),
            ("expand(u)", "The expanded form of u.", "expand((x + 1)^3) → x^3 + 3*x^2 + 3*x + 1"),
        ]),
        (CONSTANTS_HEADING, &[
            ("pi", "The ratio of a circle's circumference to its diameter.", "cos(pi) → -1"),
            ("e", "Euler's number.", "exp(1) → e"),
            ("eulergamma", "Euler's constant, shown γ.", "lim(Zeta(x) - 1/(x - 1), x, 1) → eulergamma"),
            ("catalanconstant", "Catalan's constant, shown G.", "sum((-1)^k/(2k + 1)^2, k, 0, inf) → catalanconstant"),
            ("i", "The imaginary unit.", "i^2 → -1"),
            ("inf", "Positive infinity.", "1/inf → 0"),
            ("zoo", "The undirected infinity, what 1/0 gives.", "1/0 → zoo"),
            ("nan", "Undefined, what 0/0 gives.", "0/0 → nan"),
            ("deg", "The angle unit degrees: pi/180 in radian mode.", "deg → pi/180"),
            ("rad", "The angle unit radians.", "rad → 1"),
        ]),
    ];

    table_page("Functions", SECTIONS)
}

/// The library page: one section per topic, `Geometry ▸ Triangles`, and one row per
/// definition: its signature, its sentence and, when it has one, its `example → result`. An
/// embedded catalog that does not decode gives a page without sections.
pub fn library_page() -> HelpPage {
    library_page_in(Lang::En)
}

/// [`library_page`] in `lang`.
pub fn library_page_in(lang: Lang) -> HelpPage {
    let sections = Library::embedded()
        .map(|library| {
            library
                .topics()
                .iter()
                .map(|topic| {
                    let topic = topic.localized(lang);
                    HelpSection {
                        heading: format!("{} ▸ {}", area_in(lang, &topic.area), topic.title),
                        rows: topic.items.iter().filter_map(library_row).collect(),
                        description: topic.description,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    HelpPage {
        title: acas_i18n::text_or(lang, "menu-title-library", "Library"),
        sections,
    }
}

/// The row of a definition or declaration; `None` for a comment.
fn library_row(item: &Item) -> Option<HelpRow> {
    let Item::Entry {
        doc,
        example,
        expected,
        ..
    } = item
    else {
        return None;
    };
    Some(HelpRow {
        keys: item.signature()?,
        label: doc.clone(),
        detail: match (example, expected) {
            (Some(example), Some(expected)) => format!("{example} → {expected}"),
            _ => String::new(),
        },
    })
}

/// The extra sections of the `Keys in AUTHOR mode` page, after the mode's key rows: how to
/// define and declare, the reserved names the author line refuses, and the built-in functions
/// with every form of their arguments. The names come from `acas_expr::names` and the function
/// rows from [`functions_page`], so they cannot drift from the parser. The rows are `(example
/// as typed, what it means, a plain-language explanation)` — unlike [`syntax_page`], no rule id
/// shows.
pub fn author_sections() -> Vec<HelpSection> {
    vec![
        define_and_declare_section(),
        reserved_names_section(),
        built_in_functions_section(),
    ]
}

/// How to define a variable and a function, and declare a domain.
fn define_and_declare_section() -> HelpSection {
    HelpSection {
        description: String::new(),
        heading: "Define and declare".to_string(),
        rows: vec![
            HelpRow {
                keys: "a := 2".to_string(),
                label: "Define a variable: a stands for 2.".to_string(),
                detail: "The left side is one whole name: `ab := 2` defines `ab`, not a·b. \
                         The right side may be a relation: `eq := x^2 = 4`."
                    .to_string(),
            },
            HelpRow {
                keys: "f(x) := x^2".to_string(),
                label: "Define a function: f(3) is 9.".to_string(),
                detail: "More parameters are comma-separated: `g(x, y) := x y`; the \
                         parameter names must be distinct and not reserved."
                    .to_string(),
            },
            HelpRow {
                keys: "x :∈ Real".to_string(),
                label: "Declare a variable's domain.".to_string(),
                detail: "Real, Integer or Complex, with an optional interval: \
                         `x :∈ Real (0, inf)`; Complex takes no interval. Also typed \
                         `x :epsilon Real (0, inf)`. Solve leaves out the solutions \
                         outside the declaration and reads the equation over the reals for an unknown \
                         declared real, and a plot shows only the declared range."
                    .to_string(),
            },
            HelpRow {
                keys: "Alt+↓".to_string(),
                label: "Definitions and declarations apply to the entries below them.".to_string(),
                detail: "With several of one name, the nearest one above an entry counts. \
                         Alt+↓ moves an entry below one; then run the command again."
                    .to_string(),
            },
        ],
    }
}

/// The reserved constants, and the note that the function names below are reserved too.
fn reserved_names_section() -> HelpSection {
    HelpSection {
        description: String::new(),
        heading: "Reserved names".to_string(),
        rows: vec![
            HelpRow {
                keys: CONSTANTS.join(", "),
                label: "Reserved constants: they cannot be defined, declared or used as \
                        parameters."
                    .to_string(),
                detail: "`pi := 3` or `pi :∈ Real` give the error `this name is reserved`."
                    .to_string(),
            },
            HelpRow {
                keys: "sin := 3".to_string(),
                label: "The built-in function names listed below are reserved the same way."
                    .to_string(),
                detail: "`sin := 3` or `f(sin) := 1` give the error `this name is reserved`."
                    .to_string(),
            },
        ],
    }
}

/// Every built-in function, one row each with all its forms, in alphabetical order so a name is
/// quick to find: the rows of [`functions_page`] without its constants.
fn built_in_functions_section() -> HelpSection {
    let mut rows: Vec<HelpRow> = functions_page()
        .sections
        .into_iter()
        .filter(|section| section.heading != CONSTANTS_HEADING)
        .flat_map(|section| section.rows)
        .collect();
    rows.sort_by_cached_key(|row| {
        row.keys
            .split('(')
            .next()
            .unwrap_or_default()
            .to_lowercase()
    });
    HelpSection {
        description: String::new(),
        heading: "Built-in functions".to_string(),
        rows,
    }
}

/// `help.context` / `help.keys` / `help.syntax` / `help.functions` / `help.library`: enters Help mode (remembering the mode it was
/// opened from, as the palette does) showing `kind`.
pub(crate) fn open(state: &mut crate::AppState, kind: HelpKind) {
    enter_mode(state, Mode::Help);
    state.help = Some(kind);
}

/// `help.close` (`Esc`, `F1`): leaves Help mode, back to the mode it was opened from.
pub(crate) fn close(state: &mut crate::AppState) {
    state.help = None;
    leave_mode(state);
}
