//! Spike S3: compare `formulary` and `latex-rust` as the math renderer (rendering.md §7).

pub mod app;
pub mod corpus;
pub mod latex;
pub mod layout;
pub mod paint;
pub mod probe;
pub mod raster;

/// The three committed math fonts (`fonts/LICENSES.md`): display name and file bytes.
pub const FONTS: [(&str, &[u8]); 3] = [
    (
        "Latin Modern Math",
        include_bytes!("../fonts/latinmodern-math.otf"),
    ),
    (
        "New Computer Modern Math",
        include_bytes!("../fonts/NewCMMath-Regular.otf"),
    ),
    (
        "STIX Two Math",
        include_bytes!("../fonts/STIXTwoMath-Regular.otf"),
    ),
];
