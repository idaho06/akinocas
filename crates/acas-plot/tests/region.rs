//! Regions of the plane: inequalities, chains and lists of them classify as a region, whose
//! filled polygons cover exactly the points where every relation holds, with solid boundaries
//! for the closed relations and dashed ones for the strict.

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Head};
use acas_plot::{
    Angle, CompiledCurve, CurveKind, PlotError, Polyline, View, classify, compile_curve, restrict,
};

const VIEW: View = View {
    x: (-10.0, 10.0),
    y: (-10.0, 10.0),
};
const PX: (u32, u32) = (400, 400);

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn region(text: &str) -> CompiledCurve {
    let kind = classify(&typed(text)).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert!(matches!(kind, CurveKind::Region { .. }), "{text}: {kind:?}");
    compile_curve(&kind, Angle::Radian).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn axes(text: &str) -> (String, String) {
    match classify(&typed(text)) {
        Ok(CurveKind::Region { x, y, .. }) => (x.as_str().into(), y.as_str().into()),
        other => panic!("{text}: {other:?}"),
    }
}

/// The area of a polygon, by the shoelace formula.
fn area(polygon: &Polyline) -> f64 {
    let twice: f64 = (0..polygon.len())
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    (twice / 2.0).abs()
}

fn filled_area(curve: &CompiledCurve) -> f64 {
    curve.fill(&VIEW, PX).iter().map(area).sum()
}

#[track_caller]
fn assert_area(text: &str, expected: f64, tolerance: f64) {
    let got = filled_area(&region(text));
    assert!(
        (got - expected).abs() <= tolerance,
        "{text}: area {got} ≠ {expected}"
    );
}

#[test]
fn a_linear_region_is_filled_exactly() {
    assert_area("[x + y <= 4, x >= 0, y >= 0]", 8.0, 0.02);
    assert_area("x >= 0", 200.0, 1e-9);
    assert_area("y > x", 200.0, 1e-6);
}

#[test]
fn a_chain_is_a_strip() {
    assert_area("-1 < x < 1", 40.0, 1e-9);
    assert_area("[0 <= x <= 2, 0 <= y <= 3]", 6.0, 1e-9);
}

#[test]
fn a_curved_region_is_filled() {
    assert_area("x^2 + y^2 <= 4", 4.0 * std::f64::consts::PI, 0.1);
}

#[test]
fn a_vector_relation_holds_element_by_element() {
    assert_area(
        "[[[1, 1], [1, 0]] . [x, y] <= [4, 2], [x, y] >= [0, 0]]",
        6.0,
        0.02,
    );
}

#[test]
fn an_empty_region_fills_nothing() {
    assert!(region("[x > 1, x < 0]").fill(&VIEW, PX).is_empty());
}

#[test]
fn every_filled_polygon_is_convex_and_inside() {
    let polygons = region("[x^2 + y^2 <= 25, y >= x]").fill(&VIEW, PX);
    assert!(!polygons.is_empty());
    for polygon in &polygons {
        assert!(polygon.len() >= 3);
        let mut signs = (0..polygon.len()).map(|i| {
            let a = polygon[i];
            let b = polygon[(i + 1) % polygon.len()];
            let c = polygon[(i + 2) % polygon.len()];
            (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
        });
        assert!(
            signs.clone().all(|s| s >= -1e-9) || signs.all(|s| s <= 1e-9),
            "{polygon:?}"
        );
        for [x, y] in polygon {
            assert!(x * x + y * y <= 25.1 && *y >= x - 0.05, "{polygon:?}");
        }
    }
}

#[test]
fn closed_boundaries_are_solid_and_strict_ones_dashed() {
    let curve = region("[x >= 0, y > 0]");
    let solid = curve.sample((0.0, 0.0), &VIEW, PX);
    let dashed = curve.dashed(&VIEW, PX);
    assert!(!solid.is_empty() && !dashed.is_empty());
    // Each boundary is drawn only where the other relation holds.
    for [x, y] in solid.iter().flatten() {
        assert!(x.abs() < 1e-6 && *y >= -1e-6, "solid at {x}, {y}");
    }
    for [x, y] in dashed.iter().flatten() {
        assert!(y.abs() < 1e-6 && *x >= -1e-6, "dashed at {x}, {y}");
    }
}

#[test]
fn a_curve_that_is_no_region_has_no_fill_and_no_dashes() {
    let kind = classify(&typed("y = x^2")).expect("a curve");
    let curve = compile_curve(&kind, Angle::Radian).expect("compiles");
    assert!(curve.fill(&VIEW, PX).is_empty());
    assert!(curve.dashed(&VIEW, PX).is_empty());
}

#[test]
fn an_equation_among_inequalities_is_a_restricted_curve() {
    match classify(&typed("[x + y = 4, x >= 0, y >= 0]")) {
        Ok(CurveKind::Implicit { domain, .. }) => assert_eq!(domain.len(), 2),
        other => panic!("{other:?}"),
    }
}

#[test]
fn x_is_across_and_y_is_up() {
    assert_eq!(axes("y > 1"), ("x".into(), "y".into()));
    assert_eq!(axes("x < 1"), ("x".into(), "y".into()));
    assert_eq!(axes("[a + b <= 1, a >= 0]"), ("a".into(), "b".into()));
}

#[test]
fn a_declared_range_restricts_the_region() {
    let kind = classify(&typed("y <= 2")).expect("a region");
    let bound = typed("x >= 0");
    assert!(matches!(bound, Expr::Node(Head::Ge, _)));
    let kind = restrict(kind, &[bound, typed("y >= 0")]);
    let curve = compile_curve(&kind, Angle::Radian).expect("compiles");
    let got = filled_area(&curve);
    assert!((got - 20.0).abs() < 1e-6, "{got}");
}

#[test]
fn what_is_not_a_region_is_refused() {
    for (text, what) in [
        ("x /= 1", "an inequality"),
        ("x + y + z < 1", "three or more variables"),
        ("[x + y = 1, x - y = 1, x > 0]", "a system of equations"),
    ] {
        assert_eq!(
            classify(&typed(text)),
            Err(PlotError::unsupported(what)),
            "{text}"
        );
    }
}

#[test]
fn an_and_condition_is_the_region_of_the_list() {
    assert_eq!(
        classify(&typed("x > 0 and y > 0")),
        classify(&typed("[x > 0, y > 0]"))
    );
    assert_area("x >= 0 and y >= 0 and x + y <= 4", 8.0, 0.02);
}

#[test]
fn a_region_with_or_is_refused() {
    for text in ["x > 0 or y > 0", "[x > 0 or y > 0, x < 1]"] {
        assert_eq!(
            classify(&typed(text)),
            Err(PlotError::unsupported("a region with `or`")),
            "{text}"
        );
    }
}
