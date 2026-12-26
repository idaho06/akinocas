//! Hints for two inputs a reader expects to work: `log10(u)` and `log2(u)`, which are
//! `log(u, b)`, and a `.` glued to a number, which is read as its decimal point.

use acas_expr::names::UserName;
use acas_expr::parser::ParseContext;

mod common;
use common::{leak, parse_err, parse_ok, user_names, word_ctx};

/// The hint of parsing `input` in `ctx`, as shown.
fn hint(input: &str, ctx: &ParseContext) -> String {
    parse_err(input, ctx)
        .hint
        .unwrap_or_else(|| panic!("{input}: no hint"))
        .to_string()
}

#[test]
fn log10_and_log2_point_at_the_base_argument() {
    let ctx = ParseContext::default();
    assert_eq!(hint("log10(100)", &ctx), "write log(100, 10)");
    assert_eq!(hint("log10(x)", &ctx), "write log(x, 10)");
    assert_eq!(hint("log2(8)", &ctx), "write log(8, 2)");
    assert_eq!(hint("1 + log10(x+1)", &ctx), "write log(x+1, 10)");
}

#[test]
fn a_user_log10_is_called() {
    let user = leak(user_names(&[("log10", UserName::Function { arity: 1 })]));
    let ctx = ParseContext {
        user_names: user,
        ..Default::default()
    };
    parse_ok("log10(100)", &ctx);
}

#[test]
fn a_dot_glued_to_a_number_points_at_the_star() {
    for ctx in [ParseContext::default(), word_ctx()] {
        for (input, fixed) in [
            ("2.v", "2*v"),
            ("x + 2.v", "x + 2*v"),
            ("2.(a+b)", "2*(a+b)"),
            ("2.[1, 2]", "2*[1, 2]"),
            ("m^2.v", "m^2*v"),
            ("m^-1.v", "m^-1*v"),
        ] {
            assert_eq!(hint(input, &ctx), format!("write {fixed}"), "{input}");
        }
    }
}

#[test]
fn the_hint_replaces_every_such_dot() {
    for ctx in [ParseContext::default(), word_ctx()] {
        for (input, fixed) in [
            ("[m.v, m^2.v, m^3.v, m^4.v]", "[m.v, m^2*v, m^3*v, m^4*v]"),
            (
                "m^12.v + n^7.(a+b) + k^-305.[1, 2]",
                "m^12*v + n^7*(a+b) + k^-305*[1, 2]",
            ),
            ("2.v + 1.5 + 3.w", "2*v + 1.5 + 3*w"),
        ] {
            assert_eq!(hint(input, &ctx), format!("write {fixed}"), "{input}");
        }
    }
}

#[test]
fn a_number_ending_in_a_dot_has_no_hint() {
    assert_eq!(parse_err("1.", &ParseContext::default()).hint, None);
    assert_eq!(parse_err("x^2.", &ParseContext::default()).hint, None);
}
