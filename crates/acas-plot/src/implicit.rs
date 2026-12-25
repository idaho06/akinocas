//! Contouring of implicit curves `f(x, y) = 0`.

use std::collections::HashMap;

use crate::{Compiled, Polyline, View};

/// The zero set of `f` (compiled over `[x, y]`, in that order) inside `view`, for a pane of
/// `px` pixels: marching squares on cells of about 4 px, cells with a sign change refined once,
/// the segments joined into polylines. A closed curve's polyline ends at its first point. The
/// effort is bounded by the grid.
pub fn sample_implicit(f: &Compiled, view: &View, px: (u32, u32)) -> Vec<Polyline> {
    let nx = (px.0 / 4).max(1) as usize;
    let ny = (px.1 / 4).max(1) as usize;
    let mut c = Contourer {
        f,
        view,
        nx,
        ny,
        points: HashMap::new(),
        segs: Vec::new(),
    };
    // `f` at every corner of the coarse grid, once; those corners are the even fine lines.
    let mut g = Vec::with_capacity((nx + 1) * (ny + 1));
    for j in 0..=ny {
        for i in 0..=nx {
            g.push(c.eval(2 * i, 2 * j));
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            if c.sign_change(&g, i, j) {
                c.refine(&g, i, j);
            }
        }
    }
    c.into_polylines()
}

/// The bisection steps toward the domain's edge along a cut segment.
const EDGE_STEPS: usize = 40;

/// `lines` clipped to the domain `domain` (compiled over `[x, y]`, finite inside it, NaN
/// outside): each polyline is walked segment by segment — a segment with both ends inside is
/// kept whole (the domain is a box and a segment is straight, so it lies inside), one with a
/// single inside end is cut by bisection at the last inside point, where the polyline ends or
/// starts, and one with both ends outside is dropped. No returned point is outside the domain,
/// and only polylines of at least two points are returned.
pub(crate) fn clip_to_domain(lines: Vec<Polyline>, domain: &Compiled) -> Vec<Polyline> {
    let inside = |p: &[f64; 2]| domain.eval(p).is_finite();
    let mut clipped = Vec::new();
    for line in lines {
        let mut cur: Polyline = Vec::new();
        for seg in line.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            match (inside(&a), inside(&b)) {
                (true, true) => {
                    if cur.is_empty() {
                        cur.push(a);
                    }
                    cur.push(b);
                }
                (true, false) => {
                    if cur.is_empty() {
                        cur.push(a);
                    }
                    cur.push(edge_point(domain, a, b));
                    clipped.push(std::mem::take(&mut cur));
                }
                (false, true) => {
                    cur.push(edge_point(domain, b, a));
                    cur.push(b);
                }
                (false, false) => {}
            }
        }
        clipped.push(cur);
    }
    clipped.retain(|line| line.len() >= 2);
    clipped
}

/// The last point of the segment from `inside` to `outside` still inside the domain, found by
/// bisection along the segment: `domain` is finite at `inside` and NaN at `outside`.
fn edge_point(domain: &Compiled, mut inside: [f64; 2], mut outside: [f64; 2]) -> [f64; 2] {
    for _ in 0..EDGE_STEPS {
        let m = [
            0.5 * (inside[0] + outside[0]),
            0.5 * (inside[1] + outside[1]),
        ];
        if m == inside || m == outside {
            break;
        }
        if domain.eval(&m).is_finite() {
            inside = m;
        } else {
            outside = m;
        }
    }
    inside
}

/// A crossed fine-grid edge as `(a, b, vertical)`: the horizontal edge from `(a, b)` to
/// `(a + 1, b)`, or the vertical edge from `(a, b)` to `(a, b + 1)`, in fine units (a coarse
/// cell spans two fine cells per axis). Keying a crossing by its edge makes the two sub-cells
/// sharing the edge register the very same point.
type Edge = (usize, usize, bool);

/// Marching squares over `view`: the evaluator, the grid sizes, the point of every crossed
/// fine-grid edge and the segments collected as pairs of crossed edges.
struct Contourer<'a> {
    f: &'a Compiled,
    view: &'a View,
    /// The number of coarse columns; the fine grid has `2 * nx + 1` vertical lines.
    nx: usize,
    /// The number of coarse rows.
    ny: usize,
    /// The point of every crossed edge, keyed by the edge.
    points: HashMap<Edge, [f64; 2]>,
    /// The segments as pairs of crossed edges.
    segs: Vec<(Edge, Edge)>,
}

impl Contourer<'_> {
    /// The x of fine line `a`; fine lines `0..=2 * nx` span the view, so the coarse corners are
    /// the even lines and both grids share their coordinates exactly.
    fn x_of(&self, a: usize) -> f64 {
        self.view.x.0 + (self.view.x.1 - self.view.x.0) * (a as f64 / (2 * self.nx) as f64)
    }

    /// The y of fine line `b`.
    fn y_of(&self, b: usize) -> f64 {
        self.view.y.0 + (self.view.y.1 - self.view.y.0) * (b as f64 / (2 * self.ny) as f64)
    }

    /// `f` at the fine corner `(a, b)`.
    fn eval(&self, a: usize, b: usize) -> f64 {
        self.f.eval(&[self.x_of(a), self.y_of(b)])
    }

    /// The values of `g` at the four corners of the coarse cell `(i, j)`, as bottom-left,
    /// bottom-right, top-left, top-right. `g` holds the coarse corner values, row-major with
    /// `nx + 1` columns.
    fn corners(&self, g: &[f64], i: usize, j: usize) -> [f64; 4] {
        let w = self.nx + 1;
        [
            g[j * w + i],
            g[j * w + i + 1],
            g[(j + 1) * w + i],
            g[(j + 1) * w + i + 1],
        ]
    }

    /// Whether the coarse cell `(i, j)` has all corners finite and a sign change, with 0 counted
    /// as positive.
    fn sign_change(&self, g: &[f64], i: usize, j: usize) -> bool {
        let c = self.corners(g, i, j);
        c.iter().all(|v| v.is_finite()) && c.iter().any(|v| *v < 0.0) && c.iter().any(|v| *v >= 0.0)
    }

    /// Refines the coarse cell `(i, j)` once: evaluates the new corners of its 2×2 sub-cells
    /// and contours each of them.
    fn refine(&mut self, g: &[f64], i: usize, j: usize) {
        let mut fine = [[0.0; 3]; 3];
        let [bl, br, tl, tr] = self.corners(g, i, j);
        fine[0][0] = bl;
        fine[2][0] = br;
        fine[0][2] = tl;
        fine[2][2] = tr;
        for (a, col) in fine.iter_mut().enumerate() {
            for (b, slot) in col.iter_mut().enumerate() {
                if a % 2 == 0 && b % 2 == 0 {
                    continue; // a coarse corner, already in `fine`
                }
                *slot = self.eval(2 * i + a, 2 * j + b);
            }
        }
        for b0 in 0..2 {
            for a0 in 0..2 {
                self.subcell(i, j, a0, b0, &fine);
            }
        }
    }

    /// Contours the sub-cell `(a0, b0)` of the coarse cell `(i, j)`, the fine square from
    /// `(2i + a0, 2j + b0)` to `(2i + a0 + 2, 2j + b0 + 2)`: joins its edge crossings into
    /// segments per the marching-squares table.
    fn subcell(&mut self, i: usize, j: usize, a0: usize, b0: usize, fine: &[[f64; 3]; 3]) {
        let v = [
            fine[a0][b0],
            fine[a0 + 1][b0],
            fine[a0 + 1][b0 + 1],
            fine[a0][b0 + 1],
        ];
        if v.iter().any(|x| !x.is_finite()) {
            return; // a non-finite corner: no segment ever touches it
        }
        // Corner signs as bits 0..3 of the case (c00, c10, c11, c01); 0 counts as positive.
        let mut idx = 0u8;
        for (k, x) in v.iter().enumerate() {
            if *x < 0.0 {
                idx |= 1 << k;
            }
        }
        if idx == 0 || idx == 15 {
            return; // no sign change
        }
        let (fa, fb) = (2 * i + a0, 2 * j + b0);
        let p = [
            [self.x_of(fa), self.y_of(fb)],
            [self.x_of(fa + 1), self.y_of(fb)],
            [self.x_of(fa + 1), self.y_of(fb + 1)],
            [self.x_of(fa), self.y_of(fb + 1)],
        ];
        // The edges 0..3 (bottom, right, top, left) as (from-corner, to-corner, edge id), each
        // crossed from its canonical end (left to right, bottom to top) so the neighbouring
        // sub-cell computes the same point.
        let edges: [(usize, usize, Edge); 4] = [
            (0, 1, (fa, fb, false)),
            (1, 2, (fa + 1, fb, true)),
            (3, 2, (fa, fb + 1, false)),
            (0, 3, (fa, fb, true)),
        ];
        let cross: [Option<Edge>; 4] = edges.map(|(u, w, id)| {
            if (v[u] < 0.0) != (v[w] < 0.0) {
                Some(self.crossing(id, p[u], v[u], p[w], v[w]))
            } else {
                None
            }
        });
        // The pairs of crossed edges to join, by case. The two saddles (5 and 10) are decided by
        // the sign at the centre of the sub-cell; a non-finite centre counts as positive.
        let centre_neg = match idx {
            5 | 10 => {
                self.f
                    .eval(&[0.5 * (p[0][0] + p[2][0]), 0.5 * (p[0][1] + p[2][1])])
                    < 0.0
            }
            _ => false,
        };
        let pairs: &[(usize, usize)] = match idx {
            1 | 14 => &[(3, 0)],
            2 | 13 => &[(0, 1)],
            3 | 12 => &[(3, 1)],
            4 | 11 => &[(1, 2)],
            6 | 9 => &[(0, 2)],
            7 | 8 => &[(3, 2)],
            5 if centre_neg => &[(0, 1), (3, 2)],
            5 => &[(3, 0), (1, 2)],
            _ if centre_neg => &[(0, 3), (1, 2)],
            _ => &[(0, 1), (3, 2)],
        };
        for &(k, l) in pairs {
            if let (Some(a), Some(b)) = (cross[k], cross[l]) {
                self.segs.push((a, b));
            }
        }
    }

    /// The crossing of the edge `id` between `pa` (value `va`) and `pb` (value `vb`), by linear
    /// interpolation of `f` along the edge, registered under `id`.
    fn crossing(&mut self, id: Edge, pa: [f64; 2], va: f64, pb: [f64; 2], vb: f64) -> Edge {
        let t = va / (va - vb);
        let point = [pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1])];
        self.points.entry(id).or_insert(point);
        id
    }

    /// Extends `chain` at its far end while an unused segment meets it there.
    fn grow_end(&self, chain: &mut Vec<Edge>, at: &HashMap<Edge, Vec<usize>>, used: &mut [bool]) {
        loop {
            let last = chain[chain.len() - 1];
            let next = at
                .get(&last)
                .and_then(|v| v.iter().copied().find(|&s| !used[s]));
            match next {
                Some(s) => {
                    used[s] = true;
                    let (u, w) = self.segs[s];
                    chain.push(if u == last { w } else { u });
                }
                None => break,
            }
        }
    }

    /// Joins the segments into polylines by their shared edge crossings. A closed chain ends
    /// with a copy of its first point; every polyline has at least two points.
    fn into_polylines(self) -> Vec<Polyline> {
        // The segments meeting at each crossed edge (at most two, one per sub-cell).
        let mut at: HashMap<Edge, Vec<usize>> = HashMap::new();
        for (k, &(a, b)) in self.segs.iter().enumerate() {
            at.entry(a).or_default().push(k);
            at.entry(b).or_default().push(k);
        }
        let mut used = vec![false; self.segs.len()];
        let mut lines = Vec::new();
        for (k, &seg) in self.segs.iter().enumerate() {
            if used[k] {
                continue;
            }
            used[k] = true;
            let mut chain = vec![seg.0, seg.1];
            self.grow_end(&mut chain, &at, &mut used);
            // A chain that came back to its first edge is closed; an open one also grows at
            // its near end, which is the far end of the reversed chain.
            if chain[0] != chain[chain.len() - 1] {
                chain.reverse();
                self.grow_end(&mut chain, &at, &mut used);
                chain.reverse();
            }
            let line: Polyline = chain
                .iter()
                .filter_map(|e| self.points.get(e).copied())
                .collect();
            if line.len() >= 2 {
                lines.push(line);
            }
        }
        lines
    }
}
