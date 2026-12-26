//! `plot_targets`: one typed expression is split into the things it draws — a list of
//! curves, a point set, a parametric curve. Targets are checked by the kind they classify as and
//! by their values, not by their shape.

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, build};
use acas_plot::{Angle, CurveKind, classify, compile, plot_targets};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn targets(text: &str) -> Vec<Expr> {
    plot_targets(&typed(text)).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn refusal(text: &str) -> String {
    match plot_targets(&typed(text)) {
        Ok(found) => panic!("{text} was split into {found:?}"),
        Err(error) => error.to_string(),
    }
}

fn kinds(text: &str) -> Vec<CurveKind> {
    targets(text)
        .iter()
        .map(|target| classify(target).unwrap_or_else(|e| panic!("{text}: {e}")))
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

/// The value at `at` of an explicit target in `x`.
#[track_caller]
fn explicit_value(kind: &CurveKind, at: f64) -> f64 {
    let CurveKind::Explicit { f, var } = kind else {
        panic!("not an explicit curve: {kind:?}");
    };
    assert_eq!(var.as_str(), "x");
    compile(f, std::slice::from_ref(var), Angle::Radian)
        .expect("compiles")
        .eval(&[at])
}

#[test]
fn an_ordinary_expression_is_its_own_target() {
    assert_eq!(targets("x^2"), [typed("x^2")]);
    assert_eq!(targets("y = x^2"), [typed("y = x^2")]);
    assert_eq!(targets("x^2 + y^2 = 1"), [typed("x^2 + y^2 = 1")]);
}

// ---- vector(…) generators ----

#[test]
fn a_family_vector_gives_one_explicit_curve_per_element() {
    let found = kinds("vector(x^2 - b*x + 1, b, -3, 3, 0.5)");
    assert_eq!(found.len(), 13);
    for (index, kind) in found.iter().enumerate() {
        let b = -3.0 + 0.5 * index as f64;
        assert!(
            close(explicit_value(kind, 2.0), 5.0 - 2.0 * b),
            "element {index}"
        );
    }
}

#[test]
fn the_count_form_counts_from_one() {
    let found = kinds("vector(x^k, k, 3)");
    let values: Vec<f64> = found.iter().map(|kind| explicit_value(kind, 2.0)).collect();
    assert_eq!(values, [2.0, 4.0, 8.0]);
}

#[test]
fn a_step_that_overshoots_stops_at_the_last_reachable_value() {
    let found = kinds("vector(x + k, k, 1, 10, 4)");
    let values: Vec<f64> = found.iter().map(|kind| explicit_value(kind, 0.0)).collect();
    assert_eq!(values, [1.0, 5.0, 9.0]);
}

#[test]
fn bounds_and_step_may_be_fractions_and_negations() {
    let found = kinds("vector(k*x, k, -1, 1, 1/2)");
    let values: Vec<f64> = found.iter().map(|kind| explicit_value(kind, 2.0)).collect();
    assert_eq!(values, [-2.0, -1.0, 0.0, 1.0, 2.0]);
}

#[test]
fn a_range_that_never_starts_is_refused() {
    assert!(refusal("vector(x, k, 5, 1)").contains("empty"));
}

#[test]
fn bounds_that_are_not_numbers_are_refused() {
    assert!(refusal("vector(x^k, k, 1, n)").contains("non-numeric bounds"));
}

#[test]
fn a_family_is_capped_at_100_curves() {
    assert_eq!(targets("vector(x^k, k, 1, 100)").len(), 100);
    assert!(refusal("vector(x^k, k, 1, 101)").contains("100 curves"));
}

#[test]
fn a_generator_is_capped_at_1000_elements() {
    assert_eq!(targets("vector([k, k], k, 1, 1000)").len(), 1);
    assert!(refusal("vector([k, k], k, 1, 1001)").contains("1000"));
}

#[test]
fn a_generator_of_parametric_curves_gives_one_curve_per_element() {
    let found = kinds("vector([cos(n*x), sin(n*x)], n, 3)");
    assert_eq!(found.len(), 3);
    for kind in &found {
        assert!(
            matches!(kind, CurveKind::Parametric { param, .. } if param.as_str() == "x"),
            "{kind:?}"
        );
    }
}

#[test]
fn iterates_is_not_expanded() {
    assert!(refusal("iterates(cos(x), x, 0.3, 4)").contains("iterates"));
    assert!(refusal("iterates(cos(x), x, 0.3)").contains("iterates"));
}

#[test]
fn the_other_command_forms_are_not_plotted_either() {
    assert!(refusal("iterate(cos(x), x, 0.3, 4)").contains("iterate"));
    assert!(refusal("solve(sin(x) = 1/2, x)").contains("solve"));
}

#[test]
fn a_piecewise_is_its_own_target() {
    let found = targets("piecewise(x^2, x < 0, x)");
    assert_eq!(found, vec![typed("piecewise(x^2, x < 0, x)")]);
    assert!(matches!(
        kinds("piecewise(1, x = 0, 2)")[..],
        [CurveKind::Explicit { .. }]
    ));
}

// ---- points ----

#[test]
fn a_numeric_pair_is_a_point() {
    let found = kinds("[2, 3]");
    assert_eq!(found.len(), 1);
    assert!(matches!(&found[0], CurveKind::Points { pairs } if pairs.len() == 1));
}

#[test]
fn a_list_of_numeric_pairs_is_one_point_set() {
    // `[[2, 3], [-1, 1]]` parses as a matrix: its rows are the pairs.
    for text in ["[[2, 3], [-1, 1], [0, pi]]", "[[2, 3], [-1, 1]]"] {
        let found = kinds(text);
        assert_eq!(found.len(), 1, "{text}");
        assert!(
            matches!(&found[0], CurveKind::Points { pairs } if pairs.len() >= 2),
            "{text}"
        );
    }
}

#[test]
fn a_simplified_generator_of_pairs_is_one_point_set() {
    // Twelve points of the unit circle plus the closing one, as the book's Discrete plot.
    let found = kinds("vector([cos(n deg), sin(n deg)], n, 0, 360, 30)");
    assert_eq!(found.len(), 1);
    assert!(matches!(&found[0], CurveKind::Points { pairs } if pairs.len() == 13));
}

// ---- lists of curves ----

#[test]
fn a_two_element_list_in_one_variable_is_one_parametric_curve() {
    for (text, param) in [
        ("[cos(t), sin(t)]", "t"),
        ("[sin(x), cos(x)]", "x"),
        ("[x, 1/2]", "x"),
        ("[1, y]", "y"),
    ] {
        let found = kinds(text);
        assert_eq!(found.len(), 1, "{text}");
        assert!(
            matches!(&found[0], CurveKind::Parametric { param: p, .. } if p == &Name::new(param)),
            "{text}: {:?}",
            found[0]
        );
    }
}

#[test]
fn a_two_element_list_in_two_variables_is_refused() {
    assert!(refusal("[x, y]").contains("a vector"));
}

#[test]
fn a_list_of_other_length_is_a_family_one_curve_per_element() {
    let three = kinds("[x, x^2, x^3]");
    let values: Vec<f64> = three.iter().map(|kind| explicit_value(kind, 2.0)).collect();
    assert_eq!(values, [2.0, 4.0, 8.0]);
    let one = kinds("[x^2]");
    assert_eq!(one.len(), 1);
    assert!(close(explicit_value(&one[0], 3.0), 9.0));
}

#[test]
fn a_list_of_parametric_pairs_is_one_curve_per_pair() {
    let found = kinds("[[cos(t), sin(t)], [2 cos(t), 2 sin(t)]]");
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .all(|kind| matches!(kind, CurveKind::Parametric { .. }))
    );
}

#[test]
fn a_mixed_list_is_one_target_per_element() {
    // The parser refuses a bracket list mixing lists and expressions, so the list is built:
    // a point, then two functions, is a family of three.
    let list = build::vector(vec![typed("[2, 3]"), typed("x"), typed("x^2")]);
    let found: Vec<CurveKind> = plot_targets(&list)
        .expect("splits")
        .iter()
        .map(|target| classify(target).expect("classifies"))
        .collect();
    assert_eq!(found.len(), 3);
    assert!(matches!(&found[0], CurveKind::Points { pairs } if pairs.len() == 1));
    assert!(close(explicit_value(&found[2], 3.0), 9.0));
}

#[test]
fn a_matrix_with_variables_is_split_into_its_rows() {
    let found = kinds("[[cos(t), sin(t)], [t, t^2], [1, t]]");
    assert_eq!(found.len(), 3);
    assert!(
        found
            .iter()
            .all(|kind| matches!(kind, CurveKind::Parametric { .. }))
    );
}

#[test]
fn a_list_with_an_inequality_is_one_region() {
    for text in [
        "[x + y <= 4, x >= 0, y >= 0]",
        "[x >= 0, y > 0]",
        "[0 <= x <= 2, 0 <= y <= 3]",
        "[x + y = 4, x >= 0]",
    ] {
        let expr = acas_expr::parser::parse(text, &Default::default()).expect("parses");
        assert_eq!(
            acas_plot::plot_targets(&expr).expect("targets"),
            std::slice::from_ref(&expr),
            "{text}"
        );
    }
}
