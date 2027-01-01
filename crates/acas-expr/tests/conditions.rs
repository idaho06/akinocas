//! Conditions joined by `and` and `or`: the words and the symbols in both input modes, the
//! canonical text and its round trip, the errors for operands that are no condition, and the
//! LaTeX and MathML printers.

use acas_expr::parser::{InputMode, ParseContext, parse, parse_input};
use acas_expr::{
    Expr, Head, MathTheme, ParseErrorKind, is_normal_form, parse_canonical, print_canonical,
    print_latex, print_mathml,
};

const MODES: [InputMode; 2] = [InputMode::Character, InputMode::Word];

const NOT_A_CONDITION: &str = "`and` and `or` join conditions such as x > 0";

fn ctx(mode: InputMode) -> ParseContext<'static> {
    ParseContext {
        input_mode: mode,
        ..Default::default()
    }
}

/// Each input reads as the canonical text beside it, in both modes, and that text reads back as
/// the same expression.
fn assert_reads(cases: &[(&str, &str)]) {
    for mode in MODES {
        for (input, canonical) in cases {
            let e = parse(input, &ctx(mode)).unwrap_or_else(|e| panic!("{mode:?} {input}: {e}"));
            assert!(is_normal_form(&e), "{mode:?} {input}: {e:?}");
            assert_eq!(print_canonical(&e), *canonical, "{mode:?} {input}");
            let back = parse_canonical(canonical).unwrap_or_else(|e| panic!("{canonical}: {e}"));
            assert_eq!(back, e, "{canonical}");
            let json = serde_json::to_string(&e).unwrap();
            assert_eq!(serde_json::from_str::<Expr>(&json).unwrap(), e);
        }
    }
}

#[test]
fn the_words_and_the_symbols_join_conditions() {
    assert_reads(&[
        ("x > 0 and y > 0", "x > 0 and y > 0"),
        ("x>0∧y>0", "x > 0 and y > 0"),
        ("x>0 ∨ x=0", "x > 0 or x = 0"),
    ]);
}

#[test]
fn and_binds_tighter_than_or() {
    assert_reads(&[
        ("a > 0 or b > 0 and c > 0", "a > 0 or b > 0 and c > 0"),
        ("(a > 0 or b > 0) and c > 0", "(a > 0 or b > 0) and c > 0"),
        ("a > 0 or (b > 0 and c > 0)", "a > 0 or b > 0 and c > 0"),
        ("(x > 0 and y > 0) and z > 0", "x > 0 and y > 0 and z > 0"),
    ]);
}

#[test]
fn a_condition_goes_where_a_relation_goes() {
    assert_reads(&[
        ("0 < x < 3 and y > 0", "0 < x < 3 and y > 0"),
        (
            "piecewise(1, x > 0 and x < 1, 0)",
            "piecewise(1, x > 0 and x < 1, 0)",
        ),
        (
            "if(x > 0 or y > 0, 1, 2)",
            "piecewise(1, x > 0 or y > 0, 2)",
        ),
        ("piecewise(1, 0 < x < 3)", "piecewise(1, 0 < x < 3)"),
        ("[x > 0 and y > 0, z = 1]", "[x > 0 and y > 0, z = 1]"),
        ("c := x > 0 or y > 0", "c := x > 0 or y > 0"),
        ("solve(x > 1 and x < 3, x)", "solve(x > 1 and x < 3, x)"),
    ]);
}

#[test]
fn an_operand_that_is_no_condition_is_an_error() {
    for mode in MODES {
        for (input, span) in [
            ("a and b", 0..1),
            ("x > 0 and 3", 10..11),
            ("sin(x) or cos(x)", 0..6),
        ] {
            let e = parse(input, &ctx(mode)).expect_err(input);
            assert_eq!(e.kind.to_string(), NOT_A_CONDITION, "{mode:?} {input}");
            assert_eq!(e.span, span, "{mode:?} {input}");
        }
    }
}

#[test]
fn a_missing_operand_is_a_syntax_error() {
    for mode in MODES {
        for input in ["and", "x > 0 and", "or x > 0", "a*or"] {
            let e = parse(input, &ctx(mode)).expect_err(input);
            assert!(
                matches!(
                    e.kind,
                    ParseErrorKind::UnexpectedEnd | ParseErrorKind::UnexpectedToken
                ),
                "{mode:?} {input}: {:?}",
                e.kind
            );
        }
    }
}

#[test]
fn arithmetic_does_not_apply_to_a_condition() {
    for mode in MODES {
        for input in [
            "(x > 0 and y > 0) + 1",
            "2*(x > 0 or y > 0)",
            "sin((x > 0 and y > 0))",
        ] {
            let e = parse(input, &ctx(mode)).expect_err(input);
            assert_eq!(e.kind, ParseErrorKind::RelationOperand, "{mode:?} {input}");
        }
        // A function argument is read as a sum, so the relation sign is what stops it.
        let input = "sin(x > 0 and y > 0)";
        let e = parse(input, &ctx(mode)).expect_err(input);
        assert_eq!(e.kind, ParseErrorKind::UnexpectedToken, "{mode:?}");
        assert_eq!(e.span, 6..7, "{mode:?}");
    }
}

#[test]
fn and_and_or_are_reserved_names() {
    for mode in MODES {
        for input in ["and := 3", "f(or) := 1", "or :∈ Real"] {
            let e = parse(input, &ctx(mode)).expect_err(input);
            assert_eq!(e.kind, ParseErrorKind::ReservedName, "{mode:?} {input}");
        }
    }
}

#[test]
fn a_condition_is_not_a_guess() {
    for mode in MODES {
        let input = "x > 0 and y > 0 =";
        let e = parse_input(input, &ctx(mode)).expect_err(input);
        assert_eq!(e.kind, ParseErrorKind::ChainedRelation, "{mode:?}");
    }
}

#[test]
fn a_value_is_no_condition_of_piecewise() {
    for mode in MODES {
        let e = parse("piecewise(1, x)", &ctx(mode)).expect_err("piecewise(1, x)");
        assert_eq!(e.kind, ParseErrorKind::ConditionNotRelation, "{mode:?}");
    }
}

#[test]
fn only_a_whole_lower_case_word_is_an_operator() {
    assert_reads_in(InputMode::Character, "candor", "c*a*n*d*o*r");
    for mode in MODES {
        assert_reads_in(mode, "x_and", "x_and");
    }
    assert_reads_in(InputMode::Word, "candor", "candor");
    assert_reads_in(InputMode::Word, "AND", "AND");
}

fn assert_reads_in(mode: InputMode, input: &str, canonical: &str) {
    let e = parse(input, &ctx(mode)).unwrap_or_else(|e| panic!("{mode:?} {input}: {e}"));
    assert_eq!(print_canonical(&e), canonical, "{mode:?} {input}");
}

#[test]
fn latex_and_mathml_show_only_the_symbols() {
    let e = parse_canonical("x > 0 and (y > 0 or z > 0)").unwrap();

    let latex = print_latex(&e);
    for part in ["\\land", "\\lor", "(y"] {
        assert!(latex.contains(part), "{part} in {latex}");
    }
    // The commands `\land` and `\lor` end in the letters of the words.
    let rest = latex.replace("\\land", "").replace("\\lor", "");
    assert!(!rest.contains("and"), "{latex}");
    assert!(!rest.contains("or"), "{latex}");

    let mathml = print_mathml(&e, None, &MathTheme::default());
    for part in ["<mo>∧</mo>", "<mo>∨</mo>", "<mo>(</mo>"] {
        assert!(mathml.contains(part), "{part} in {mathml}");
    }
    assert!(!mathml.contains(">and<"), "{mathml}");
    assert!(!mathml.contains(">or<"), "{mathml}");
}

#[test]
fn a_row_that_holds_a_condition_makes_no_matrix() {
    assert_reads(&[("[[x > 0 and y > 0, 1]]", "[[x > 0 and y > 0, 1]]")]);
    let e = parse_canonical("[[x > 0 or y > 0, 1]]").unwrap();
    assert!(matches!(e, Expr::Node(Head::Vector, _)), "{e:?}");
}
