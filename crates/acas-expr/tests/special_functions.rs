//! The special functions the engine prints (`Zeta`, `Si`, `Beta`, …) are known, case-sensitive
//! function names in every input mode, so what is printed reads back as the same call.

use acas_expr::build::*;
use acas_expr::names::{builtin_accepts, is_builtin_function};
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::print_canonical;

mod common;
use common::{parse_err, parse_ok, word_ctx};

/// `(name, argument count)`.
const SPECIAL: [(&str, usize); 15] = [
    ("BesselJ", 2),
    ("Beta", 2),
    ("Ci", 1),
    ("Digamma", 1),
    ("DiracDelta", 1),
    ("Ei", 1),
    ("Erfc", 1),
    ("Heaviside", 1),
    ("KroneckerDelta", 2),
    ("LambertW", 1),
    ("Li", 1),
    ("LogGamma", 1),
    ("Polygamma", 2),
    ("Si", 1),
    ("Zeta", 1),
];

fn char_ctx() -> ParseContext<'static> {
    ParseContext {
        input_mode: InputMode::Character,
        ..Default::default()
    }
}

/// `Name(2, 3, …)` with `n` integer arguments.
fn call_text(name: &str, n: usize) -> String {
    let args: Vec<String> = (2..2 + n).map(|k| k.to_string()).collect();
    format!("{name}({})", args.join(", "))
}

#[test]
fn each_name_is_a_known_function_with_its_arity() {
    for (name, n) in SPECIAL {
        assert!(is_builtin_function(name), "{name}");
        assert!(builtin_accepts(name, n), "{name}/{n}");
        // `LambertW` alone takes an optional second argument, its branch.
        let most = if name == "LambertW" { n + 1 } else { n };
        assert!(builtin_accepts(name, most), "{name}/{most}");
        assert!(!builtin_accepts(name, most + 1), "{name}/{}", most + 1);
        assert!(!builtin_accepts(name, 0), "{name}/0");
    }
}

#[test]
fn each_name_parses_to_one_call_in_both_input_modes() {
    for (name, n) in SPECIAL {
        let text = call_text(name, n);
        let args = (2..2 + n as u64).map(int).collect();
        let expected = func(name, args);
        assert_eq!(parse_ok(&text, &word_ctx()), expected, "{text}");
        assert_eq!(parse_ok(&text, &char_ctx()), expected, "{text}");
    }
}

#[test]
fn each_name_prints_back_identically() {
    for (name, n) in SPECIAL {
        let text = call_text(name, n);
        for ctx in [word_ctx(), char_ctx()] {
            assert_eq!(print_canonical(&parse_ok(&text, &ctx)), text);
        }
    }
}

#[test]
fn a_wrong_argument_count_is_refused() {
    parse_err("Zeta(1, 2)", &word_ctx());
    parse_err("Beta(1)", &word_ctx());
    parse_err("Polygamma(1)", &word_ctx());
    parse_err("Si()", &word_ctx());
}

#[test]
fn the_names_have_no_lower_case_alias_except_erfc() {
    for (name, n) in SPECIAL {
        // The complementary error function is spelled `erfc`.
        if name == "Erfc" {
            continue;
        }
        let lower = call_text(&name.to_lowercase(), n);
        let expected = parse_ok(&call_text(name, n), &word_ctx());
        assert_ne!(parse(&lower, &word_ctx()).ok(), Some(expected), "{lower}");
    }
}

#[test]
fn products_of_the_letters_stay_products() {
    // Character mode splits `si`, `ei` and `li` into letters; `Si`, `Ei` and `Li` are not them.
    assert_eq!(parse_ok("si", &char_ctx()), mul(vec![sym("s"), sym("i")]));
    assert_eq!(parse_ok("ei", &char_ctx()), mul(vec![sym("e"), sym("i")]));
    assert_eq!(parse_ok("li", &char_ctx()), mul(vec![sym("l"), sym("i")]));
}

#[test]
fn zeta_stays_a_greek_name() {
    assert_eq!(parse_ok("zeta", &word_ctx()), sym("zeta"));
    assert_eq!(parse_ok("ζ", &word_ctx()), sym("zeta"));
}

#[test]
fn the_bessel_function_is_written_with_its_order_as_an_index() {
    let call = parse_ok("BesselJ(n, x)", &word_ctx());
    let latex = acas_expr::print_latex(&call);
    assert!(latex.starts_with("J_{n}"), "{latex}");
    let mathml = acas_expr::print_mathml(&call, None, &acas_expr::MathTheme::default());
    assert!(mathml.contains("<msub><mi>J</mi>"), "{mathml}");
}

#[test]
fn a_branch_of_the_lambert_function_is_written_as_an_index() {
    let call = parse_ok("LambertW(x, -1)", &char_ctx());
    assert_eq!(call, func("LambertW", vec![sym("x"), neg(int(1))]));
    assert_eq!(print_canonical(&call), "LambertW(x, -1)");
    let latex = acas_expr::print_latex(&call);
    assert!(latex.starts_with("W_{-1}"), "{latex}");
    let mathml = acas_expr::print_mathml(&call, None, &acas_expr::MathTheme::default());
    assert!(mathml.contains("<msub><mi>W</mi>"), "{mathml}");
}

#[test]
fn the_principal_branch_has_no_index() {
    let call = parse_ok("LambertW(x)", &char_ctx());
    let latex = acas_expr::print_latex(&call);
    assert!(!latex.contains("_{"), "{latex}");
}
