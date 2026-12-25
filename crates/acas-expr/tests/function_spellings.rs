//! Other spellings of the built-in functions. The `arc…` and `ar…` names are reserved aliases of
//! the inverse functions. `sen`, `tg` and `ctg` name sine, tangent and cotangent only directly
//! before `(`, only in typed input, and only while the user has not defined them.

use acas_expr::names::UserName;
use acas_expr::parser::ParseContext;
use acas_expr::{parse_canonical, print_canonical};

mod common;
use common::{leak, parse_err, parse_ok, user_names, word_ctx};

fn both() -> [ParseContext<'static>; 2] {
    [ParseContext::default(), word_ctx()]
}

const ARC: [(&str, &str); 12] = [
    ("arcsin", "asin"),
    ("arccos", "acos"),
    ("arctan", "atan"),
    ("arccot", "acot"),
    ("arcsec", "asec"),
    ("arccsc", "acsc"),
    ("arcsinh", "asinh"),
    ("arccosh", "acosh"),
    ("arctanh", "atanh"),
    ("arsinh", "asinh"),
    ("arcosh", "acosh"),
    ("artanh", "atanh"),
];

#[test]
fn an_arc_name_is_the_inverse_function() {
    for ctx in both() {
        for (alias, canonical) in ARC {
            assert_eq!(
                parse_ok(&format!("{alias}(x)"), &ctx),
                parse_ok(&format!("{canonical}(x)"), &ctx),
                "{alias}"
            );
        }
    }
}

#[test]
fn an_arc_name_needs_no_parentheses() {
    for ctx in both() {
        assert_eq!(parse_ok("arcsin x", &ctx), parse_ok("asin x", &ctx));
        assert_eq!(parse_ok("2 arctan 1", &ctx), parse_ok("2 atan 1", &ctx));
        assert_eq!(
            parse_err("arcsin 2x", &ctx).kind,
            parse_err("asin 2x", &ctx).kind
        );
    }
}

#[test]
fn an_arc_name_cannot_be_defined() {
    for ctx in both() {
        assert_eq!(
            parse_err("arcsin(x) := x", &ctx).kind,
            parse_err("dif(x) := x", &ctx).kind
        );
    }
}

#[test]
fn sen_tg_and_ctg_before_a_parenthesis_are_functions() {
    for ctx in both() {
        for (alias, canonical) in [("sen", "sin"), ("tg", "tan"), ("ctg", "cot")] {
            for input in ["(x)", " (x+1)"] {
                assert_eq!(
                    parse_ok(&format!("{alias}{input}"), &ctx),
                    parse_ok(&format!("{canonical}{input}"), &ctx),
                    "{alias}{input}"
                );
            }
            assert_eq!(
                parse_ok(&format!("2{alias}(x)^2"), &ctx),
                parse_ok(&format!("2{canonical}(x)^2"), &ctx),
                "{alias}"
            );
        }
    }
}

#[test]
fn in_character_mode_the_spelling_ends_a_longer_run() {
    let ctx = ParseContext::default();
    assert_eq!(parse_ok("xtg(x)", &ctx), parse_ok("x*tan(x)", &ctx));
    assert_eq!(parse_ok("asen(x)", &ctx), parse_ok("a*sin(x)", &ctx));
}

#[test]
fn without_a_parenthesis_the_letters_stay_letters() {
    let ctx = ParseContext::default();
    assert_eq!(parse_ok("tg", &ctx), parse_ok("t*g", &ctx));
    assert_eq!(parse_ok("tg*x", &ctx), parse_ok("t*g*x", &ctx));
    assert_eq!(parse_ok("sen x", &ctx), parse_ok("s*e*n*x", &ctx));
    assert_eq!(parse_ok("tg", &word_ctx()), acas_expr::build::sym("tg"));
}

#[test]
fn a_user_definition_wins() {
    let user = leak(user_names(&[("tg", UserName::Function { arity: 1 })]));
    for mut ctx in both() {
        ctx.user_names = user;
        assert_ne!(parse_ok("tg(x)", &ctx), parse_ok("tan(x)", &ctx));
        assert_eq!(print_canonical(&parse_ok("tg(x)", &ctx)), "tg(x)");
    }
    let user = leak(user_names(&[("sen", UserName::Variable)]));
    let ctx = ParseContext {
        user_names: user,
        ..Default::default()
    };
    assert_eq!(parse_ok("sen(x)", &ctx), parse_ok("sen*x", &ctx));
}

#[test]
fn they_can_be_defined() {
    for ctx in both() {
        for input in ["sen(x) := x^2", "tg := 3", "ctg(u) := u"] {
            parse_ok(input, &ctx);
        }
    }
    let definition = parse_ok("tg(x) := tg(x-1)", &word_ctx());
    assert_eq!(print_canonical(&definition), "tg(x) := tg(x - 1)");
}

#[test]
fn canonical_text_keeps_the_typed_names_of_user_functions() {
    for text in ["tg(x)", "sen(2)", "ctg(u) := u"] {
        let expr = parse_canonical(text).expect("canonical text");
        assert_eq!(print_canonical(&expr), text);
    }
    assert_eq!(
        print_canonical(&parse_ok("arcsin(x)", &ParseContext::default())),
        "asin(x)"
    );
}
