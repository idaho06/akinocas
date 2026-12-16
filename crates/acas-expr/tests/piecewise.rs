//! `piecewise(v1, c1, v2, c2, …)`: a built-in function in every input mode whose odd arguments
//! are relations. An odd argument count adds a final `else` value. Free variables, substitution,
//! the canonical text, the JSON form and the LaTeX and MathML printers treat it like any other
//! function, and the printers show the cases as a braced table.

use std::collections::BTreeSet;

use acas_expr::build::*;
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{
    Expr, Head, MathTheme, Name, ParseErrorKind, free_variables, is_normal_form, parse_canonical,
    print_canonical, print_latex, print_mathml, substitute,
};

fn ctx(mode: InputMode) -> ParseContext<'static> {
    ParseContext {
        input_mode: mode,
        ..Default::default()
    }
}

fn p(text: &str) -> Expr {
    let e = parse(text, &ctx(InputMode::Word)).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert!(is_normal_form(&e), "{text}: {e:?}");
    e
}

fn free(expr: &Expr) -> Vec<String> {
    let names: BTreeSet<Name> = free_variables(expr);
    names.iter().map(|n| n.as_str().to_owned()).collect()
}

fn x() -> Expr {
    sym("x")
}

fn r() -> Expr {
    sym("r")
}

fn m() -> Expr {
    sym("m")
}

fn ne(a: Expr, b: Expr) -> Expr {
    node(Head::Ne, vec![a, b])
}

/// `piecewise(m, r = 1, f)`: one case and an `else`.
fn sum_answer() -> Expr {
    func("piecewise", vec![m(), eq(r(), int(1)), sym("f")])
}

#[test]
fn a_value_a_condition_and_an_else_parse() {
    assert_eq!(p("piecewise(m, r = 1, f)"), sum_answer());
}

#[test]
fn an_even_argument_count_has_no_else() {
    assert_eq!(
        p("piecewise(a, x /= 0, b, x = 0)"),
        func(
            "piecewise",
            vec![sym("a"), ne(x(), int(0)), sym("b"), eq(x(), int(0))]
        )
    );
}

#[test]
fn the_conditions_are_any_relation() {
    let e = p("piecewise(1, x < 0, 2, x >= 5, 3)");
    let Expr::Node(Head::Fn(name), args) = &e else {
        panic!("not a function node: {e:?}");
    };
    assert_eq!(name.as_str(), "piecewise");
    assert_eq!(args.len(), 5);
    assert!(matches!(&args[1], Expr::Node(Head::Lt, _)));
    assert!(matches!(&args[3], Expr::Node(Head::Ge, _)));
}

#[test]
fn it_parses_in_every_input_mode() {
    for mode in [InputMode::Word, InputMode::Character] {
        let e = parse("piecewise(m, r = 1, f)", &ctx(mode)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(e, sum_answer(), "{mode:?}");
    }
    assert_eq!(parse_canonical("piecewise(m, r = 1, f)"), Ok(sum_answer()));
}

#[test]
fn a_branch_may_hold_any_expression_and_nest() {
    let e = p("piecewise(x^2 + 1, x /= 0, piecewise(1, x = 0, 2))");
    assert_eq!(
        print_canonical(&e),
        "piecewise(x^2 + 1, x /= 0, piecewise(1, x = 0, 2))"
    );
}

#[test]
fn fewer_than_two_arguments_name_the_count() {
    let err = parse("piecewise(x)", &ctx(InputMode::Word)).expect_err("one argument");
    assert_eq!(
        err.kind,
        ParseErrorKind::ArgumentCount {
            name: "piecewise".into(),
            found: 1
        }
    );
    assert!(parse("piecewise()", &ctx(InputMode::Word)).is_err());
}

#[test]
fn a_condition_that_is_not_a_relation_is_an_error() {
    // The second argument (a condition) is a plain expression.
    assert!(parse("piecewise(1, x, 2)", &ctx(InputMode::Word)).is_err());
    assert!(parse("piecewise(1, x + 1, 2)", &ctx(InputMode::Word)).is_err());
}

#[test]
fn free_variables_cover_every_value_and_condition() {
    assert_eq!(free(&sum_answer()), ["f", "m", "r"]);
    assert_eq!(
        free(&p("piecewise(a, x /= 0, b, y = 0)")),
        ["a", "b", "x", "y"]
    );
}

#[test]
fn substitution_reaches_the_values_and_the_conditions() {
    let got = substitute(&sum_answer(), &[(r(), int(2))]);
    assert_eq!(
        got,
        func("piecewise", vec![m(), eq(int(2), int(1)), sym("f")])
    );
    let got = substitute(&sum_answer(), &[(m(), int(5))]);
    assert_eq!(
        got,
        func("piecewise", vec![int(5), eq(r(), int(1)), sym("f")])
    );
}

#[test]
fn the_canonical_text_round_trips() {
    for text in [
        "piecewise(m, r = 1, f)",
        "piecewise(a, x /= 0, b, x = 0)",
        "piecewise(1, x < 0, 2, x >= 5, 3)",
        "piecewise((x^(n + 1) - 1)/(n + 1), n /= -1, ln(abs(x)))",
    ] {
        let e = p(text);
        assert_eq!(print_canonical(&e), text);
        assert_eq!(parse_canonical(text), Ok(e), "{text}");
    }
}

#[test]
fn latex_shows_the_cases_in_a_braced_environment() {
    assert_eq!(
        print_latex(&sum_answer()),
        r"\begin{cases} m & \text{if } r = 1 \\ f & \text{otherwise} \end{cases}"
    );
    assert_eq!(
        print_latex(&p("piecewise(a, x /= 0, b, x = 0)")),
        r"\begin{cases} a & \text{if } x \neq 0 \\ b & \text{if } x = 0 \end{cases}"
    );
}

#[test]
fn mathml_shows_the_cases_as_a_braced_left_aligned_table() {
    let doc = print_mathml(&sum_answer(), None, &MathTheme::default());
    assert!(doc.contains("<mo>{</mo>"), "{doc}");
    assert!(doc.contains(r#"<mtable columnalign="left">"#), "{doc}");
    assert_eq!(doc.matches("<mtr>").count(), 2, "{doc}");
    assert_eq!(doc.matches("<mtd>").count(), 4, "{doc}");
    assert!(doc.contains("otherwise"), "{doc}");
    assert!(doc.contains("if"), "{doc}");
    // The condition is a relation shown as is, not in parentheses.
    assert!(!doc.contains("<mo>(</mo>"), "{doc}");
}

#[test]
fn mathml_separates_if_from_its_condition_with_a_space_element() {
    // A trailing space inside `<mtext>` is trimmed by renderers, so the gap is an element.
    let doc = print_mathml(&sum_answer(), None, &MathTheme::default());
    assert!(
        doc.contains(r#"<mtext>if</mtext><mspace width="0.333em"/>"#),
        "{doc}"
    );
}

#[test]
fn a_relation_argument_of_piecewise_is_not_parenthesized_in_the_printers() {
    let doc = print_mathml(&p("piecewise(a, x /= 0, b)"), None, &MathTheme::default());
    assert!(doc.contains("≠"), "{doc}");
    assert!(!doc.contains("<mo>(</mo>"), "{doc}");
    // Any other call keeps the parentheses around an equation argument.
    let call_with_equation = call("f", vec![eq(x(), int(1))]);
    assert_eq!(print_latex(&call_with_equation), r"f((x = 1))");
}
