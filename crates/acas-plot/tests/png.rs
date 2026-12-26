//! The PNG raster of a plot: `png::render_png` draws the sampled curves into an 8-bit RGBA
//! PNG with tiny-skia, at the requested picture size. The pixels are read back by decoding
//! the PNG, so the tests check what a rasterizer would see, not the encoder's internals.

use acas_plot::View;
use acas_plot::png::{DEFAULT_SIZE, render_png};
use acas_plot::svg::SvgCurve;

const VIEW: View = View {
    x: (-10.0, 10.0),
    y: (-10.0, 10.0),
};

fn curve(polylines: Vec<Vec<[f64; 2]>>) -> SvgCurve {
    SvgCurve {
        polylines,
        rgb: [0x42, 0x79, 0xe0],
        label: String::new(),
        dots: false,
        fills: Vec::new(),
        dashed: Vec::new(),
    }
}

/// The width and height from the PNG's signature and IHDR chunk.
fn ihdr_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "the PNG magic bytes");
    assert_eq!(&png[12..16], b"IHDR", "the first chunk is IHDR");
    (
        u32::from_be_bytes(png[16..20].try_into().unwrap()),
        u32::from_be_bytes(png[20..24].try_into().unwrap()),
    )
}

/// Decodes `png` back into a pixmap.
fn pixels(png: &[u8]) -> tiny_skia::Pixmap {
    tiny_skia::Pixmap::decode_png(png).expect("the rendered bytes decode as a PNG")
}

fn non_white(pixmap: &tiny_skia::Pixmap) -> usize {
    pixmap
        .pixels()
        .iter()
        .filter(|p| p.alpha() != 0 && !(p.red() == 255 && p.green() == 255 && p.blue() == 255))
        .count()
}

#[test]
fn the_default_picture_size_is_1200x800() {
    assert_eq!(DEFAULT_SIZE, (1200, 800));
}

#[test]
fn a_plot_without_grid_axes_or_curves_is_a_white_png_of_the_requested_size() {
    // A view without zero on either axis draws no axes, so nothing is stroked.
    let view = View {
        x: (1.0, 2.0),
        y: (1.0, 2.0),
    };
    let png = render_png(&[], &view, (1200, 800), false).expect("renders");
    assert_eq!(ihdr_size(&png), (1200, 800));
    let pixmap = pixels(&png);
    assert_eq!((pixmap.width(), pixmap.height()), (1200, 800));
    assert_eq!(non_white(&pixmap), 0);
}

#[test]
fn a_diagonal_curve_strokes_its_own_colour() {
    let png = render_png(
        &[curve(vec![vec![[-10.0, -10.0], [10.0, 10.0]]])],
        &VIEW,
        (1200, 800),
        false,
    )
    .expect("renders");
    assert_eq!(ihdr_size(&png), (1200, 800));
    let pixmap = pixels(&png);
    // The data point (5, 5) sits at pixel (900, 200), away from both axes: the curve's
    // blue (0x42, 0x79, 0xe0) dominates there.
    let p = pixmap.pixel(900, 200).expect("inside the pixmap");
    assert!(
        p.blue() > p.red() && p.red() < 200,
        "the pixel at (900, 200) is the curve's blue, got {p:?}"
    );
}

#[test]
fn grid_lines_are_drawn_across_the_picture() {
    let plain = pixels(&render_png(&[], &VIEW, (1200, 800), false).expect("renders"));
    let gridded = pixels(&render_png(&[], &VIEW, (1200, 800), true).expect("renders"));
    assert!(
        non_white(&gridded) > non_white(&plain),
        "the grid adds ink: {} vs {}",
        non_white(&gridded),
        non_white(&plain)
    );
}

#[test]
fn a_near_pole_spike_still_renders_inside_the_picture() {
    // The sampler can leave a huge coordinate; the clamp keeps the stroke local, so the pixmap
    // comes out at the requested size instead of blowing up.
    let png = render_png(
        &[curve(vec![vec![[0.0, 0.0], [1e14, 1e14]]])],
        &VIEW,
        (1200, 800),
        false,
    )
    .expect("renders");
    assert_eq!(ihdr_size(&png), (1200, 800));
}

#[test]
fn a_zero_sized_picture_is_an_error() {
    assert!(render_png(&[], &VIEW, (0, 800), true).is_err());
    assert!(render_png(&[], &VIEW, (1200, 0), true).is_err());
}

#[test]
fn a_dots_curve_paints_each_point_and_nothing_between() {
    let dots = SvgCurve {
        dots: true,
        ..curve(vec![vec![[5.0, 5.0], [-5.0, -5.0]]])
    };
    let png = render_png(&[dots], &VIEW, (1200, 800), false).expect("renders");
    let pixmap = pixels(&png);
    // (5, 5) is pixel (900, 200) and (-5, -5) is pixel (300, 600), away from both axes.
    for (x, y) in [(900, 200), (300, 600)] {
        let p = pixmap.pixel(x, y).expect("inside the pixmap");
        assert!(
            p.blue() > p.red() && p.red() < 200,
            "a dot at ({x}, {y}), got {p:?}"
        );
    }
    // The segment's midpoint (0, 0) lies on the axes' crossing, so look at a point of the segment
    // away from them: (2.5, 2.5) is pixel (750, 300) and stays white.
    let p = pixmap.pixel(750, 300).expect("inside the pixmap");
    assert!(
        p.red() == 255 && p.green() == 255 && p.blue() == 255,
        "no line between dots, got {p:?}"
    );
}

#[test]
fn a_region_tints_its_inside() {
    let view = View {
        x: (1.0, 2.0),
        y: (1.0, 2.0),
    };
    let region = SvgCurve {
        fills: vec![vec![[1.0, 1.0], [1.5, 1.0], [1.5, 2.0], [1.0, 2.0]]],
        ..curve(Vec::new())
    };
    let png = render_png(&[region], &view, (100, 100), false).expect("renders");
    let pixmap = pixels(&png);
    let inside = pixmap.pixel(25, 50).expect("inside");
    let outside = pixmap.pixel(75, 50).expect("outside");
    assert!(inside.blue() > inside.red(), "{inside:?}");
    assert!(inside.red() > 150, "translucent, not solid: {inside:?}");
    assert_eq!(
        (outside.red(), outside.green(), outside.blue()),
        (255, 255, 255)
    );
}

#[test]
fn a_dashed_line_leaves_gaps() {
    let view = View {
        x: (1.0, 2.0),
        y: (1.0, 2.0),
    };
    let line = vec![vec![[1.0, 1.5], [2.0, 1.5]]];
    let solid = render_png(&[curve(line.clone())], &view, (200, 200), false).expect("renders");
    let strict = SvgCurve {
        dashed: line,
        ..curve(Vec::new())
    };
    let dashed = render_png(&[strict], &view, (200, 200), false).expect("renders");
    let solid = non_white(&pixels(&solid));
    let dashed = non_white(&pixels(&dashed));
    assert!(
        dashed > solid / 3 && dashed < solid * 4 / 5,
        "{dashed} of {solid}"
    );
}
