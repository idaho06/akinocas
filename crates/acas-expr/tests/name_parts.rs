//! How the typeset printers write each kind of name part: digits, one letter, a Greek name, a
//! constant, an undefined value and a word.

use acas_expr::build::sym;
use acas_expr::{MathTheme, print_latex, print_mathml, print_starmath};

/// Each row: a name, then its LaTeX, its MathML inside `<math>`, and its StarMath.
const ROWS: &[(&str, &str, &str, &str)] = &[
    ("x", "x", "<mi>x</mi>", "x"),
    ("rate", r"\mathrm{rate}", "<mi>rate</mi>", r#""rate""#),
    ("x_2", "x_{2}", "<msub><mi>x</mi><mn>2</mn></msub>", "x_{2}"),
    (
        "x_12",
        "x_{12}",
        "<msub><mi>x</mi><mn>12</mn></msub>",
        "x_{12}",
    ),
    ("alpha", r"\alpha", "<mi>α</mi>", "α"),
    ("omicron", "o", "<mi>ο</mi>", "ο"),
    ("pi", r"\pi", "<mi>π</mi>", "π"),
    ("eulergamma", r"\gamma", "<mi>γ</mi>", "γ"),
    ("catalanconstant", "G", "<mi>G</mi>", "G"),
    ("inf", r"\infty", "<mi>∞</mi>", "infinity"),
    (
        "zoo",
        r"\pm\infty",
        "<mrow><mo>±</mo><mi>∞</mi></mrow>",
        "+- infinity",
    ),
    ("nan", "?", "<mi>?</mi>", r#""?""#),
    // A `_` with no part after it opens no subscript.
    ("k_", "k", "<mi>k</mi>", "k"),
    (
        "a__b_",
        "a_{b}",
        "<msub><mi>a</mi><mi>b</mi></msub>",
        "a_{b}",
    ),
];

#[test]
fn every_kind_of_name_part() {
    let theme = MathTheme::default();
    for &(name, latex, mathml, starmath) in ROWS {
        let expr = sym(name);
        assert_eq!(print_latex(&expr), latex, "{name}");
        let document = print_mathml(&expr, None, &theme);
        let body = document
            .split_once('>')
            .and_then(|(_, rest)| rest.strip_suffix("</math>"));
        assert_eq!(body, Some(mathml), "{name}");
        assert_eq!(print_starmath(&expr), starmath, "{name}");
    }
}
