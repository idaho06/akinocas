//! Contouring of implicit curves `f(x, y) = 0` (implementation-plan P7.7; plotting.md §4).

use crate::{Compiled, Polyline, View};

/// The zero set of `f` (compiled over `[x, y]`, in that order) inside `view`, for a pane of
/// `px` pixels: marching squares on cells of about 4 px, cells with a sign change refined once,
/// the segments joined into polylines. A closed curve's polyline ends at its first point. The
/// effort is bounded by the grid.
pub fn sample_implicit(f: &Compiled, view: &View, px: (u32, u32)) -> Vec<Polyline> {
    let _ = (f, view, px);
    todo!("P7.7")
}
