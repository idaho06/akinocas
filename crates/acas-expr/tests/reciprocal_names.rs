//! `sech`, `csch`, `asec`, `acsc`, `acoth`, `asech` and `acsch` are built-in functions of one
//! argument, known in both input modes, and print as function calls.

use acas_expr::build::*;
use acas_expr::names::{builtin_accepts, is_builtin_function, is_unimplemented_function};
use acas_expr::parser::ParseContext;
use acas_expr::{print_canonical, print_latex};

mod common;
use common::{parse_ok, word_ctx, x};

const NAMES: [&str; 7] = ["sech", "csch", "asec", "acsc", "acoth", "asech", "acsch"];

#[test]
fn the_names_are_built_in_and_no_longer_reserved() {
    for name in NAMES {
        assert!(is_builtin_function(name), "{name}");
        assert!(!is_unimplemented_function(name), "{name}");
        assert!(builtin_accepts(name, 1), "{name}");
        assert!(!builtin_accepts(name, 2), "{name}");
    }
}

#[test]
fn a_call_parses_in_both_modes() {
    for name in NAMES {
        let input = format!("{name}(x)");
        let want = func(name, vec![x()]);
        assert_eq!(parse_ok(&input, &ParseContext::default()), want, "{input}");
        assert_eq!(parse_ok(&input, &word_ctx()), want, "{input}");
    }
}

#[test]
fn a_simple_argument_needs_no_parentheses() {
    assert_eq!(parse_ok("sech x", &word_ctx()), func("sech", vec![x()]));
    assert_eq!(
        parse_ok("asec 2", &ParseContext::default()),
        func("asec", vec![int(2)])
    );
}

#[test]
fn character_mode_reads_the_letters_as_the_function() {
    assert_eq!(
        parse_ok("sechx", &ParseContext::default()),
        func("sech", vec![x()])
    );
}

#[test]
fn a_call_round_trips_through_the_canonical_text() {
    for name in NAMES {
        let expr = func(name, vec![x()]);
        assert_eq!(print_canonical(&expr), format!("{name}(x)"));
    }
}

#[test]
fn latex_prints_the_name_as_an_operator() {
    for name in NAMES {
        let latex = print_latex(&func(name, vec![x()]));
        assert!(latex.contains(name), "{latex}");
    }
}
