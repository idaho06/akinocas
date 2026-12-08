//! A visible multiplication sign between word variables (implementation-plan P9.7, the owner's
//! P6.4 live check: in Word input mode `mass*acceleration` printed as `massacceleration`, which
//! reads as one name). In MathML and LaTeX, two adjacent factors that are names — a name, or a
//! power or subscript of one — get a `·` (`\cdot`) between them when either name shows as more
//! than one letter; a Greek name shows as one letter (`alpha` is `α`). Single letters keep the
//! invisible times (`x y`), and a number before a name keeps none (`2 mass`) (P). Canonical
//! text is unchanged: it always writes `*`.

use acas_expr::build::*;
use acas_expr::{Expr, MathTheme, print_canonical, print_latex, print_mathml};

fn ml(e: &Expr) -> String {
    print_mathml(e, None, &MathTheme::default())
}

const DOT: &str = "<mo>·</mo>";
const INVISIBLE: &str = "<mo>&#x2062;</mo>";

#[test]
fn two_word_names_get_a_dot() {
    let e = mul(vec![sym("mass"), sym("acceleration")]);
    assert_eq!(
        ml(&e),
        format!(
            "<math display=\"block\"><mrow><mi>mass</mi>{DOT}<mi>acceleration</mi></mrow></math>"
        )
    );
    assert_eq!(
        print_latex(&e),
        "\\mathrm{mass} \\cdot \\mathrm{acceleration}"
    );
}

#[test]
fn a_letter_next_to_a_word_gets_a_dot() {
    let e = mul(vec![sym("x"), sym("rate")]);
    assert!(
        ml(&e).contains(&format!("<mi>x</mi>{DOT}<mi>rate</mi>")),
        "{}",
        ml(&e)
    );
    assert_eq!(print_latex(&e), "x \\cdot \\mathrm{rate}");
}

#[test]
fn a_power_of_a_name_counts_as_the_name() {
    let e = mul(vec![sym("rate"), pow(sym("t"), int(2))]);
    assert!(
        ml(&e).contains(&format!("<mi>rate</mi>{DOT}")),
        "{}",
        ml(&e)
    );
    assert_eq!(print_latex(&e), "\\mathrm{rate} \\cdot t^{2}");
}

#[test]
fn single_letters_and_numbers_keep_the_invisible_times() {
    let xy = mul(vec![sym("x"), sym("y")]);
    assert!(
        ml(&xy).contains(INVISIBLE) && !ml(&xy).contains(DOT),
        "{}",
        ml(&xy)
    );
    assert_eq!(print_latex(&xy), "x y");
    let two_mass = mul(vec![int(2), sym("mass")]);
    assert!(!ml(&two_mass).contains(DOT), "{}", ml(&two_mass));
    assert_eq!(print_latex(&two_mass), "2 \\mathrm{mass}");
}

#[test]
fn greek_names_show_as_one_letter() {
    let e = mul(vec![sym("alpha"), sym("x")]);
    assert!(!ml(&e).contains(DOT), "{}", ml(&e));
}

#[test]
fn only_the_word_neighbours_get_a_dot() {
    // 2 x · rate · t² — between 2 and x nothing, x·rate and rate·t² dotted.
    let e = mul(vec![int(2), sym("x"), sym("rate"), pow(sym("t"), int(2))]);
    let text = ml(&e);
    assert_eq!(text.matches(DOT).count(), 2, "{text}");
    assert!(text.starts_with(&format!(
        "<math display=\"block\"><mrow><mn>2</mn>{INVISIBLE}<mi>x</mi>{DOT}"
    )));
}

#[test]
fn canonical_text_is_unchanged() {
    assert_eq!(
        print_canonical(&mul(vec![sym("mass"), sym("acceleration")])),
        "mass*acceleration"
    );
}
