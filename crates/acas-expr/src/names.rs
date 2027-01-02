//! Known names: built-in functions, constants, Greek letter names, user-defined names
//!, and character-mode splitting of a name into factors.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::ast::{Expr, Name};
use crate::lexer::is_at_name;

/// Whether `name` is an integer parameter: `@n` followed by one or more ASCII digits (`@n1`,
/// `@n12`). An integer parameter is one name token in both input modes, is never split in
/// character mode, and is taken as an integer in every domain unless a declaration says
/// otherwise — unlike an arbitrary constant (`@1`), which keeps the domain default.
///
/// ```
/// use acas_expr::names::is_integer_parameter;
///
/// assert!(is_integer_parameter("@n1"));
/// assert!(is_integer_parameter("@n12"));
/// assert!(!is_integer_parameter("@1"));
/// assert!(!is_integer_parameter("@n"));
/// assert!(!is_integer_parameter("@n1x"));
/// assert!(!is_integer_parameter("n1"));
/// ```
pub fn is_integer_parameter(name: &str) -> bool {
    crate::lexer::is_integer_parameter(name)
}

/// Built-in function names.
#[rustfmt::skip]
pub const BUILTIN_FUNCTIONS: &[&str] = &[
    // elementary
    "sqrt", "exp", "ln", "log", "abs", "sign", "floor", "ceil",
    // trigonometric
    "sin", "cos", "tan", "cot", "sec", "csc", "asin", "acos", "atan", "acot", "asec", "acsc",
    // hyperbolic
    "sinh", "cosh", "tanh", "coth", "sech", "csch", "asinh", "acosh", "atanh", "acoth", "asech",
    "acsch",
    // special
    "erf", "gamma", "comb", "perm", "max", "min", "mod", "gcd", "lcm",
    // piecewise
    "step", "chi",
    // calculus
    "diff", "int", "lim", "sum", "prod", "taylor",
    // complex
    "re", "im", "conj", "phase",
];

/// Built-in function names that are not implemented: a name here is a function name in
/// every position and any use of it is an error, so it never reads as a product of letters or as
/// a variable.
#[rustfmt::skip]
pub const UNIMPLEMENTED_FUNCTIONS: &[&str] = &[
    // integers
    "mods",
    // probability and number theory
    "random", "prime", "next_prime",
    // expression decomposition
    "numerator", "denominator", "quotient", "remainder", "poly_gcd", "terms", "factors",
    "variables", "lhs", "rhs",
    // vectors and matrices
    "append", "delete_element", "insert_element", "replace_element", "reverse_vector",
    "select",
    // vector calculus
    "grad", "div", "laplacian", "curl", "potential", "vector_potential",
    // programming
    "approx",
];

/// Whether `name` is one of [`UNIMPLEMENTED_FUNCTIONS`].
pub fn is_unimplemented_function(name: &str) -> bool {
    UNIMPLEMENTED_FUNCTIONS.contains(&name)
}

/// The special functions the engine prints, spelled as it prints them: capitalised and case-sensitive
/// (`Zeta(3)`), with no lower-case alias, so that `si`, `ei` and `li` stay products of letters and
/// `zeta` stays a Greek name. They are built-in functions like the ones in
/// [`BUILTIN_FUNCTIONS`] — known names in every mode — so that a printed result reads back as
/// the same call.
#[rustfmt::skip]
pub const SPECIAL_FUNCTIONS: &[&str] = &[
    "BesselJ", "Beta", "Ci", "Digamma", "DiracDelta", "Ei", "Erfc", "Heaviside",
    "KroneckerDelta", "LambertW", "Li", "LogGamma", "Polygamma", "Si", "Zeta",
];

/// The name of the transpose function: the postfix backquote ``A` ``, also accepted
/// typed as a one-argument `transpose(A)`. Both parse to [`Head::Transpose`](crate::Head), not
/// to an `Fn` of this name; the engine carries the node as an application of this name (see
/// acas-symplex's `to_tree`/`from_tree`).
pub const TRANSPOSE_FUNCTION: &str = "transpose";

/// The matrix function names. They are built-in functions like the ones in [`BUILTIN_FUNCTIONS`] —
/// known names in every mode, so in character mode `det` is the function, not `d·e·t`, and
/// `row_reduce` (with its `_`) lexes as one name and is never split.
#[rustfmt::skip]
pub const MATRIX_FUNCTIONS: &[&str] = &[
    // matrix
    "det", "row_reduce", "rank", "nullspace", "adjugate", "minor", "cofactor", "eigenvalues",
    "eigenvectors", "charpoly", TRANSPOSE_FUNCTION, "trace", "dimension", "identity_matrix",
    "element", "cross",
];

/// The name of the solve function: `solve(eq, x)` and `solve(eq, [x, y])` solve an equation
/// or a system for its unknown(s). Its first argument is a relation (or a vector of
/// relations), which stays an argument instead of being distributed (see
/// `crate::relation::distribute_node`).
pub const SOLVE_FUNCTION: &str = "solve";

/// The optimization function names: `maximize(f, constraints)` and `minimize(f, constraints)`
/// optimize a linear objective over linear constraints. Their second argument is a relation,
/// a chain or a vector of them, which stays an argument instead of being distributed (see
/// `crate::relation::distribute_node`). They are built-in functions like the ones in
/// [`BUILTIN_FUNCTIONS`] — known names in every mode — but they bind no variable, so they are
/// neither list generators ([`LIST_GENERATORS`]) nor command functions
/// ([`COMMAND_FUNCTIONS`]).
#[rustfmt::skip]
pub const OPTIMIZE_FUNCTIONS: &[&str] = &[
    // linear programming
    "maximize", "minimize",
];

/// The name of the piecewise function: `piecewise(v1, c1, v2, c2, …)` holds value/condition
/// pairs, with an optional final `else` value when the argument count is odd. The conditions
/// (the 2nd, 4th, … argument) are relations, which stay arguments instead of being
/// distributed (see `crate::relation::distribute_node`).
pub const PIECEWISE_FUNCTION: &str = "piecewise";

/// The name of the conditional function: `if(r, t, f)` is `piecewise(t, r, f)` and `if(r)` is
/// `piecewise(1, r, 0)`. The parser rewrites it, so the AST never holds an `if` node; its
/// arguments are read at the relation level like the piecewise function's.
pub const IF_FUNCTION: &str = "if";

/// The list-generating and solving built-in functions: `vector(expr, k, …)` builds the list
/// of `expr` over `k`, `iterate(f, x, x0, n)` the `n`-th iterate of `f` starting at `x0`,
/// `iterates(f, x, x0)` and `iterates(f, x, x0, n)` the iterates of `f` starting at `x0`, and
/// [`SOLVE_FUNCTION`] (`solve(eq, x)`) the solutions of an equation or a system. Like the calculus
/// binders, the first argument is a body and the second the variable bound in it (see
/// [`Expr::binder_role`](crate::ast::Expr::binder_role)); for `solve` the second argument may
/// also be a vector of unknowns, all bound in the first (see
/// [`Expr::bound_variables`](crate::ast::Expr::bound_variables)). They are built-in functions
/// like the ones in [`BUILTIN_FUNCTIONS`] — known names in every mode, so in character mode
/// `vector` is the function, not `v·e·c·t·o·r`.
#[rustfmt::skip]
pub const LIST_GENERATORS: &[&str] = &[
    // list generators and solvers
    "vector", "iterates", "iterate", SOLVE_FUNCTION,
];

/// The command functions: `factor(u)` and `expand(u)`. They are built-in functions like the
/// ones in [`BUILTIN_FUNCTIONS`] — known names in every mode — but they bind no variable, so
/// they are not list generators ([`LIST_GENERATORS`]).
#[rustfmt::skip]
pub const COMMAND_FUNCTIONS: &[&str] = &[
    // commands
    "factor", "expand",
];

/// The calculus function names: `diff`, `int`, `lim`, `sum`, `prod`, `taylor`. Each parses to
/// a head of its own (not to an `Fn` node) and, like a list generator ([`LIST_GENERATORS`]),
/// binds its second argument as a variable in its first.
#[rustfmt::skip]
pub const CALCULUS_FUNCTIONS: &[&str] = &[
    // calculus
    "diff", "int", "lim", "sum", "prod", "taylor",
];

/// Reserved constant names, the angle units ([`ANGLE_UNITS`]) included.
pub const CONSTANTS: &[&str] = &[
    "pi",
    "e",
    "i",
    "inf",
    EULER_GAMMA,
    CATALAN_CONSTANT,
    "zoo",
    "nan",
    "deg",
    "rad",
];

/// The name of Euler's constant γ. It shows as the letter γ, like the variable `gamma`.
pub const EULER_GAMMA: &str = "eulergamma";

/// The name of Catalan's constant G. It shows as the letter G, like a variable of that name;
/// `catalan` is left to the Catalan numbers.
pub const CATALAN_CONSTANT: &str = "catalanconstant";

/// The one letter a constant of a longer name shows as, if it has one.
pub(crate) fn constant_letter(name: &str) -> Option<char> {
    match name {
        EULER_GAMMA => Some('γ'),
        CATALAN_CONSTANT => Some('G'),
        _ => None,
    }
}

/// What a reserved constant `name` ([`CONSTANTS`]) means, for the error message that refuses it:
/// `i` → "the imaginary unit", `pi` → "the number pi". A name outside [`CONSTANTS`] gives "a
/// reserved constant".
pub fn constant_meaning(name: &str) -> &'static str {
    match name {
        "i" => "the imaginary unit",
        "e" => "Euler's number",
        "pi" => "the number pi",
        EULER_GAMMA => "Euler's constant",
        CATALAN_CONSTANT => "Catalan's constant",
        "inf" => "infinity",
        "zoo" => "the undirected infinity",
        "nan" => "undefined",
        "deg" => "the angle unit degrees",
        "rad" => "the angle unit radians",
        _ => "a reserved constant",
    }
}

/// The first binder variable in `expr`'s whole tree whose name is a reserved constant
/// ([`CONSTANTS`]): every node is visited, not just the root, so a reserved variable nested
/// anywhere — `1 + sum(i, i, 1, 3)` — is found. A binder node is one whose
/// [`Expr::bound_variables`] is non-empty, and the check runs on each bound variable's name —
/// every unknown of a `solve(eq, [i, y])` vector included.
///
/// ```
/// use acas_expr::names::reserved_bound_variable;
/// use acas_expr::{Expr, Head, Name, build};
///
/// let sum = build::node(
///     Head::Sum,
///     vec![build::sym("i"), build::sym("i"), build::int(1), build::int(4)],
/// );
/// assert_eq!(reserved_bound_variable(&sum).map(Name::as_str), Some("i"));
/// let nested = build::add(vec![build::int(1), sum]);
/// assert_eq!(reserved_bound_variable(&nested).map(Name::as_str), Some("i"));
/// assert_eq!(reserved_bound_variable(&Expr::Sym(Name::new("i"))), None);
/// let solve = build::func(
///     "solve",
///     vec![
///         build::eq(build::sym("x"), build::int(1)),
///         build::vector(vec![build::sym("i"), build::sym("y")]),
///     ],
/// );
/// assert_eq!(reserved_bound_variable(&solve).map(Name::as_str), Some("i"));
/// ```
pub fn reserved_bound_variable(expr: &Expr) -> Option<&Name> {
    let mut stack = vec![expr];
    while let Some(expr) = stack.pop() {
        if let Some(name) = expr
            .bound_variables()
            .into_iter()
            .find(|name| CONSTANTS.contains(&name.as_str()))
        {
            return Some(name);
        }
        if let Expr::Node(_, children) = expr {
            stack.extend(children.iter());
        }
    }
    None
}

/// The message refusing the reserved constant `name` as the variable of a calculus operation or
/// a list generator.
pub fn reserved_variable_message(name: &Name) -> String {
    format!(
        "`{}` is {} and cannot be the variable of a calculus operation or a list generator",
        name.as_str(),
        constant_meaning(name.as_str())
    )
}

/// The angle unit constants: `deg`, also typed as the glyph `°`, and `rad`. They are
/// constants like `pi` (see [`CONSTANTS`]), but the AST holds their names, never the glyph.
pub const ANGLE_UNITS: &[&str] = &["deg", "rad"];

/// Whether `name` is an angle unit constant ([`ANGLE_UNITS`]): `deg` or `rad`.
pub fn is_angle_unit(name: &str) -> bool {
    ANGLE_UNITS.contains(&name)
}

/// The input aliases of the constants and the canonical constant each stands for:
/// `uinf` is the undirected infinity `zoo`, `undef` the undefined `nan`, `EulerGamma` and
/// `euler_gamma` Euler's constant, `Catalan` Catalan's. The AST never holds an alias: the parser normalizes it to
/// the canonical name.
pub const CONSTANT_ALIASES: &[(&str, &str)] = &[
    ("uinf", "zoo"),
    ("undef", "nan"),
    ("EulerGamma", EULER_GAMMA),
    ("euler_gamma", EULER_GAMMA),
    ("Catalan", CATALAN_CONSTANT),
];

/// The canonical constant for the alias `name` (`uinf` → `zoo`), or `None` when `name`
/// is not an alias.
pub fn canonical_constant(name: &str) -> Option<&'static str> {
    canonical_alias(CONSTANT_ALIASES, name)
}

/// The input aliases of the built-in functions and the canonical function each stands for:
/// `conjugate` is `conj`, `arg` is `phase`, `rref` is `row_reduce`, `eigenvects` is
/// `eigenvectors`, the spellings `dif`, `product` and `erfc` are `diff`, `prod` and `Erfc`,
/// and the inverse functions take the spellings `arcsin` to `arctanh` and `arsinh`, `arcosh`,
/// `artanh` for `asin` to `atanh` and `asinh`, `acosh`, `atanh`. The AST never holds an
/// alias: the parser normalizes it to the canonical name, so an alias is reserved like the
/// function it stands for and every output prints the canonical name.
pub const FUNCTION_ALIASES: &[(&str, &str)] = &[
    ("conjugate", "conj"),
    ("arg", "phase"),
    ("rref", "row_reduce"),
    ("eigenvects", "eigenvectors"),
    ("dif", "diff"),
    ("product", "prod"),
    ("erfc", "Erfc"),
    ("arcsin", "asin"),
    ("arccos", "acos"),
    ("arctan", "atan"),
    ("arccot", "acot"),
    ("arcsec", "asec"),
    ("arccsc", "acsc"),
    ("arcsinh", "asinh"),
    ("arccosh", "acosh"),
    ("arctanh", "atanh"),
    ("arsinh", "asinh"),
    ("arcosh", "acosh"),
    ("artanh", "atanh"),
];

/// The canonical function for the alias `name` (`conjugate` → `conj`), or `None` when
/// `name` is not an alias.
pub fn canonical_function(name: &str) -> Option<&'static str> {
    canonical_alias(FUNCTION_ALIASES, name)
}

/// The canonical name for the alias `name` in `aliases`, or `None` when `name` is not an
/// alias in the table.
fn canonical_alias<'a>(aliases: &[(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    aliases
        .iter()
        .find(|(alias, _)| *alias == name)
        .map(|(_, canonical)| *canonical)
}

/// The input spellings that name a function or a matrix operation only directly before `(`:
/// `sen`, `tg` and `ctg` name `sin`, `tan` and `cot`, `determinant` names `det`, and
/// `inverse` names the matrix inverse, `inverse(M)` being `M^-1`. The second column is the
/// name the before-`(` token carries — the canonical function, or `inverse` itself, whose
/// call the parser rewrites to the power -1 of its argument instead of renaming it.
/// Unlike the function aliases ([`FUNCTION_ALIASES`]) the spellings are not reserved — the
/// user can define them, and a definition wins over the spelling — and they are not known
/// names in character mode, so anywhere but directly before `(` the letters stay letters
/// (`tg` = `t·g`). Directly before `(` the parser reads the spelling as the name it stands
/// for, at the end of a longer letter run in character mode too (`xtg(x)` = `x·tan(x)`), so
/// the AST never holds a spelling.
pub const PAREN_FUNCTION_SPELLINGS: &[(&str, &str)] = &[
    ("sen", "sin"),
    ("tg", "tan"),
    ("ctg", "cot"),
    ("determinant", "det"),
    ("inverse", "inverse"),
];

/// The name the before-`(` spelling `name` carries (`tg` → `tan`, `inverse` → `inverse`), or
/// `None` when `name` is not one of [`PAREN_FUNCTION_SPELLINGS`].
pub(crate) fn paren_function_spelling(name: &str) -> Option<&'static str> {
    canonical_alias(PAREN_FUNCTION_SPELLINGS, name)
}

/// The declaration domains as stored in child 1 of a `Declare` node, lowercase
/// `real`, `integer`, `complex`.
pub const DECLARATION_DOMAINS: &[&str] = &["real", "integer", "complex"];

/// The declaration intervals as stored in child 2 of a `Declare` node, lowercase
/// `all`, `positive`, `negative`,
/// `nonnegative`, `nonpositive`. An interval of other exact bounds stores
/// [`DECLARATION_RANGE`] instead, with its two ends as two more children.
pub const DECLARATION_INTERVALS: &[&str] =
    &["all", "positive", "negative", "nonnegative", "nonpositive"];

/// The interval word of a declaration whose interval has other bounds than the five
/// [`DECLARATION_INTERVALS`]; the bounds are two more children of the `Declare` node.
pub const DECLARATION_RANGE: &str = "range";

/// `word` with its first char uppercased — the displayed label of a declaration domain or
/// interval word: `real` → `Real`, `nonpositive` → `Nonpositive`. The printers use it
/// for the domain, and the Declare form's choices are these labels.
pub fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The six trigonometric functions whose single argument is an angle, so the angle unit
/// (radians or degrees) scales it: `sin`, `cos`, `tan`, `cot`, `sec`, `csc`.
pub const ANGLE_FUNCTIONS: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];

/// The six inverse trigonometric functions whose value is an angle, so the angle unit
/// (radians or degrees) scales it: `asin`, `acos`, `atan`, `acot`, `asec`, `acsc`.
pub const INVERSE_ANGLE_FUNCTIONS: [&str; 6] = ["asin", "acos", "atan", "acot", "asec", "acsc"];

/// The four complex-part functions, each taking one complex expression: `re`, `im`, `conj`,
/// `phase` — also listed in [`BUILTIN_FUNCTIONS`].
pub const COMPLEX_PART_FUNCTIONS: &[&str] = &["re", "im", "conj", "phase"];

/// The built-in functions that take a number and never a list or a matrix: the elementary and
/// rounding functions, the trigonometric, inverse trigonometric and hyperbolic ones, the complex
/// parts and the integer functions. Matrix functions and the functions that take a list are not
/// among them.
#[rustfmt::skip]
const NUMBER_FUNCTIONS: &[&str] = &[
    // elementary and rounding
    "abs", "sqrt", "exp", "ln", "log", "sign", "floor", "ceil",
    // trigonometric and inverse trigonometric
    "sin", "cos", "tan", "cot", "sec", "csc",
    "asin", "acos", "atan", "acot", "asec", "acsc",
    // hyperbolic and inverse hyperbolic
    "sinh", "cosh", "tanh", "coth", "sech", "csch",
    "asinh", "acosh", "atanh", "acoth", "asech", "acsch",
    // complex parts
    "re", "im", "conj", "phase",
    // integers
    "mod", "gcd", "lcm", "comb", "perm",
];

/// Whether `name` is a built-in function that takes a number and never a list or a matrix.
pub fn is_number_function(name: &str) -> bool {
    NUMBER_FUNCTIONS.contains(&name)
}

/// All lowercase Greek letter names; every one is recognised in word mode.
pub const GREEK_NAMES: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega",
];

/// The Greek names that are known names in character mode.
pub const CHARACTER_MODE_GREEK: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "theta", "lambda", "mu", "pi", "sigma", "tau",
    "phi", "omega",
];

/// Whether `name` is a built-in function: one of [`BUILTIN_FUNCTIONS`], the matrix functions
/// [`MATRIX_FUNCTIONS`], the special functions [`SPECIAL_FUNCTIONS`], a list generator
/// [`LIST_GENERATORS`], a command function [`COMMAND_FUNCTIONS`], an optimization function
/// [`OPTIMIZE_FUNCTIONS`], the piecewise function [`PIECEWISE_FUNCTION`], or the conditional
/// [`IF_FUNCTION`].
pub fn is_builtin_function(name: &str) -> bool {
    BUILTIN_FUNCTIONS.contains(&name)
        || MATRIX_FUNCTIONS.contains(&name)
        || SPECIAL_FUNCTIONS.contains(&name)
        || is_list_generator(name)
        || is_command_function(name)
        || is_optimize_function(name)
        || is_piecewise_function(name)
        || is_if_function(name)
}

/// Whether `name` is a list generator ([`LIST_GENERATORS`]): a built-in function whose first
/// argument is a body and whose second is the variable bound in it.
pub fn is_list_generator(name: &str) -> bool {
    LIST_GENERATORS.contains(&name)
}

/// Whether `name` is a command function ([`COMMAND_FUNCTIONS`]): `factor` or `expand`, a
/// built-in function that binds no variable.
pub fn is_command_function(name: &str) -> bool {
    COMMAND_FUNCTIONS.contains(&name)
}

/// Whether `name` is an optimization function ([`OPTIMIZE_FUNCTIONS`]): `maximize` or
/// `minimize`, a built-in function whose second argument holds the constraints.
pub fn is_optimize_function(name: &str) -> bool {
    OPTIMIZE_FUNCTIONS.contains(&name)
}

/// Whether `name` is the solve function ([`SOLVE_FUNCTION`]): `solve(eq, x)` or
/// `solve(eq, [x, y])`.
pub fn is_solve_function(name: &str) -> bool {
    name == SOLVE_FUNCTION
}

/// Whether `name` is the conditional function ([`IF_FUNCTION`]).
pub fn is_if_function(name: &str) -> bool {
    name == IF_FUNCTION
}

/// Whether `name` is the piecewise function ([`PIECEWISE_FUNCTION`]):
/// `piecewise(v1, c1, v2, c2, …)`.
pub fn is_piecewise_function(name: &str) -> bool {
    name == PIECEWISE_FUNCTION
}

/// The engine's function for one root of a polynomial: `RootOf(p, k)`, the variable of `p`
/// being the only one it holds, or `RootOf(p, x, k)`. The variable is bound in `p`.
pub const ROOT_OF: &str = "RootOf";

/// The engine's function for the angle of the point `(x, y)`: `Atan2(y, x)`.
pub const ATAN2: &str = "Atan2";

/// Whether `name` is a calculus function ([`CALCULUS_FUNCTIONS`]): one that parses to a head
/// of its own and binds a variable.
pub fn is_calculus_function(name: &str) -> bool {
    CALCULUS_FUNCTIONS.contains(&name)
}

/// Whether the built-in function `name` binds a variable: its second argument is the variable
/// bound in its first argument, as in a calculus function ([`is_calculus_function`]) or a list
/// generator ([`is_list_generator`]).
pub fn is_binder_function(name: &str) -> bool {
    is_calculus_function(name) || is_list_generator(name)
}

/// Whether the built-in function `name` is a function only when `(` follows it, because it is
/// also a Greek letter name: `gamma` alone is the variable γ, `gamma(x)` the function.
pub(crate) fn needs_parentheses(name: &str) -> bool {
    is_builtin_function(name) && GREEK_NAMES.contains(&name)
}

/// Whether the built-in function `name` accepts `n` arguments. `false` for names that
/// are not built-in functions. `lim` takes 3, or 4 for a one-sided limit with a direction:
/// `lim(f, x, p, left|right)`; `LambertW` takes 1 or 2 (`LambertW(z, k)` is the branch `k`);
/// `vector` takes 3, 4 or 5 (`vector(expr, k, n)`,
/// `vector(expr, k, a, b)`, `vector(expr, k, a, b, step)`); `iterates` takes 3 or 4
/// (`iterates(f, x, x0)`, `iterates(f, x, x0, n)`); `iterate` exactly 4
/// (`iterate(f, x, x0, n)`); `solve` exactly 2 (`solve(eq, x)`, `solve(eq, [x, y])`);
/// `maximize` and `minimize` exactly 2 (`maximize(f, constraints)`); `piecewise` at least 2
/// (`piecewise(v1, c1, …)`, an odd count adding a final `else` value); `if` takes 1 or 3
/// (`if(r)` is `piecewise(1, r, 0)`, `if(r, t, f)` is `piecewise(t, r, f)`); `minor` and
/// `cofactor` exactly 3 (`minor(m, i, j)` and `cofactor(m, i, j)`); `factor` and `expand`
/// exactly 1, like every built-in not listed above.
pub fn builtin_accepts(name: &str, n: usize) -> bool {
    match name {
        "log" | "LambertW" => (1..=2).contains(&n),
        "comb" | "perm" | "cross" | "mod" | "BesselJ" | "Beta" | "KroneckerDelta" | "Polygamma" => {
            n == 2
        }
        "chi" => n == 3,
        "element" => (2..=3).contains(&n),
        "minor" | "cofactor" => n == 3,
        "charpoly" => (1..=2).contains(&n),
        IF_FUNCTION => n == 1 || n == 3,
        "max" | "min" | "gcd" | "lcm" => n >= 2,
        "diff" => (2..=3).contains(&n),
        "int" => n == 2 || n == 4,
        "lim" => n == 3 || n == 4,
        "sum" | "prod" | "taylor" => n == 4,
        "vector" => (3..=5).contains(&n),
        "iterates" => n == 3 || n == 4,
        "iterate" => n == 4,
        SOLVE_FUNCTION => n == 2,
        _ if is_optimize_function(name) => n == 2,
        PIECEWISE_FUNCTION => n >= 2,
        // Every other built-in, the command functions included, takes exactly 1.
        _ => is_builtin_function(name) && n == 1,
    }
}

/// The lowercase Greek letters and their names (`α` is stored as `alpha`).
#[rustfmt::skip]
pub const GREEK_LETTERS: &[(char, &str)] = &[
    ('α', "alpha"), ('β', "beta"), ('γ', "gamma"), ('δ', "delta"), ('ε', "epsilon"),
    ('ζ', "zeta"), ('η', "eta"), ('θ', "theta"), ('ι', "iota"), ('κ', "kappa"),
    ('λ', "lambda"), ('μ', "mu"), ('ν', "nu"), ('ξ', "xi"), ('ο', "omicron"), ('π', "pi"),
    ('ρ', "rho"), ('σ', "sigma"), ('τ', "tau"), ('υ', "upsilon"), ('φ', "phi"), ('χ', "chi"),
    ('ψ', "psi"), ('ω', "omega"),
];

/// The name of `word` if it is exactly one lowercase Greek letter: `"π"` → `"pi"`.
pub fn greek_letter_name(word: &str) -> Option<&'static str> {
    let mut chars = word.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    GREEK_LETTERS
        .iter()
        .find(|(letter, _)| *letter == c)
        .map(|(_, name)| *name)
}

/// What a user-defined name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserName {
    /// A variable with a value: `a := 3`.
    Variable,
    /// A function: `f(x, y) := …` has arity 2.
    Function {
        /// Number of parameters.
        arity: usize,
    },
}

/// The names the session's definitions introduce.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserNames(BTreeMap<String, UserName>);

impl UserNames {
    /// No user-defined names.
    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Records a definition of `name`; a later definition replaces an earlier one.
    pub fn define(&mut self, name: impl Into<String>, kind: UserName) {
        self.0.insert(name.into(), kind);
    }

    /// What `name` stands for, if the user defined it.
    pub fn get(&self, name: &str) -> Option<UserName> {
        self.0.get(name).copied()
    }
}

/// Whether `name` is a known name in character mode: a built-in function, an unimplemented
/// function ([`UNIMPLEMENTED_FUNCTIONS`]), a constant or constant alias
/// ([`CONSTANT_ALIASES`]), a function alias ([`FUNCTION_ALIASES`]), one of the
/// character-mode Greek names ([`CHARACTER_MODE_GREEK`]), or a user-defined name. A built-in
/// function that is also a Greek name outside those (`chi`) is not one: in character mode
/// `2chi` is `2·c·h·i`; directly before `(` the parser keeps the name whole, so `chi(1, 2, 3)`
/// is the call in character mode too.
pub fn is_character_mode_name(name: &str, user: &UserNames) -> bool {
    (is_builtin_function(name) && !is_non_character_mode_greek(name))
        || is_unimplemented_function(name)
        || CONSTANTS.contains(&name)
        || canonical_constant(name).is_some()
        || canonical_function(name).is_some()
        || CHARACTER_MODE_GREEK.contains(&name)
        || user.get(name).is_some()
}

/// Whether `name` is a Greek letter name outside the [`CHARACTER_MODE_GREEK`] names: those
/// are never split out in character mode (`2xi` = `2·x·i`, `2chi` = `2·c·h·i`), so a built-in
/// function among them (`chi`) is not a character-mode name either; in word mode every Greek
/// name is recognised. Directly before `(` the parser keeps such a name whole, so
/// `chi(1, 2, 3)` is still the function call in character mode.
pub(crate) fn is_non_character_mode_greek(name: &str) -> bool {
    GREEK_NAMES.contains(&name) && !CHARACTER_MODE_GREEK.contains(&name)
}

/// The directions of a one-sided limit, `lim(f, x, p, left)`; in character mode these
/// whole words are not split.
pub const LIMIT_DIRECTIONS: [&str; 2] = ["left", "right"];

/// Splits one name token (a letter followed by letters, ASCII digits or `_`, an arbitrary
/// constant `@1`, or an integer parameter `@n1`) into the byte ranges of its parts in character
/// mode:
///
/// - an arbitrary constant (`@1`), an integer parameter (`@n1`), a name containing `_`, or
///   exactly `left` or `right`, is never split: one part;
/// - otherwise, scanning left to right, the longest known name (see [`is_character_mode_name`])
///   starting at the current position is one part;
/// - else a run of ASCII digits is one part, a number factor (`x2` = `x·2`);
/// - else the single letter at the current position is one part (a one-letter variable).
pub fn split_character_mode(word: &str, user: &UserNames) -> Vec<Range<usize>> {
    // An `@` name, a name containing `_` and the limit directions are never split.
    if is_at_name(word) || word.contains('_') || LIMIT_DIRECTIONS.contains(&word) {
        return std::iter::once(0..word.len()).collect();
    }
    // No known name is longer than this, so longer prefixes can never match.
    let max_len = longest_known_name_len(user);
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut p = 0;
    while p < word.len() {
        // The longest known name starting at `p` is one part.
        if let Some(range) = longest_known_name(word, p, user, max_len) {
            p = range.end;
            parts.push(range);
            continue;
        }
        let rest = &word[p..];
        match rest.chars().next() {
            // The maximal run of ASCII digits starting at `p` is one part.
            Some(c) if c.is_ascii_digit() => {
                let len = rest
                    .find(|ch: char| !ch.is_ascii_digit())
                    .unwrap_or(rest.len());
                parts.push(p..p + len);
                p += len;
            }
            // The single char at `p` (may be multi-byte) is one part.
            Some(c) => {
                let end = p + c.len_utf8();
                parts.push(p..end);
                p = end;
            }
            // `p < word.len()` guarantees a char here.
            None => break,
        }
    }
    parts
}

/// The byte length of the longest known name in character mode: the longest built-in
/// function (the matrix functions, list generators, command functions, optimization
/// functions and the piecewise function included, but not one that is a Greek name outside
/// [`CHARACTER_MODE_GREEK`], see [`is_character_mode_name`]), unimplemented function,
/// constant, constant alias, function alias, character-mode Greek name, or user-defined name.
fn longest_known_name_len(user: &UserNames) -> usize {
    BUILTIN_FUNCTIONS
        .iter()
        .filter(|name| !is_non_character_mode_greek(name))
        .chain(MATRIX_FUNCTIONS.iter())
        .chain(SPECIAL_FUNCTIONS.iter())
        .chain(LIST_GENERATORS.iter())
        .chain(COMMAND_FUNCTIONS.iter())
        .chain(OPTIMIZE_FUNCTIONS.iter())
        .chain([PIECEWISE_FUNCTION, IF_FUNCTION].iter())
        .chain(UNIMPLEMENTED_FUNCTIONS.iter())
        .chain(CONSTANTS.iter())
        .chain(
            CONSTANT_ALIASES
                .iter()
                .chain(FUNCTION_ALIASES.iter())
                .map(|(alias, _)| alias),
        )
        .chain(CHARACTER_MODE_GREEK.iter())
        .map(|name| name.len())
        .chain(user.0.keys().map(String::len))
        .max()
        .unwrap_or(0)
}

/// The longest prefix of `word[p..]` that ends on a char boundary and is a known name in
/// character mode, as the range `p..end`; `None` if there is no such prefix. Only ends up
/// to `max_len` (the longest known name, see [`longest_known_name_len`]) can match, so the walk
/// stops there. Prefixes may contain digits (a user name like `x2`).
fn longest_known_name(
    word: &str,
    p: usize,
    user: &UserNames,
    max_len: usize,
) -> Option<Range<usize>> {
    let rest = &word[p..];
    // Candidate ends relative to `p`, ascending: every char boundary of `rest` up to `max_len`,
    // plus `rest.len()` itself when within `max_len` (the empty prefix is never a known name).
    // The largest matching end is the longest known-name prefix.
    let mut best = None;
    for end in rest
        .char_indices()
        .map(|(i, _)| i)
        .take_while(|&i| i <= max_len)
        .chain((rest.len() <= max_len).then_some(rest.len()))
    {
        if end != 0 && is_character_mode_name(&rest[..end], user) {
            best = Some(end);
        }
    }
    best.map(|end| p..p + end)
}
