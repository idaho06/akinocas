//! The constant `eulergamma` (Euler's constant, shown γ): its aliases, the known-name splitting
//! in character mode, the reserved names, free variables and the two display printers.

use acas_expr::build::{int, mul, sym};
use acas_expr::parser::{InputMode, ParseContext};
use acas_expr::{
    Expr, MathTheme, ParseErrorKind, free_variable_names, parse_canonical, print_canonical,
    print_latex, print_mathml,
};

mod common;
use common::{parse_err, parse_ok, word_ctx};

/// Parses `input` in character mode (the default) or word mode.
fn typed(input: &str, mode: InputMode) -> Expr {
    let ctx = match mode {
        InputMode::Word => word_ctx(),
        InputMode::Character => ParseContext::default(),
    };
    parse_ok(input, &ctx)
}

const MODES: [InputMode; 2] = [InputMode::Character, InputMode::Word];

#[test]
fn every_spelling_parses_to_the_one_constant_in_both_modes() {
    for mode in MODES {
        for name in ["eulergamma", "EulerGamma", "euler_gamma"] {
            assert_eq!(typed(name, mode), sym("eulergamma"), "{name}");
        }
    }
    assert_eq!(print_canonical(&sym("eulergamma")), "eulergamma");
    assert_eq!(parse_canonical("eulergamma").unwrap(), sym("eulergamma"));
}

#[test]
fn character_mode_keeps_the_name_whole() {
    let constant = sym("eulergamma");
    for name in ["2eulergamma", "2EulerGamma", "2euler_gamma"] {
        assert_eq!(
            typed(name, InputMode::Character),
            mul(vec![int(2), constant.clone()]),
            "{name}"
        );
    }
    assert_eq!(
        typed("eulergammax", InputMode::Character),
        mul(vec![constant.clone(), sym("x")])
    );
    // Not the Gamma function: the whole name comes before `gamma(`.
    assert_eq!(
        typed("eulergamma(2)", InputMode::Character),
        mul(vec![constant, int(2)])
    );
}

#[test]
fn the_name_is_reserved_and_not_a_variable() {
    let ctx = ParseContext::default();
    for name in ["eulergamma", "EulerGamma", "euler_gamma"] {
        let error = parse_err(&format!("{name} := 1"), &ctx);
        assert_eq!(error.kind, ParseErrorKind::ReservedName, "{name}");
    }
    let sum = typed("x + eulergamma", InputMode::Character);
    let names = free_variable_names(&sum);
    assert_eq!(names.len(), 1, "{names:?}");
}

#[test]
fn the_display_shows_the_letter_gamma() {
    let theme = MathTheme::default();
    assert_eq!(print_latex(&sym("eulergamma")), r"\gamma");
    assert_eq!(
        print_mathml(&sym("eulergamma"), None, &theme),
        r#"<math display="block"><mi>γ</mi></math>"#
    );
    // It shows as one letter, so it takes no multiplication sign beside another.
    let product = typed("x eulergamma", InputMode::Character);
    assert!(!print_latex(&product).contains("cdot"));
}
