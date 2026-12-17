//! Derive built-ins that are not implemented are reserved names: any use is the error
//! `NotImplemented`, in both input modes, never a product of letters or a variable.

use acas_expr::build::*;
use acas_expr::names::{
    GREEK_NAMES, UNIMPLEMENTED_FUNCTIONS, UserNames, canonical_function, is_builtin_function,
    is_unimplemented_function, split_character_mode,
};
use acas_expr::parser::ParseContext;
use acas_expr::{ParseError, ParseErrorKind};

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
        "asec",
        "step",
        "trace",
        "if",
        "sech",
        "perm",
        "cross",
        "dimension",
        "identity_matrix",
        "element",
        "charpoly",
        "grad",
        "numerator",
        "append",
    ] {
        let input = format!("{name}(2)");
        not_implemented(&parse_err(&input, &char_ctx()), name, 0..name.len());
        not_implemented(&parse_err(&input, &word_ctx()), name, 0..name.len());
    }
}

#[test]
fn a_call_with_several_arguments_is_the_same_error() {
    not_implemented(&parse_err("perm(5,2)", &char_ctx()), "perm", 0..4);
    not_implemented(&parse_err("if(x>0,x,0)", &char_ctx()), "if", 0..2);
    not_implemented(
        &parse_err("cross([1,2,3],[4,5,6])", &word_ctx()),
        "cross",
        0..5,
    );
    not_implemented(&parse_err("step(x)+1", &word_ctx()), "step", 0..4);
}

#[test]
fn a_reserved_name_inside_an_expression_keeps_its_own_span() {
    not_implemented(&parse_err("a*step(2)", &char_ctx()), "step", 2..6);
    not_implemented(&parse_err("2step(x)", &char_ctx()), "step", 1..5);
    not_implemented(&parse_err("1+sech(x)", &word_ctx()), "sech", 2..6);
    not_implemented(&parse_err("sin(trace(m))", &word_ctx()), "trace", 4..9);
}

#[test]
fn the_message_names_the_function() {
    let err = parse_err("asec(2)", &char_ctx());
    assert_eq!(
        err.to_string(),
        "`asec` is a Derive function that AkinoCAS does not implement"
    );
}

// ---- a bare name ----

#[test]
fn a_bare_reserved_name_is_an_error() {
    not_implemented(&parse_err("trace", &word_ctx()), "trace", 0..5);
    not_implemented(&parse_err("2+step", &word_ctx()), "step", 2..6);
    not_implemented(&parse_err("step", &char_ctx()), "step", 0..4);
}

#[test]
fn in_word_mode_a_longer_name_is_a_variable() {
    assert_eq!(parse_ok("stepx", &word_ctx()), sym("stepx"));
    assert_eq!(parse_ok("traces", &word_ctx()), sym("traces"));
    assert_eq!(parse_ok("my_step", &word_ctx()), sym("my_step"));
}

// ---- character mode splits the letters at the longest match ----

#[test]
fn character_mode_splits_a_reserved_name_as_one_part() {
    let user = UserNames::new();
    assert_eq!(split_character_mode("step", &user), vec![0..4]);
    assert_eq!(split_character_mode("stepx", &user), vec![0..4, 4..5]);
    assert_eq!(split_character_mode("xasec", &user), vec![0..1, 1..5]);
    assert_eq!(split_character_mode("ifx", &user), vec![0..2, 2..3]);
    assert_eq!(split_character_mode("dimension", &user), vec![0..9]);
}

#[test]
fn character_mode_letters_of_a_reserved_name_are_no_longer_a_product() {
    not_implemented(&parse_err("stepx", &char_ctx()), "step", 0..4);
    not_implemented(&parse_err("asecx", &char_ctx()), "asec", 0..4);
    not_implemented(&parse_err("xdiv", &char_ctx()), "div", 1..4);
}

// ---- chi is also a Greek letter ----

#[test]
fn chi_is_the_greek_variable_in_word_mode_until_a_parenthesis_follows() {
    assert_eq!(parse_ok("chi", &word_ctx()), sym("chi"));
    assert_eq!(parse_ok("χ", &word_ctx()), sym("chi"));
    assert_eq!(parse_ok("2chi", &word_ctx()), mul(vec![int(2), sym("chi")]));
    not_implemented(&parse_err("chi(1,x,3)", &word_ctx()), "chi", 0..3);
}

#[test]
fn chi_is_the_function_name_in_character_mode() {
    not_implemented(&parse_err("chi(1,x,3)", &char_ctx()), "chi", 0..3);
    not_implemented(&parse_err("chi", &char_ctx()), "chi", 0..3);
    assert_eq!(parse_ok("χ", &char_ctx()), sym("chi"));
}

// ---- no definition or declaration of a reserved name ----

#[test]
fn a_reserved_name_cannot_be_defined_or_declared() {
    for ctx in [char_ctx(), word_ctx()] {
        not_implemented(&parse_err("step := 3", &ctx), "step", 0..4);
        not_implemented(&parse_err("step(x) := x", &ctx), "step", 0..4);
        not_implemented(&parse_err("f(trace) := 1", &ctx), "trace", 2..7);
        not_implemented(&parse_err("step :∈ Real", &ctx), "step", 0..4);
    }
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

#[test]
fn the_only_greek_name_in_the_table_is_chi() {
    for name in UNIMPLEMENTED_FUNCTIONS {
        if GREEK_NAMES.contains(name) {
            assert_eq!(*name, "chi");
        }
    }
}

/// The names of Derive 3.14's function list (`DERIVE.HLP`), lowercase.
#[rustfmt::skip]
const DERIVE_FUNCTIONS: &[&str] = &[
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

/// The Derive functions left out on purpose: statistics, finance, the Boolean operators and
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
fn every_derive_function_is_implemented_reserved_or_out_of_scope() {
    for name in DERIVE_FUNCTIONS {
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
