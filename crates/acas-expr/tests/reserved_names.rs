//! Built-ins that are not implemented are reserved names: any use is the error
//! `NotImplemented`, in both input modes, never a product of letters or a variable.

use acas_expr::build::*;
use acas_expr::names::{
    UNIMPLEMENTED_FUNCTIONS, UserNames, builtin_accepts, canonical_function, is_builtin_function,
    is_unimplemented_function, reserved_bound_variable, split_character_mode,
};
use acas_expr::parser::ParseContext;
use acas_expr::{Head, Name, ParseError, ParseErrorKind};

mod common;
use common::{parse_err, parse_ok, word_ctx, x};

fn char_ctx() -> ParseContext<'static> {
    ParseContext::default()
}

fn not_implemented(err: &ParseError, name: &str, span: std::ops::Range<usize>) {
    assert_eq!(
        err.kind,
        ParseErrorKind::NotImplemented {
            name: name.to_string()
        },
        "{err:?}"
    );
    assert_eq!(err.span, span, "{err:?}");
}

// ---- a call ----

#[test]
fn a_call_of_a_reserved_name_is_an_error_in_both_modes() {
    for name in [
        "grad",
        "curl",
        "prime",
        "div",
        "lhs",
        "rhs",
        "terms",
        "numerator",
        "vector_potential",
        "append",
    ] {
        let input = format!("{name}(2)");
        not_implemented(&parse_err(&input, &char_ctx()), name, 0..name.len());
        not_implemented(&parse_err(&input, &word_ctx()), name, 0..name.len());
    }
}

#[test]
fn a_call_with_several_arguments_is_the_same_error() {
    not_implemented(&parse_err("rhs(5,2)", &char_ctx()), "rhs", 0..3);
    not_implemented(&parse_err("div(x>0,x,0)", &char_ctx()), "div", 0..3);
    not_implemented(
        &parse_err("terms([1,2,3],[4,5,6])", &word_ctx()),
        "terms",
        0..5,
    );
    not_implemented(&parse_err("curl(x)+1", &word_ctx()), "curl", 0..4);
}

#[test]
fn a_reserved_name_inside_an_expression_keeps_its_own_span() {
    not_implemented(&parse_err("a*curl(2)", &char_ctx()), "curl", 2..6);
    not_implemented(&parse_err("2curl(x)", &char_ctx()), "curl", 1..5);
    not_implemented(&parse_err("1+lhs(x)", &word_ctx()), "lhs", 2..5);
    not_implemented(&parse_err("sin(prime(m))", &word_ctx()), "prime", 4..9);
}

#[test]
fn the_message_names_the_function() {
    let err = parse_err("grad(2)", &char_ctx());
    assert_eq!(err.to_string(), "`grad` is not implemented in AkinoCAS");
}

// ---- a bare name ----

#[test]
fn a_bare_reserved_name_is_an_error() {
    not_implemented(&parse_err("prime", &word_ctx()), "prime", 0..5);
    not_implemented(&parse_err("2+curl", &word_ctx()), "curl", 2..6);
    not_implemented(&parse_err("curl", &char_ctx()), "curl", 0..4);
}

#[test]
fn in_word_mode_a_longer_name_is_a_variable() {
    assert_eq!(parse_ok("curlx", &word_ctx()), sym("curlx"));
    assert_eq!(parse_ok("primes", &word_ctx()), sym("primes"));
    assert_eq!(parse_ok("my_curl", &word_ctx()), sym("my_curl"));
}

// ---- character mode splits the letters at the longest match ----

#[test]
fn character_mode_splits_a_reserved_name_as_one_part() {
    let user = UserNames::new();
    assert_eq!(split_character_mode("curl", &user), vec![0..4]);
    assert_eq!(split_character_mode("curlx", &user), vec![0..4, 4..5]);
    assert_eq!(split_character_mode("xgrad", &user), vec![0..1, 1..5]);
    assert_eq!(split_character_mode("divx", &user), vec![0..3, 3..4]);
    assert_eq!(split_character_mode("numerator", &user), vec![0..9]);
}

#[test]
fn character_mode_letters_of_a_reserved_name_are_no_longer_a_product() {
    not_implemented(&parse_err("curlx", &char_ctx()), "curl", 0..4);
    not_implemented(&parse_err("gradx", &char_ctx()), "grad", 0..4);
    not_implemented(&parse_err("xdiv", &char_ctx()), "div", 1..4);
}

// ---- no definition or declaration of a reserved name ----

#[test]
fn a_reserved_name_cannot_be_defined_or_declared() {
    for ctx in [char_ctx(), word_ctx()] {
        not_implemented(&parse_err("curl := 3", &ctx), "curl", 0..4);
        not_implemented(&parse_err("curl(x) := x", &ctx), "curl", 0..4);
        not_implemented(&parse_err("f(prime) := 1", &ctx), "prime", 2..7);
        not_implemented(&parse_err("curl :∈ Real", &ctx), "curl", 0..4);
    }
}

// ---- a reserved constant bound by a solve unknowns vector ----

#[test]
fn a_reserved_unknown_in_a_solve_vector_is_found() {
    // `solve(eq, [i, y])` binds every unknown in the vector, so the reserved constant is found
    // even though the binder has no single bound variable — also when nested in a larger tree.
    let solve = func(
        "solve",
        vec![eq(x(), int(1)), vector(vec![sym("i"), sym("y")])],
    );
    assert_eq!(reserved_bound_variable(&solve).map(Name::as_str), Some("i"));
    let nested = add(vec![int(1), solve]);
    assert_eq!(
        reserved_bound_variable(&nested).map(Name::as_str),
        Some("i")
    );
    let solve = func(
        "solve",
        vec![eq(x(), int(1)), vector(vec![sym("y"), sym("e")])],
    );
    assert_eq!(reserved_bound_variable(&solve).map(Name::as_str), Some("e"));
    // Ordinary unknowns are fine.
    let solve = func("solve", vec![eq(x(), int(1)), vector(vec![x(), sym("y")])]);
    assert_eq!(reserved_bound_variable(&solve), None);
    // A binder other than `solve` binds nothing in a vector child 1.
    let sum = node(
        Head::Sum,
        vec![sym("i"), vector(vec![sym("i")]), int(1), int(3)],
    );
    assert_eq!(reserved_bound_variable(&sum), None);
}

// ---- what is not reserved ----

#[test]
fn an_unknown_name_before_a_parenthesis_is_still_a_product() {
    // Statistics, finance and the utility-file functions are out of scope: F1 reads them as products.
    for name in ["average", "var", "pmt", "tangent", "outer", "foo"] {
        let input = format!("{name}(3)");
        let e = parse_ok(&input, &word_ctx());
        assert_eq!(e, mul(vec![sym(name), int(3)]), "{input}");
    }
}

#[test]
fn a_function_of_the_table_that_is_implemented_still_parses() {
    assert_eq!(parse_ok("sin(x)", &word_ctx()), func("sin", vec![x()]));
    assert_eq!(
        parse_ok("comb(5,2)", &char_ctx()),
        func("comb", vec![int(5), int(2)])
    );
}

// ---- spelling aliases ----

#[test]
fn dif_product_and_erfc_are_spellings_of_diff_prod_and_erfc() {
    for ctx in [char_ctx(), word_ctx()] {
        assert_eq!(parse_ok("dif(x^2,x)", &ctx), parse_ok("diff(x^2,x)", &ctx));
        assert_eq!(
            parse_ok("product(n,n,1,5)", &ctx),
            parse_ok("prod(n,n,1,5)", &ctx)
        );
        assert_eq!(parse_ok("erfc(x)", &ctx), parse_ok("Erfc(x)", &ctx));
    }
}

#[test]
fn the_aliases_are_known_function_aliases() {
    assert_eq!(canonical_function("dif"), Some("diff"));
    assert_eq!(canonical_function("product"), Some("prod"));
    assert_eq!(canonical_function("erfc"), Some("Erfc"));
}

#[test]
fn rref_is_a_spelling_of_row_reduce() {
    for ctx in [char_ctx(), word_ctx()] {
        assert_eq!(
            parse_ok("rref([[1,2],[3,4]])", &ctx),
            parse_ok("row_reduce([[1,2],[3,4]])", &ctx)
        );
    }
    assert_eq!(canonical_function("rref"), Some("row_reduce"));
}

// ---- the table ----

#[test]
fn the_table_has_no_duplicates_and_no_implemented_name() {
    let mut seen = std::collections::BTreeSet::new();
    for name in UNIMPLEMENTED_FUNCTIONS {
        assert!(seen.insert(*name), "{name} is listed twice");
        assert!(is_unimplemented_function(name));
        assert!(
            !is_builtin_function(name),
            "{name} is implemented: remove it from UNIMPLEMENTED_FUNCTIONS"
        );
        assert!(
            canonical_function(name).is_none(),
            "{name} is an alias, not a reserved name"
        );
    }
    assert!(!is_unimplemented_function("sin"));
    assert!(!is_unimplemented_function("average"));
}

/// The engine's full function list, lowercase.
#[rustfmt::skip]
const ENGINE_FUNCTIONS: &[&str] = &[
    "sqrt", "exp", "ln", "log", "sin", "cos", "tan", "cot", "sec", "csc", "atan", "acot",
    "asin", "acos", "asec", "acsc", "sinh", "cosh", "tanh", "coth", "sech", "csch", "asinh",
    "acosh", "atanh", "acoth", "asech", "acsch", "abs", "sign", "max", "min", "step", "chi",
    "floor", "mod", "mods", "re", "im", "conj", "phase", "gamma", "perm", "comb", "random",
    "average", "rms", "var", "stdev", "fit", "erf", "erfc", "normal", "zeta", "pval", "fval",
    "pmt", "nper", "rate", "gcd", "lcm", "prime", "next_prime", "numerator", "denominator",
    "quotient", "remainder", "poly_gcd", "terms", "factors", "variables", "lhs", "rhs", "lim",
    "dif", "taylor", "int", "sum", "product", "vector", "identity_matrix", "dimension",
    "element", "append", "delete_element", "insert_element", "replace_element",
    "reverse_vector", "select", "cross", "det", "trace", "row_reduce", "charpoly",
    "eigenvalues", "grad", "div", "laplacian", "curl", "potential", "vector_potential",
    "approx", "expand", "factor", "iterates", "iterate", "if", "solve", "not", "and", "or",
    "xor", "imp", "truth_table",
];

/// The functions left out on purpose: statistics, finance, the Boolean operators and
/// functions, and `zeta` (a Greek letter here; the function is `Zeta`).
const OUT_OF_SCOPE: &[&str] = &[
    "average",
    "rms",
    "var",
    "stdev",
    "fit",
    "normal",
    "pval",
    "fval",
    "pmt",
    "nper",
    "rate",
    "not",
    "and",
    "or",
    "xor",
    "imp",
    "truth_table",
    "zeta",
];

#[test]
fn every_function_name_is_implemented_reserved_or_out_of_scope() {
    for name in ENGINE_FUNCTIONS {
        let known = is_builtin_function(name)
            || canonical_function(name).is_some()
            || is_unimplemented_function(name)
            || OUT_OF_SCOPE.contains(name);
        assert!(known, "{name} reads as a product of letters");
    }
}

#[test]
fn a_name_out_of_scope_is_not_reserved() {
    for name in OUT_OF_SCOPE {
        assert!(!is_unimplemented_function(name), "{name}");
    }
}

// ---- the matrix functions ----

#[test]
fn rank_and_nullspace_are_functions_in_both_modes() {
    for ctx in [char_ctx(), word_ctx()] {
        for name in ["rank", "nullspace"] {
            assert!(is_builtin_function(name), "{name}");
            assert_eq!(parse_ok(&format!("{name}(x)"), &ctx), func(name, vec![x()]));
        }
    }
}

#[test]
fn adjugate_takes_a_matrix_minor_and_cofactor_a_row_and_a_column_too() {
    for ctx in [char_ctx(), word_ctx()] {
        assert_eq!(parse_ok("adjugate(x)", &ctx), func("adjugate", vec![x()]));
        for name in ["minor", "cofactor"] {
            assert_eq!(
                parse_ok(&format!("{name}(x,1,2)"), &ctx),
                func(name, vec![x(), int(1), int(2)])
            );
            assert!(builtin_accepts(name, 3), "{name}");
            assert!(!builtin_accepts(name, 1), "{name}");
        }
    }
}

#[test]
fn eigenvectors_is_a_function_also_spelled_eigenvects() {
    for ctx in [char_ctx(), word_ctx()] {
        assert_eq!(
            parse_ok("eigenvectors(x)", &ctx),
            func("eigenvectors", vec![x()])
        );
        assert_eq!(
            parse_ok("eigenvects(x)", &ctx),
            func("eigenvectors", vec![x()])
        );
    }
    assert_eq!(canonical_function("eigenvects"), Some("eigenvectors"));
}
