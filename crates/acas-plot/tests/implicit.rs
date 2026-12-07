//! Implicit contouring (implementation-plan P7.7; plotting.md §4), checked as properties: every
//! point within a cell of the true curve, the right number of pieces, bounded effort.

use acas_expr::Name;
use acas_expr::parser::{ParseContext, parse};
use acas_plot::{Angle, Compiled, Polyline, View, compile, sample_implicit};

const PX: (u32, u32) = (800, 600);

fn view(r: f64) -> View {
    View {
        x: (-r, r),
        y: (-r, r),
    }
}

fn compiled(text: &str) -> Compiled {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    compile(&expr, &[Name::new("x"), Name::new("y")], Angle::Radian)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn sample(text: &str, v: View) -> Vec<Polyline> {
    sample_implicit(&compiled(text), &v, PX)
}

fn points(lines: &[Polyline]) -> impl Iterator<Item = &[f64; 2]> {
    lines.iter().flatten()
}

/// One 4-px cell in data units, along the wider-scaled axis of `v`.
fn cell(v: &View) -> f64 {
    let per_px_x = (v.x.1 - v.x.0) / f64::from(PX.0);
    let per_px_y = (v.y.1 - v.y.0) / f64::from(PX.1);
    4.0 * per_px_x.max(per_px_y)
}

fn closed(line: &Polyline) -> bool {
    let (a, b) = (line[0], line[line.len() - 1]);
    line.len() > 2 && (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9
}

#[track_caller]
fn assert_sane(lines: &[Polyline], v: &View) {
    assert!(
        lines.iter().all(|l| l.len() >= 2),
        "a polyline of one point"
    );
    for p in points(lines) {
        assert!(p[0].is_finite() && p[1].is_finite(), "{p:?}");
        let slack = cell(v);
        assert!(
            p[0] >= v.x.0 - slack && p[0] <= v.x.1 + slack,
            "{p:?} outside the view"
        );
        assert!(p[1] >= v.y.0 - slack && p[1] <= v.y.1 + slack, "{p:?}");
    }
    // Bounded effort: at most a few points per cell of the grid.
    let cells = (PX.0 as usize / 4 + 1) * (PX.1 as usize / 4 + 1);
    assert!(points(lines).count() <= 4 * cells);
}

#[test]
fn the_circle_is_one_closed_polyline_within_a_cell() {
    let v = view(2.0);
    let lines = sample("x^2 + y^2 - 1", v);
    assert_sane(&lines, &v);
    assert_eq!(lines.len(), 1);
    assert!(closed(&lines[0]), "not closed");
    for p in points(&lines) {
        assert!((p[0].hypot(p[1]) - 1.0).abs() < cell(&v), "{p:?}");
    }
    // It goes all the way round: points in every quadrant.
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        assert!(
            points(&lines).any(|p| p[0] * sx > 0.5 && p[1] * sy > 0.5),
            "quadrant {sx} {sy}"
        );
    }
}

#[test]
fn a_straight_line_is_exact() {
    // Linear interpolation on a linear function finds the zero exactly.
    let v = view(5.0);
    let lines = sample("x - y", v);
    assert_sane(&lines, &v);
    assert_eq!(lines.len(), 1);
    assert!(!closed(&lines[0]));
    for p in points(&lines) {
        assert!((p[0] - p[1]).abs() < 1e-9, "{p:?}");
    }
}

#[test]
fn a_hyperbola_has_two_branches() {
    let v = view(5.0);
    let lines = sample("x*y - 1", v);
    assert_sane(&lines, &v);
    assert_eq!(lines.len(), 2);
    for p in points(&lines) {
        assert!(p[0] * p[1] > 0.0, "{p:?} is between the branches");
        // Within a cell of the curve: |F| / |grad F| estimates the distance.
        let distance = (p[0] * p[1] - 1.0).abs() / p[0].hypot(p[1]);
        assert!(distance < cell(&v), "{p:?}");
    }
}

#[test]
fn the_lemniscate_passes_through_its_crossing() {
    let v = view(2.0);
    let lines = sample("(x^2 + y^2)^2 - 2*(x^2 - y^2)", v);
    assert_sane(&lines, &v);
    assert!(!lines.is_empty());
    assert!(
        points(&lines).any(|p| p[0].hypot(p[1]) < 2.0 * cell(&v)),
        "nothing near the origin"
    );
    // Both loops: points far out on the left and on the right.
    assert!(points(&lines).any(|p| p[0] > 1.3));
    assert!(points(&lines).any(|p| p[0] < -1.3));
}

#[test]
fn no_real_points_give_nothing() {
    assert!(sample("x^2 + y^2 + 1", view(2.0)).is_empty());
}

#[test]
fn a_domain_gap_gives_no_false_segments() {
    // sqrt is undefined for x < 0: no points there, and the curve x = 1 is still found.
    let v = view(2.0);
    let lines = sample("sqrt(x) - 1", v);
    assert_sane(&lines, &v);
    assert!(!lines.is_empty());
    for p in points(&lines) {
        assert!((p[0] - 1.0).abs() < cell(&v), "{p:?}");
    }
}

#[test]
fn an_offset_view_contours_its_own_region() {
    let v = View {
        x: (9.0, 11.0),
        y: (-1.0, 1.0),
    };
    let lines = sample("(x - 10)^2 + y^2 - 0.25", v);
    assert_sane(&lines, &v);
    assert_eq!(lines.len(), 1);
    assert!(closed(&lines[0]));
}
