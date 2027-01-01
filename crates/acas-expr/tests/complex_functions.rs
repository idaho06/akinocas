//! The complex-part functions `re`, `im`, `conj` and `phase` and the aliases `conjugate` and
//! `arg`: parsing in both input modes, the alias normalization, the reserved names, argument
//! counts, known-name splitting in character mode, free variables, the canonical round trip and
//! the display printers.

use acas_expr::build::{add, func, int, mul, sym};
use acas_expr::names::{UserNames, is_builtin_function, split_character_mode};
use acas_expr::parser::{InputMode, ParseContext};
use acas_expr::{
    Expr, MathTheme, ParseErrorKind, free_variable_names, parse_canonical, print_canonical,
    print_latex, print_mathml,
};

mod common;
use common::{parse_err, parse_ok, word_ctx};

const MODES: [InputMode; 2] = [InputMode::Character, InputMode::Word];
const CANONICAL: [&str; 4] = ["re", "im", "conj", "phase"];

fn typed(input: &str, mode: InputMode) -> Expr {
    let ctx = match mode {
        InputMode::Word => word_ctx(),
        InputMode::Character => ParseContext::default(),
    };
    parse_ok(input, &ctx)
}

fn canonical(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("parse_canonical({text:?}): {e}"))
}

fn z() -> Expr {
    sym("z")
}

/// The MathML body of `expr`, without the `<math>` wrapper.
fn mathml(expr: &Expr) -> String {
    let doc = print_mathml(expr, None, &MathTheme::default());
    doc.strip_prefix(r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">"#)
        .and_then(|d| d.strip_suffix("</math>"))
        .unwrap_or_else(|| panic!("not a block <math> document: {doc}"))
        .to_string()
}

// ---- parsing ----

#[test]
fn the_four_names_are_built_in_functions() {
    for name in CANONICAL {
        assert!(is_builtin_function(name), "{name}");
    }
}

#[test]
fn a_call_parses_in_both_modes() {
    for mode in MODES {
        for name in CANONICAL {
            assert_eq!(
                typed(&format!("{name}(z)"), mode),
                func(name, vec![z()]),
                "{name}(z)"
            );
        }
        assert_eq!(
            typed("re(3+4i)", mode),
            func("re", vec![add(vec![int(3), mul(vec![int(4), sym("i")])])])
        );
    }
}

#[test]
fn one_simple_argument_needs_no_parentheses() {
    // As for every built-in function: `re z` is `re(z)`.
    for mode in MODES {
        assert_eq!(typed("re z", mode), func("re", vec![z()]));
        assert_eq!(typed("conj z", mode), func("conj", vec![z()]));
    }
}

#[test]
fn the_aliases_parse_to_the_canonical_functions_in_both_modes() {
    for mode in MODES {
        assert_eq!(typed("conjugate(z)", mode), func("conj", vec![z()]));
        assert_eq!(typed("arg(z)", mode), func("phase", vec![z()]));
        assert_eq!(typed("conjugate(x+i*y)", mode), typed("conj(x+i*y)", mode));
    }
}

#[test]
fn the_functions_nest_and_combine_with_arithmetic() {
    for mode in MODES {
        assert_eq!(
            typed("re(z)^2+im(z)^2", mode),
            typed("(re(z))^2+(im(z))^2", mode)
        );
        assert_eq!(
            typed("conj(conj(z))", mode),
            func("conj", vec![func("conj", vec![z()])])
        );
    }
}

#[test]
fn a_wrong_argument_count_is_an_error() {
    for mode in MODES {
        for name in ["re", "im", "conj", "phase", "arg", "conjugate"] {
            let ctx = match mode {
                InputMode::Word => word_ctx(),
                InputMode::Character => ParseContext::default(),
            };
            let e = parse_err(&format!("{name}(a, b)"), &ctx);
            let ParseErrorKind::ArgumentCount { found, .. } = e.kind else {
                panic!("{name}: expected ArgumentCount, got {:?}", e.kind);
            };
            assert_eq!(found, 2, "{name}");
        }
    }
}

// ---- known names in character mode ----

#[test]
fn the_names_and_aliases_are_known_names_in_character_mode() {
    let user = UserNames::new();
    for name in ["re", "im", "conj", "phase", "conjugate", "arg"] {
        let parts = split_character_mode(name, &user);
        assert_eq!(parts.len(), 1, "{name}");
        assert_eq!(parts[0], 0..name.len(), "{name}");
    }
}

#[test]
fn character_mode_reads_a_product_with_an_adjacent_function_name() {
    // `2re(z)` is 2·re(z); the letters of an explicit product stay variables.
    assert_eq!(
        typed("2re(z)", InputMode::Character),
        mul(vec![int(2), func("re", vec![z()])])
    );
    assert_eq!(
        typed("r*e", InputMode::Character),
        mul(vec![sym("r"), sym("e")])
    );
    assert_eq!(
        typed("i*m", InputMode::Character),
        mul(vec![sym("i"), sym("m")])
    );
}

// ---- reserved names ----

#[test]
fn the_function_names_and_aliases_are_reserved() {
    let ctx = ParseContext::default();
    for name in ["re", "im", "conj", "phase", "conjugate", "arg"] {
        let e = parse_err(&format!("{name} := 1"), &ctx);
        assert_eq!(e.kind, ParseErrorKind::ReservedName, "{name}");
        assert_eq!(e.span, 0..name.len(), "{name}");
        let e = parse_err(&format!("f({name}) := 1"), &ctx);
        assert_eq!(
            e.kind,
            ParseErrorKind::ReservedName,
            "{name} as a parameter"
        );
        assert_eq!(e.span, 2..2 + name.len(), "{name} as a parameter");
    }
}

// ---- free variables ----

#[test]
fn the_function_names_are_not_free_variables() {
    let e = typed("re(z) + conjugate(w) + arg(v)", InputMode::Word);
    let names: Vec<String> = free_variable_names(&e)
        .into_iter()
        .map(|n| n.as_str().to_owned())
        .collect();
    assert_eq!(names, ["v", "w", "z"]);
}

// ---- canonical text ----

#[test]
fn the_canonical_text_holds_only_the_canonical_names_and_round_trips() {
    for name in CANONICAL {
        let text = format!("{name}(z)");
        assert_eq!(canonical(&text), func(name, vec![z()]), "{text}");
        assert_eq!(print_canonical(&func(name, vec![z()])), text);
    }
    assert_eq!(
        print_canonical(&typed("conjugate(z)", InputMode::Character)),
        "conj(z)"
    );
    assert_eq!(
        print_canonical(&typed("arg(z)", InputMode::Word)),
        "phase(z)"
    );
}

// ---- display ----

#[test]
fn latex_shows_re_and_im_as_operators_and_phase_as_arg() {
    assert_eq!(print_latex(&canonical("re(z)")), r"\operatorname{Re}(z)");
    assert_eq!(print_latex(&canonical("im(z)")), r"\operatorname{Im}(z)");
    assert_eq!(print_latex(&canonical("phase(z)")), r"\arg(z)");
}

#[test]
fn latex_shows_a_conjugate_as_an_overline() {
    assert_eq!(print_latex(&canonical("conj(z)")), r"\overline{z}");
    assert_eq!(print_latex(&canonical("conj(x+y)")), r"\overline{x + y}");
    assert_eq!(print_latex(&canonical("conj(z)^2")), r"\overline{z}^{2}");
}

#[test]
fn mathml_shows_the_functions_like_other_applications() {
    assert_eq!(
        mathml(&canonical("re(z)")),
        "<mrow><mi>Re</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>z</mi><mo>)</mo></mrow></mrow>"
    );
    assert_eq!(
        mathml(&canonical("im(z)")),
        "<mrow><mi>Im</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>z</mi><mo>)</mo></mrow></mrow>"
    );
    assert_eq!(
        mathml(&canonical("phase(z)")),
        "<mrow><mi>arg</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>z</mi><mo>)</mo></mrow></mrow>"
    );
}

#[test]
fn mathml_shows_a_conjugate_as_an_overline() {
    assert_eq!(
        mathml(&canonical("conj(z)")),
        "<mrow><mover><mi>z</mi><mo>‾</mo></mover></mrow>"
    );
}
