//! A name with very many subscripts prints without recursing once per `_` (ADR 0030;
//! implementation-plan R1b). The lexer caps a typed name at 255 characters (L4a), but a tree can
//! be built by hand with a longer one. Before R1b this aborted the test process with a stack
//! overflow.

use acas_expr::build::sym;
use acas_expr::{MathTheme, print_latex, print_mathml};

/// Parts in the deep name: `a_a_…_a`.
const PARTS: usize = 100_000;

fn deep_name() -> String {
    vec!["a"; PARTS].join("_")
}

#[test]
fn latex_prints_a_deeply_subscripted_name() {
    let expected = format!("{}a{}", "a_{".repeat(PARTS - 1), "}".repeat(PARTS - 1));
    assert_eq!(print_latex(&sym(&deep_name())), expected);
}

#[test]
fn mathml_prints_a_deeply_subscripted_name() {
    let inner = format!(
        "{}<mi>a</mi>{}",
        "<msub><mi>a</mi>".repeat(PARTS - 1),
        "</msub>".repeat(PARTS - 1)
    );
    let out = print_mathml(&sym(&deep_name()), None, &MathTheme::default());
    assert!(out.contains(&inner), "the nested <msub> chain is missing");
}

#[test]
fn a_name_at_the_lexer_cap_prints_the_same_way() {
    // 128 parts: 255 characters, the longest name the lexer accepts (L4a).
    let name = vec!["a"; 128].join("_");
    assert_eq!(name.chars().count(), 255);
    let expected = format!("{}a{}", "a_{".repeat(127), "}".repeat(127));
    assert_eq!(print_latex(&sym(&name)), expected);
}
