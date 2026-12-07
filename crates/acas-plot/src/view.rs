//! The visible region and the sampled curves.

/// The visible region in data coordinates: `x.0 < x.1`, `y.0 < y.1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The horizontal range.
    pub x: (f64, f64),
    /// The vertical range.
    pub y: (f64, f64),
}

/// A connected piece of a curve, as points in data coordinates.
pub type Polyline = Vec<[f64; 2]>;
