//! The constants `zoo` (the undirected infinity, shown `±∞`) and `nan` (undefined, shown `?`):
//! canonical round trip, the aliases `uinf` and `undef` that the parser normalizes to them, the
//! known-name splitting in character mode, the reserved names, free variables and the two
//! display printers.

use acas_expr::build::{add, int, mul, sym};
use acas_expr::names::{UserNames, is_character_mode_name, split_character_mode};
use acas_expr::parser::{InputMode, ParseContext, parse};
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
fn the_canonical_names_round_trip() {
    for name in ["zoo", "nan"] {
        assert_eq!(parse_canonical(name).unwrap(), sym(name), "{name}");
        assert_eq!(print_canonical(&sym(name)), name);
    }
    let list = parse_canonical("[zoo, 2, nan]").unwrap();
    assert_eq!(print_canonical(&list), "[zoo, 2, nan]");
}

#[test]
fn the_aliases_parse_to_the_canonical_constants_in_both_modes() {
    for mode in MODES {
        for (typed_name, canonical) in [
            ("zoo", "zoo"),
            ("uinf", "zoo"),
            ("nan", "nan"),
            ("undef", "nan"),
        ] {
            assert_eq!(typed(typed_name, mode), sym(canonical), "{typed_name}");
        }
        let sum = typed("1 + uinf", mode);
        assert_eq!(print_canonical(&sum), "1 + zoo");
        assert_eq!(sum, add(vec![int(1), sym("zoo")]));
    }
}

#[test]
fn the_aliases_never_reach_the_canonical_text() {
    for input in ["uinf", "undef", "2*uinf - undef"] {
        let text = print_canonical(&typed(input, InputMode::Character));
        assert!(!text.contains("uinf") && !text.contains("undef"), "{text}");
    }
}

#[test]
fn character_mode_knows_all_four_names() {
    let user = UserNames::new();
    for name in ["zoo", "uinf", "nan", "undef"] {
        assert!(is_character_mode_name(name, &user), "{name}");
        let parts = split_character_mode(name, &user);
        assert_eq!(parts.len(), 1, "{name}");
        assert_eq!(parts[0], 0..name.len(), "{name}");
    }
    // Longest known name first, as for `inf`: `nano` is `nan` then `o`.
    let parts: Vec<&str> = split_character_mode("nano", &user)
        .into_iter()
        .map(|r| &"nano"[r])
        .collect();
    assert_eq!(parts, ["nan", "o"]);
    assert_eq!(
        typed("2zoo", InputMode::Character),
        mul(vec![int(2), sym("zoo")])
    );
}

#[test]
fn the_names_and_their_aliases_are_reserved() {
    let ctx = ParseContext::default();
    for name in ["zoo", "nan", "uinf", "undef"] {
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

#[test]
fn the_constants_are_not_free_variables() {
    let e = parse("x + zoo + nan + uinf*y", &ParseContext::default()).unwrap();
    let names: Vec<String> = free_variable_names(&e)
        .into_iter()
        .map(|n| n.as_str().to_owned())
        .collect();
    assert_eq!(names, ["x", "y"]);
}

#[test]
fn latex_shows_plus_minus_infinity_and_a_question_mark() {
    assert_eq!(print_latex(&sym("zoo")), r"\pm\infty");
    assert_eq!(print_latex(&sym("nan")), "?");
    assert_eq!(
        print_latex(&parse_canonical("x + zoo").unwrap()),
        r"x + \pm\infty"
    );
}

#[test]
fn mathml_shows_plus_minus_infinity_and_a_question_mark() {
    let theme = MathTheme::default();
    assert_eq!(
        print_mathml(&sym("zoo"), None, &theme),
        r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mrow><mo>±</mo><mi>∞</mi></mrow></math>"#
    );
    assert_eq!(
        print_mathml(&sym("nan"), None, &theme),
        r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mi>?</mi></math>"#
    );
}
