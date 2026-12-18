//! `if`, `step` and `chi`: `if` is `piecewise` spelled with the condition first, `step` and
//! `chi` are built-in functions of one and three arguments. `chi` is also the Greek letter.

use acas_expr::build::*;
use acas_expr::names::{builtin_accepts, is_builtin_function, is_unimplemented_function};
use acas_expr::parser::ParseContext;
use acas_expr::{ParseErrorKind, print_canonical};

mod common;
use common::{parse_err, parse_ok, word_ctx, x};

fn modes() -> [ParseContext<'static>; 2] {
    [ParseContext::default(), word_ctx()]
}

#[test]
fn the_names_are_built_in_and_no_longer_reserved() {
    for name in ["if", "step", "chi"] {
        assert!(is_builtin_function(name), "{name}");
        assert!(!is_unimplemented_function(name), "{name}");
    }
}

#[test]
fn argument_counts() {
    assert!(builtin_accepts("step", 1) && !builtin_accepts("step", 2));
    assert!(builtin_accepts("chi", 3) && !builtin_accepts("chi", 1) && !builtin_accepts("chi", 2));
    assert!(builtin_accepts("if", 1) && builtin_accepts("if", 3));
    assert!(!builtin_accepts("if", 2) && !builtin_accepts("if", 4));
}

// ---- if ----

#[test]
fn if_with_three_arguments_is_a_piecewise_with_the_condition_first() {
    for ctx in modes() {
        assert_eq!(
            parse_ok("if(x>0,x,0)", &ctx),
            parse_ok("piecewise(x,x>0,0)", &ctx)
        );
        assert_eq!(
            parse_ok("if(x=1,2,3)", &ctx),
            parse_ok("piecewise(2,x=1,3)", &ctx)
        );
    }
}

#[test]
fn if_with_one_argument_is_one_or_zero() {
    for ctx in modes() {
        assert_eq!(
            parse_ok("if(x>0)", &ctx),
            parse_ok("piecewise(1,x>0,0)", &ctx)
        );
    }
}

#[test]
fn the_branches_may_hold_relations_and_sums() {
    for ctx in modes() {
        assert_eq!(
            parse_ok("if(x<1,x^2+1,2x)", &ctx),
            parse_ok("piecewise(x^2+1,x<1,2x)", &ctx)
        );
    }
}

#[test]
fn if_prints_as_the_piecewise_it_is() {
    assert_eq!(
        print_canonical(&parse_ok("if(x>0,x,0)", &word_ctx())),
        "piecewise(x, x > 0, 0)"
    );
}

#[test]
fn a_condition_that_is_not_a_relation_is_an_error() {
    for ctx in modes() {
        let err = parse_err("if(x,1,2)", &ctx);
        assert_eq!(err.kind, ParseErrorKind::ConditionNotRelation, "{err:?}");
    }
}

#[test]
fn a_wrong_argument_count_of_if_is_an_error() {
    for input in ["if(x>0,1)", "if(x>0,1,2,3)"] {
        let err = parse_err(input, &word_ctx());
        assert!(
            matches!(err.kind, ParseErrorKind::ArgumentCount { .. }),
            "{input}: {err:?}"
        );
    }
}

// ---- step and chi ----

#[test]
fn step_and_chi_calls_parse_in_both_modes() {
    for ctx in modes() {
        assert_eq!(parse_ok("step(x)", &ctx), func("step", vec![x()]));
        // Before `(` `chi` stays one name in character mode too, so the call parses the
        // same way in both modes.
        assert_eq!(
            parse_ok("chi(a,x,b)", &ctx),
            func("chi", vec![sym("a"), x(), sym("b")])
        );
        // `chi` takes three arguments, so `chi(x)` is an ArgumentCount error in both modes.
        let err = parse_err("chi(x)", &ctx);
        assert!(
            matches!(err.kind, ParseErrorKind::ArgumentCount { .. }),
            "{err:?}"
        );
    }
}

#[test]
fn step_takes_a_simple_argument_without_parentheses() {
    assert_eq!(parse_ok("step x", &word_ctx()), func("step", vec![x()]));
    assert_eq!(
        parse_ok("stepx", &ParseContext::default()),
        func("step", vec![x()])
    );
}

#[test]
fn chi_alone_is_the_greek_variable_in_word_mode() {
    assert_eq!(parse_ok("chi", &word_ctx()), sym("chi"));
    assert_eq!(parse_ok("2chi", &word_ctx()), mul(vec![int(2), sym("chi")]));
    assert_eq!(parse_ok("χ", &word_ctx()), sym("chi"));
    assert_eq!(parse_ok("χ", &ParseContext::default()), sym("chi"));
}

#[test]
fn chi_before_a_parenthesis_is_the_function() {
    for ctx in modes() {
        assert_eq!(
            parse_ok("chi(a,x,b)", &ctx),
            func("chi", vec![sym("a"), x(), sym("b")])
        );
        // A space before `(` changes nothing, as for `sin (x)`.
        assert_eq!(
            parse_ok("chi (a,x,b)", &ctx),
            func("chi", vec![sym("a"), x(), sym("b")])
        );
    }
}

#[test]
fn a_wrong_argument_count_of_chi_or_step_is_an_error() {
    for ctx in modes() {
        for input in ["chi(1,x)", "chi(x)", "step(1,2)"] {
            let err = parse_err(input, &ctx);
            assert!(
                matches!(err.kind, ParseErrorKind::ArgumentCount { .. }),
                "{input}: {err:?}"
            );
        }
    }
}
