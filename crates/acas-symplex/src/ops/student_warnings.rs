//! Warnings for answers a reader may not expect: a result that is unbounded or
//! undefined though the expression as asked is neither, a definite integral left
//! unevaluated over a point where its integrand is not defined, a principal root
//! where a real one exists, and an argument of the wrong kind — a function of one
//! number left holding a list or a matrix, a matrix function of a square matrix left
//! unevaluated (a singular matrix has no logarithm, a refused square root, a result
//! too long to read), a list command left unevaluated whose bound or count can never
//! work, an inverse left unevaluated that is known not to exist, a symbolic matrix
//! power left unevaluated whose exponent is not declared a positive integer, a sum of
//! a vector or matrix and a number, and an eigenvalue left as a polynomial root. No
//! computation here fails the operation: any error gives no warning.

use acas_engine::{Domain, EvalSettings, SPECIAL_VALUE_WARNINGS};
use acas_expr::names::{CONSTANTS, ROOT_OF, is_number_function};
use acas_expr::{Expr, Head, print_canonical};
use acas_i18n::Text;
use num_bigint::Sign;
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use super::declared::positive_integer_for;
use super::matrix::{
    holds_list, integer_value, is_half_exponent, is_matrix, known_singular, matrix_arg,
    negated_matrix, shape_dims, shape_name_of, square_matrix_node,
};
use super::shorter_forms::calls;
use super::simplify::{numeric_root, numeric_value, real_value};
use crate::context::from_ex;
use crate::present::{contains_sym, present};

/// The most points a warning names; symplex lists them in ascending order.
pub(crate) const MAX_POLES: usize = 3;

/// The form a point takes in a warning.
pub(crate) fn print_point(point: &Ex) -> Option<String> {
    Some(print_canonical(&present(from_ex(point).ok()?)))
}

/// The unbounded/undefined warnings for `results` that hold a special constant the
/// expression as asked does not hold.
pub(crate) fn special_value_warnings(asked: &Expr, results: &[Expr]) -> Vec<Text> {
    SPECIAL_VALUE_WARNINGS
        .into_iter()
        .filter(|(name, _, _)| {
            !contains_sym(asked, name) && results.iter().any(|r| contains_sym(r, name))
        })
        .map(|(_, id, warning)| Text::new(id, warning))
        .collect()
}

/// The real-root warnings for every numeric odd root of a negative number in `asked`,
/// when the domain is not complex. The value named is the real value of the power (see
/// [`real_value`]); a root whose value does not compute gives no warning.
pub(crate) fn real_root_warnings(asked: &Expr, settings: &EvalSettings) -> Vec<Text> {
    if settings.domain == Domain::Complex {
        return Vec::new();
    }
    let mut warnings = Vec::new();
    collect_real_roots(asked, &mut warnings);
    warnings
}

/// Walks `expr` pre-order, pushing the real-root warning of every numeric odd root of
/// a negative number into `warnings`.
fn collect_real_roots(expr: &Expr, warnings: &mut Vec<Text>) {
    if let Some(exp) = numeric_root(expr)
        && exp.denom().bit(0)
        && let Ok(value) = real_value(expr, &exp)
    {
        let text = print_canonical(&present(value));
        warnings.push(text!(
            "msg-engine-real-root",
            "the real root is {text}: use Simplify with Branch Real",
            text
        ));
    }
    if let Expr::Node(_, children) = expr {
        for child in children {
            collect_real_roots(child, warnings);
        }
    }
}

/// The singular points of `integrand` in `var` inside `interval`, when symplex lists them as a
/// decided finite set; `None` when the listing fails, is unevaluated or is not finite.
pub(crate) fn singular_points(integrand: &Ex, var: &Ex, interval: &SetEx) -> Option<Vec<Ex>> {
    let singular = integrand.singularities(var, Some(interval)).ok()?;
    if singular.has_unevaluated() {
        return None;
    }
    singular.as_finite_set()
}

/// The pole warning for a definite integral left unevaluated: the points inside the
/// open interval `(lo, hi)` where the integrand is not defined, in ascending order.
/// `None` when the singularities do not compute, are empty, or are not a decided
/// finite set.
pub(crate) fn pole_warning(
    ctx: &Context,
    integrand: &Ex,
    var: &Ex,
    var_name: &str,
    lo: &Ex,
    hi: &Ex,
) -> Option<Text> {
    let interval = ctx.interval(lo, hi, IntervalKind::Open);
    let points = singular_points(integrand, var, &interval)?;
    if points.is_empty() {
        return None;
    }
    let named: Vec<String> = points
        .iter()
        .take(MAX_POLES)
        .map(print_point)
        .collect::<Option<Vec<_>>>()?;
    let points = named.join(", ");
    Some(text!(
        "msg-engine-pole",
        "the integrand is not defined at {var_name} = {points} inside the interval",
        var_name,
        points
    ))
}

/// The wrong-kind warnings for `results`: every result expression is walked, and a
/// built-in function of one number left holding a list or matrix argument is named —
/// except a matrix function of a square matrix, whose refusal says why (see
/// [`matrix_function_warning`]) —, as is a `vector`, `iterate` or `iterates` call left
/// unevaluated whose bound or count can never work, an inverse left unevaluated that is
/// known not to exist, a symbolic matrix power left unevaluated whose exponent is not
/// declared a positive integer, a sum of a vector or matrix and a number, and an
/// eigenvalue equation left holding a `RootOf`. Only literal lists, matrices and numbers
/// trigger: a symbolic bound may still get a value, so it stays silent. The texts are not
/// deduplicated here; the caller joins them (see [`super::simplify::joined_warnings`]).
pub(crate) fn wrong_kind_warnings(results: &[Expr], settings: &EvalSettings) -> Vec<Text> {
    let mut warnings = Vec::new();
    for result in results {
        collect_wrong_kind(result, settings, &mut warnings);
    }
    warnings
}

/// Walks `expr` pre-order, pushing the wrong-kind warning of every node into
/// `warnings`.
fn collect_wrong_kind(expr: &Expr, settings: &EvalSettings, warnings: &mut Vec<Text>) {
    let Expr::Node(head, children) = expr else {
        return;
    };
    match head {
        Head::Fn(name) => match name.as_str() {
            "vector" => vector_warnings(children, warnings),
            name @ ("iterate" | "iterates") => iterate_warnings(name, children, warnings),
            // A matrix function of a square matrix left unevaluated says why it stayed,
            // where the wrong-kind warning would mislead (see [`matrix_function_warning`]).
            name @ ("exp" | "ln" | "sqrt") if matches!(children.as_slice(), [arg] if square_matrix_node(arg)) =>
            {
                matrix_function_warning(name, &children[0], settings, warnings);
            }
            name if is_number_function(name) => number_argument_warnings(name, children, warnings),
            _ => {}
        },
        Head::Factorial => number_argument_warnings("!", children, warnings),
        Head::DoubleFactorial => number_argument_warnings("!!", children, warnings),
        Head::Pow => {
            sqrt_power_warning(children, settings, warnings);
            inverse_power_warning(children, settings, warnings);
            symbolic_power_warning(children, settings, warnings);
        }
        Head::Div => inverse_div_warning(children, settings, warnings),
        Head::Add => add_number_warning(children, warnings),
        Head::Eq => root_of_equation_warning(children, warnings),
        _ => {}
    }
    for child in children {
        collect_wrong_kind(child, settings, warnings);
    }
}

/// Whether `expr` is a literal list or matrix, and which word names it.
fn list_kind(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::Node(Head::Vector, _) => Some("list"),
        Expr::Node(Head::Matrix, _) => Some("matrix"),
        _ => None,
    }
}

/// The warning about `name` given a `kind`, `list` or `matrix`.
fn wrong_kind(id: &str, english: String, name: &str, kind: &str) -> Text {
    let kind_id = match kind {
        "list" => "msg-engine-kind-list",
        _ => "msg-engine-kind-matrix",
    };
    Text::new(id, english)
        .arg("name", name)
        .arg("kind", Text::new(kind_id, kind))
}

/// The warnings for a function of one number left holding a list or matrix
/// argument, with the name as the user types it. `abs` of a list also points to
/// the length of a vector.
fn number_argument_warnings(name: &str, children: &[Expr], warnings: &mut Vec<Text>) {
    for child in children {
        let Some(kind) = list_kind(child) else {
            continue;
        };
        warnings.push(wrong_kind(
            "msg-engine-takes-number",
            format!("`{name}` takes a number, not a {kind}"),
            name,
            kind,
        ));
        if name == "abs" && kind == "list" {
            warnings.push(text!(
                "msg-engine-use-norm",
                "the length of a vector is `norm`"
            ));
        }
    }
}

/// The warning for a matrix function of a square matrix left unevaluated, where the
/// wrong-kind warning would mislead: `ln` of a matrix known singular has no logarithm,
/// a `sqrt` of one known singular found no square root, and any other stayed call —
/// the exact result too long to read, or symplex refusing — points to Approximate.
/// The matrix is converted as the other matrix refusals convert it (see
/// [`inverse_warning`]), so a matrix whose entries do not convert keeps the wrong-kind
/// warning; a determinant that does not decide is not known singular.
fn matrix_function_warning(
    name: &str,
    arg: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) {
    let Ok((_, m, _)) = matrix_arg(arg, settings) else {
        number_argument_warnings(name, std::slice::from_ref(arg), warnings);
        return;
    };
    if name != "exp" && known_singular(&m) {
        match name {
            "ln" => warnings.push(text!(
                "msg-engine-singular-log",
                "the matrix is singular, so it has no logarithm"
            )),
            _ => warnings.push(text!(
                "msg-engine-no-square-root",
                "no square root of this matrix was found"
            )),
        }
        return;
    }
    warnings.push(text!(
        "msg-engine-matrix-too-long",
        "the exact matrix is too long to read; Approximate gives its numbers"
    ));
}

/// The warning for a power that prints as a square root left holding a list or
/// matrix base: the exponent is the literal `1/2`, or `-1/2`, which prints as
/// `1 / sqrt(…)` (see [`crate::present`]). The literal `1/2` of a square matrix is
/// the matrix square root, left unevaluated for the reason [`matrix_function_warning`]
/// names; a vector or non-square base keeps the wrong-kind warning.
fn sqrt_power_warning(children: &[Expr], settings: &EvalSettings, warnings: &mut Vec<Text>) {
    let [base, exp] = children else {
        return;
    };
    let Some(kind) = list_kind(base) else {
        return;
    };
    if !is_sqrt_exponent(exp) {
        return;
    }
    if is_half_exponent(exp) && square_matrix_node(base) {
        matrix_function_warning("sqrt", base, settings, warnings);
        return;
    }
    warnings.push(wrong_kind(
        "msg-engine-takes-number",
        format!("`sqrt` takes a number, not a {kind}"),
        "sqrt",
        kind,
    ));
}

/// Whether `exp` is the literal exponent `1/2` or `-1/2`: the forms a power prints
/// with as `sqrt`.
fn is_sqrt_exponent(exp: &Expr) -> bool {
    match exp {
        Expr::Node(Head::Neg, inner) => matches!(inner.as_slice(), [e] if is_half_exponent(e)),
        _ => is_half_exponent(exp),
    }
}

// ---------------------------------------------------------------- inverses that do not exist

/// The warning for a negative integer power of a vector or matrix left unevaluated:
/// the inverse the power reads as is known not to exist.
fn inverse_power_warning(children: &[Expr], settings: &EvalSettings, warnings: &mut Vec<Text>) {
    let [base, exp] = children else {
        return;
    };
    if !is_matrix(base) {
        return;
    }
    let Some(n) = integer_value(exp) else {
        return;
    };
    if n.sign() != Sign::Minus {
        return;
    }
    inverse_warning(base, settings, warnings);
}

/// The warning for a number over a vector or matrix left unevaluated: the quotient
/// reads as the number times the inverse, which is known not to exist. A numerator
/// that is itself matrix-valued or holds a list is not a number.
fn inverse_div_warning(children: &[Expr], settings: &EvalSettings, warnings: &mut Vec<Text>) {
    let [numerator, denominator] = children else {
        return;
    };
    if !is_matrix(denominator) || is_matrix(numerator) || holds_list(numerator) {
        return;
    }
    inverse_warning(denominator, settings, warnings);
}

/// The warning for an inverse of the vector or matrix node `base` left unevaluated,
/// when the inverse is known not to exist: the matrix is singular, it is not square,
/// or it is a vector. A base whose entries do not convert — a list still waits for
/// a substitution — or whose determinant does not decide gives no warning, and
/// neither does a matrix with a nonzero determinant.
fn inverse_warning(base: &Expr, settings: &EvalSettings, warnings: &mut Vec<Text>) {
    let Ok((_, m, is_vector)) = matrix_arg(base, settings) else {
        return;
    };
    let (nrows, ncols) = m.shape();
    if nrows == ncols {
        if known_singular(&m) {
            warnings.push(text!(
                "msg-engine-singular-inverse",
                "the matrix is singular, so it has no inverse"
            ));
        }
        return;
    }
    // The conversion decided the shape, so the message names it from the matrix rather than
    // from a second walk of the syntax.
    let shape = shape_name_of(is_vector, nrows, ncols);
    let (id, english) = if is_vector {
        (
            "msg-engine-inverse-vector",
            format!("only a square matrix has an inverse, not a {shape}"),
        )
    } else {
        (
            "msg-engine-inverse-not-square",
            format!("only a square matrix has an inverse; this one is {shape}"),
        )
    };
    warnings.push(Text::new(id, english).arg("shape", shape));
}

// ---------------------------------------------------------------- a symbolic power

/// The warning for a symbolic power of a square matrix left unevaluated: a formula needs
/// the exponent declared a positive integer (see [`positive_integer_for`]). Silent
/// when the name is a constant, when it is already declared a positive integer — a matrix
/// with no formula, nilpotent or zero, stays as typed silently —, when the base is not a
/// square matrix, and when the exponent is not a single name.
fn symbolic_power_warning(children: &[Expr], settings: &EvalSettings, warnings: &mut Vec<Text>) {
    let [base, exp] = children else {
        return;
    };
    let Expr::Sym(name) = exp else {
        return;
    };
    let name = name.as_str();
    if CONSTANTS.contains(&name) || !is_matrix(base) {
        return;
    }
    if positive_integer_for(settings, name) {
        return;
    }
    // The conversion decided the shape, so only a square matrix warns.
    let Ok((_, m, _)) = matrix_arg(base, settings) else {
        return;
    };
    let (nrows, ncols) = m.shape();
    if nrows != ncols {
        return;
    }
    warnings.push(text!(
        "msg-engine-declare-positive-integer",
        "to get a formula, declare {name} :∈ Integer (0, inf)",
        name
    ));
}

// ---------------------------------------------------------------- a matrix and a number

/// The warning for a sum of a vector or matrix and a number left unevaluated. For a
/// square matrix with exactly one number operand the text suggests
/// `<number>*identity_matrix(n)`, with the number as canonical text; any other shape
/// gives no suggestion. An operand that is itself matrix-valued or holds a list is
/// not a number.
fn add_number_warning(children: &[Expr], warnings: &mut Vec<Text>) {
    // The first matrix operand, found before any subtree walk: a sum without one warns nothing.
    let Some(matrix) = children
        .iter()
        .map(|child| negated_matrix(child).unwrap_or(child))
        .find(|operand| is_matrix(operand))
    else {
        return;
    };
    let numbers: Vec<&Expr> = children
        .iter()
        .filter(|child| !is_matrix(negated_matrix(child).unwrap_or(child)) && !holds_list(child))
        .collect();
    if numbers.is_empty() {
        return;
    }
    let base = match matrix {
        Expr::Node(Head::Vector, _) => text!(
            "msg-engine-add-number-vector",
            "a vector and a number cannot be added"
        ),
        _ => text!(
            "msg-engine-add-number-matrix",
            "a matrix and a number cannot be added"
        ),
    };
    // The suggestion belongs to a square matrix with exactly one number operand.
    let hint = match (shape_dims(matrix), numbers.as_slice()) {
        (Some((false, nrows, ncols)), [number]) if nrows == ncols => {
            let scalar = print_canonical(number);
            let n = nrows;
            Some(text!(
                "msg-engine-use-identity",
                "use {scalar}*identity_matrix({n})",
                scalar,
                n
            ))
        }
        _ => None,
    };
    match hint {
        Some(hint) => {
            if let Some(joined) = Text::join([base, hint], "; ") {
                warnings.push(joined);
            }
        }
        None => warnings.push(base),
    }
}

// ---------------------------------------------------------------- eigenvalues as roots

/// The warning for an eigenvalue equation `w = λ` left holding a `RootOf`: the exact
/// value is a root of a polynomial, which Approximate gives as a number.
fn root_of_equation_warning(children: &[Expr], warnings: &mut Vec<Text>) {
    let [Expr::Sym(var), value] = children else {
        return;
    };
    if var.as_str() != "w" || calls(value, ROOT_OF) == 0 {
        return;
    }
    warnings.push(text!(
        "msg-engine-eigen-roots",
        "the exact values are roots of a polynomial; Approximate gives them as numbers"
    ));
}

/// The warnings for a `vector` call left unevaluated. The one-bound form
/// `vector(e, k, n)` needs `n` as a count (see [`count_warning`]); in the range
/// forms the trailing arguments are bounds and a step, which may be any exact
/// numbers, so only a list or matrix warns there.
fn vector_warnings(children: &[Expr], warnings: &mut Vec<Text>) {
    if !generator_bounds_checked(children) {
        return;
    }
    let [_, _, rest @ ..] = children else {
        return;
    };
    match rest {
        [count] => count_warning("vector", count, warnings),
        bounds => {
            for bound in bounds {
                needs_number_warning("vector", bound, warnings);
            }
        }
    }
}

/// The warnings for an `iterate` or `iterates` call left unevaluated: its count can
/// never work. The start may be anything, so only the count of the four-argument
/// form is checked; the count-less `iterates(f, x, x0)` runs until a term repeats.
fn iterate_warnings(name: &str, children: &[Expr], warnings: &mut Vec<Text>) {
    if !generator_bounds_checked(children) {
        return;
    }
    if let [_, _, _, count] = children {
        count_warning(name, count, warnings);
    }
}

/// Whether the bounds of a generator call left unevaluated are checked: the call is
/// well formed (its variable is a symbol) and no value given to the variable is
/// blocked inside its body (see [`super::lists::holds_open_binder`]). A call whose
/// body holds such an open binder stays as typed whatever its bounds are, so they
/// are not what keeps it from working.
fn generator_bounds_checked(children: &[Expr]) -> bool {
    let [body, Expr::Sym(var), ..] = children else {
        return false;
    };
    !super::lists::holds_open_binder(body, var)
}

/// The warning for a count that can never work: a list or matrix, or a literal
/// number that is not a non-negative whole number. Anything else — a symbol, an
/// expression that may still get a value — stays silent.
fn count_warning(name: &str, count: &Expr, warnings: &mut Vec<Text>) {
    if needs_number_warning(name, count, warnings) {
        return;
    }
    if let Some(value) = numeric_value(count)
        && (!value.is_integer() || value.numer().sign() == Sign::Minus)
    {
        warnings.push(text!(
            "msg-engine-count-whole",
            "`{name}` needs a non-negative whole number for its count",
            name
        ));
    }
}

/// The warning for a list or matrix where a number belongs; whether it warned.
fn needs_number_warning(name: &str, arg: &Expr, warnings: &mut Vec<Text>) -> bool {
    let Some(kind) = list_kind(arg) else {
        return false;
    };
    warnings.push(wrong_kind(
        "msg-engine-needs-number",
        format!("`{name}` needs a number, not a {kind}"),
        name,
        kind,
    ));
    true
}
