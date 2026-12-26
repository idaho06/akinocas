//! The region where every condition of a [`crate::CurveKind::Region`] holds: the filled
//! polygons, and the boundaries of the non-strict relations (solid) and of the strict ones
//! (dashed).

use acas_expr::{Expr, Head, Name, build};

use crate::classify::wrap_domain;
use crate::implicit::{clip_to_domain, sample_implicit};
use crate::{Angle, Compiled, PlotError, Polyline, View, compile};

/// One condition of a region, compiled over the region's variables `[x, y]`.
#[derive(Debug, Clone)]
pub struct RegionCondition {
    /// The margin — `rhs - lhs`, or `lhs - rhs` for `>` and `>=` — so the condition holds where
    /// the margin is `>= 0`; a NaN margin counts as outside.
    margin: Compiled,
    /// Whether the relation is strict (`<` or `>`): its boundary is drawn dashed.
    strict: bool,
    /// The region's other conditions as a domain: finite where they all hold, NaN outside.
    others: Compiled,
}

/// Compiles the `conds` of a region over `vars` (`[x, y]`): each condition's margin and
/// strictness, and the other conditions as the domain its boundary is clipped to. The first
/// error wins, in the order of the conditions.
pub(crate) fn compile_conditions(
    conds: &[Expr],
    vars: &[Name],
    angle: Angle,
) -> Result<Vec<RegionCondition>, PlotError> {
    conds
        .iter()
        .enumerate()
        .map(|(k, cond)| {
            let (margin, strict) = margin_of(cond)?;
            let margin = compile(&margin, vars, angle)?;
            let others: Vec<Expr> = conds
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != k)
                .map(|(_, cond)| cond.clone())
                .collect();
            let others = compile(&wrap_domain(build::int(1), &others), vars, angle)?;
            Ok(RegionCondition {
                margin,
                strict,
                others,
            })
        })
        .collect()
}

/// The margin of a condition and whether it is strict: `rhs - lhs` for `<` and `<=`, `lhs - rhs`
/// for `>` and `>=`, so the condition holds where the margin is `>= 0`.
fn margin_of(cond: &Expr) -> Result<(Expr, bool), PlotError> {
    let Expr::Node(head, sides) = cond else {
        return Err(PlotError::unsupported("a condition"));
    };
    let [lhs, rhs] = sides.as_slice() else {
        return Err(PlotError::unsupported("a condition"));
    };
    let (margin, strict) = match head {
        Head::Lt => (build::add(vec![rhs.clone(), build::neg(lhs.clone())]), true),
        Head::Le => (
            build::add(vec![rhs.clone(), build::neg(lhs.clone())]),
            false,
        ),
        Head::Gt => (build::add(vec![lhs.clone(), build::neg(rhs.clone())]), true),
        Head::Ge => (
            build::add(vec![lhs.clone(), build::neg(rhs.clone())]),
            false,
        ),
        _ => return Err(PlotError::unsupported("a condition")),
    };
    Ok((margin, strict))
}

/// The polygons covering where every condition holds inside `view`, for a pane of `px` pixels
/// (width, height): a grid of cells of about 4 px, each cell square clipped by every condition
/// in turn, and the cells no condition cuts merged into horizontal runs (one rectangle per
/// run). Every polygon is convex and does not repeat its first point at the end.
pub(crate) fn fill(conditions: &[RegionCondition], view: &View, px: (u32, u32)) -> Vec<Polyline> {
    let nx = (px.0 / 4).max(1) as usize;
    let ny = (px.1 / 4).max(1) as usize;
    let xs: Vec<f64> = (0..=nx)
        .map(|i| view.x.0 + (view.x.1 - view.x.0) * (i as f64 / nx as f64))
        .collect();
    let ys: Vec<f64> = (0..=ny)
        .map(|j| view.y.0 + (view.y.1 - view.y.0) * (j as f64 / ny as f64))
        .collect();
    // Every condition's margin at every grid point, made finite: NaN counts as outside.
    let w = nx + 1;
    let values: Vec<Vec<f64>> = conditions
        .iter()
        .map(|c| {
            ys.iter()
                .flat_map(|y| xs.iter().map(move |x| finite(c.margin.eval(&[*x, *y]))))
                .collect()
        })
        .collect();
    let mut polygons = Vec::new();
    for j in 0..ny {
        // The first column of the run of uncut cells the row is in, when it is in one.
        let mut run: Option<usize> = None;
        for i in 0..nx {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let uncut = values
                .iter()
                .all(|v| corners.iter().all(|&(a, b)| v[b * w + a] >= 0.0));
            if uncut {
                if run.is_none() {
                    run = Some(i);
                }
                continue;
            }
            if let Some(start) = run.take() {
                polygons.push(rectangle(&xs, &ys, start, i, j));
            }
            if let Some(polygon) = clip_cell(conditions, &values, &xs, &ys, i, j) {
                polygons.push(polygon);
            }
        }
        if let Some(start) = run.take() {
            polygons.push(rectangle(&xs, &ys, start, nx, j));
        }
    }
    polygons
}

/// The boundaries of the conditions whose strictness is `strict`, each drawn only where the
/// other conditions hold: the zero set of the condition's margin, traced with
/// [`sample_implicit`] and clipped to the domain of the others with [`clip_to_domain`].
pub(crate) fn boundaries(
    conditions: &[RegionCondition],
    strict: bool,
    view: &View,
    px: (u32, u32),
) -> Vec<Polyline> {
    let mut lines = Vec::new();
    for condition in conditions.iter().filter(|c| c.strict == strict) {
        let zero = sample_implicit(&condition.margin, view, px);
        lines.extend(clip_to_domain(zero, &condition.others));
    }
    lines
}

/// The cell `(i, j)` — the square from grid point `(i, j)` to `(i + 1, j + 1)` — clipped by
/// every condition in turn, or `None` when nothing of it remains. The margin is interpolated
/// linearly along the edges from the corner values — exact for a linear condition — and
/// evaluated at the vertices an earlier clip created.
fn clip_cell(
    conditions: &[RegionCondition],
    values: &[Vec<f64>],
    xs: &[f64],
    ys: &[f64],
    i: usize,
    j: usize,
) -> Option<Polyline> {
    let w = xs.len();
    let corners = [
        [xs[i], ys[j]],
        [xs[i + 1], ys[j]],
        [xs[i + 1], ys[j + 1]],
        [xs[i], ys[j + 1]],
    ];
    let grid = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
    let mut polygon: Polyline = corners.to_vec();
    for (k, condition) in conditions.iter().enumerate() {
        if polygon.is_empty() {
            return None;
        }
        // The margin at each vertex: the grid value at a corner, evaluated at a new vertex.
        let margins: Vec<f64> = polygon
            .iter()
            .map(|p| match corners.iter().position(|c| c == p) {
                Some(m) => {
                    let (a, b) = grid[m];
                    values[k][b * w + a]
                }
                None => finite(condition.margin.eval(p)),
            })
            .collect();
        polygon = clip_halfplane(&polygon, &margins);
    }
    clean(polygon, xs, ys, i, j)
}

/// `polygon` clipped to where the margin is `>= 0`, the margin interpolated linearly along each
/// edge: Sutherland-Hodgman against one half-plane.
fn clip_halfplane(polygon: &Polyline, margins: &[f64]) -> Polyline {
    let mut out = Vec::with_capacity(polygon.len() + 1);
    let n = polygon.len();
    for e in 0..n {
        let (p, q) = (polygon[e], polygon[(e + 1) % n]);
        let (mp, mq) = (margins[e], margins[(e + 1) % n]);
        let (in_p, in_q) = (mp >= 0.0, mq >= 0.0);
        if in_q {
            if !in_p {
                out.push(crossing(p, mp, q, mq));
            }
            out.push(q);
        } else if in_p {
            out.push(crossing(p, mp, q, mq));
        }
    }
    out
}

/// The point of the edge from `p` (margin `mp`) to `q` (margin `mq`) where the interpolated
/// margin is zero. The signs differ, so the fraction lies in `[0, 1]`.
fn crossing(p: [f64; 2], mp: f64, q: [f64; 2], mq: f64) -> [f64; 2] {
    let t = mp / (mp - mq);
    [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
}

/// A clipped cell as a polygon of at least three points with some area: consecutive points
/// closer than a billionth of the cell are merged, the closing point is dropped when it repeats
/// the first, and a polygon of fewer than three points or of no area is `None`.
fn clean(polygon: Polyline, xs: &[f64], ys: &[f64], i: usize, j: usize) -> Option<Polyline> {
    let cell = (xs[i + 1] - xs[i]).max(ys[j + 1] - ys[j]);
    let eps = 1e-9 * cell;
    let mut out: Polyline = Vec::with_capacity(polygon.len());
    for p in polygon {
        if out.last().is_some_and(|q| near(*q, p, eps)) {
            continue;
        }
        out.push(p);
    }
    if out.len() > 1 && near(out[0], out[out.len() - 1], eps) {
        out.pop();
    }
    (out.len() >= 3 && shoelace(&out).abs() > 1e-12 * cell * cell).then_some(out)
}

/// Whether two points are closer than `eps` on both axes.
fn near(p: [f64; 2], q: [f64; 2], eps: f64) -> bool {
    (p[0] - q[0]).abs() <= eps && (p[1] - q[1]).abs() <= eps
}

/// The signed area of a polygon, by the shoelace formula.
fn shoelace(polygon: &Polyline) -> f64 {
    let twice: f64 = (0..polygon.len())
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice / 2.0
}

/// The rectangle covering the uncut cells of row `j` from column `start` to `end` (exclusive).
fn rectangle(xs: &[f64], ys: &[f64], start: usize, end: usize, j: usize) -> Polyline {
    vec![
        [xs[start], ys[j]],
        [xs[end], ys[j]],
        [xs[end], ys[j + 1]],
        [xs[start], ys[j + 1]],
    ]
}

/// A margin value made finite for the grid and the clipping: NaN counts as outside, and an
/// infinite margin keeps its sign.
fn finite(margin: f64) -> f64 {
    if margin.is_nan() {
        -1.0
    } else if margin == f64::INFINITY {
        1.0
    } else if margin == f64::NEG_INFINITY {
        -1.0
    } else {
        margin
    }
}
