//! `trace`, `dimension`, `element`, `identity_matrix`, `cross` and `perm` are built-in functions
//! with their own argument counts, known in both input modes.

use acas_expr::build::*;
use acas_expr::names::{builtin_accepts, is_builtin_function, is_unimplemented_function};
use acas_expr::parser::ParseContext;
use acas_expr::{ParseErrorKind, print_canonical};

mod common;
use common::{parse_err, parse_ok, word_ctx, x, y};

#[test]
fn the_names_are_built_in_and_no_longer_reserved() {
    for name in [
        "trace",
        "dimension",
        "element",
        "identity_matrix",
        "cross",
        "perm",
    ] {
        assert!(is_builtin_function(name), "{name}");
        assert!(!is_unimplemented_function(name), "{name}");
    }
}

#[test]
fn argument_counts() {
    assert!(builtin_accepts("trace", 1) && !builtin_accepts("trace", 2));
    assert!(builtin_accepts("dimension", 1) && !builtin_accepts("dimension", 2));
    assert!(builtin_accepts("identity_matrix", 1) && !builtin_accepts("identity_matrix", 0));
    assert!(
        builtin_accepts("perm", 2) && !builtin_accepts("perm", 1) && !builtin_accepts("perm", 3)
    );
    assert!(
        builtin_accepts("cross", 2) && !builtin_accepts("cross", 1) && !builtin_accepts("cross", 3)
    );
    assert!(
        builtin_accepts("element", 2)
            && builtin_accepts("element", 3)
            && !builtin_accepts("element", 1)
            && !builtin_accepts("element", 4)
    );
}

#[test]
fn a_call_parses_in_both_modes() {
    for ctx in [ParseContext::default(), word_ctx()] {
        assert_eq!(parse_ok("trace(m)", &ctx), func("trace", vec![sym("m")]));
        assert_eq!(
            parse_ok("dimension(v)", &ctx),
            func("dimension", vec![sym("v")])
        );
        assert_eq!(
            parse_ok("identity_matrix(3)", &ctx),
            func("identity_matrix", vec![int(3)])
        );
        assert_eq!(
            parse_ok("perm(5,2)", &ctx),
            func("perm", vec![int(5), int(2)])
        );
        assert_eq!(parse_ok("cross(x,y)", &ctx), func("cross", vec![x(), y()]));
        assert_eq!(
            parse_ok("element(v,2)", &ctx),
            func("element", vec![sym("v"), int(2)])
        );
        assert_eq!(
            parse_ok("element(m,2,1)", &ctx),
            func("element", vec![sym("m"), int(2), int(1)])
        );
    }
}

#[test]
fn a_wrong_argument_count_is_an_error() {
    for input in [
        "trace(a,b)",
        "perm(5)",
        "cross(a)",
        "element(v)",
        "element(a,b,c,d)",
    ] {
        let err = parse_err(input, &word_ctx());
        assert!(
            matches!(err.kind, ParseErrorKind::ArgumentCount { .. }),
            "{input}: {err:?}"
        );
    }
}

#[test]
fn a_call_prints_as_typed() {
    assert_eq!(
        print_canonical(&func("element", vec![sym("m"), int(2), int(1)])),
        "element(m, 2, 1)"
    );
    assert_eq!(
        print_canonical(&func("identity_matrix", vec![int(3)])),
        "identity_matrix(3)"
    );
}
