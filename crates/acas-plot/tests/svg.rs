//! SVG export: ticks, labels, the pixel mapping and
//! the document's structure. No float snapshots: counts and exact mappings only.

use acas_plot::View;
use acas_plot::svg::{SvgCurve, render, tick_label, ticks, to_pixel};

const VIEW: View = View {
    x: (-5.0, 5.0),
    y: (-5.0, 5.0),
};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
}

fn assert_ticks(got: Vec<f64>, want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!(close(*g, *w), "{got:?} vs {want:?}");
    }
}

fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

fn curve(polylines: Vec<Vec<[f64; 2]>>, label: &str) -> SvgCurve {
    SvgCurve {
        polylines,
        rgb: [0x12, 0xab, 0xef],
        label: label.into(),
        dots: false,
        fills: Vec::new(),
        dashed: Vec::new(),
    }
}

fn dots(polylines: Vec<Vec<[f64; 2]>>, label: &str) -> SvgCurve {
    SvgCurve {
        dots: true,
        ..curve(polylines, label)
    }
}

// ---- ticks ----

#[test]
fn ticks_take_the_smallest_1_2_5_step_that_fits() {
    assert_ticks(
        ticks(-5.0, 5.0, 11),
        &[-5., -4., -3., -2., -1., 0., 1., 2., 3., 4., 5.],
    );
    assert_ticks(ticks(-5.0, 5.0, 10), &[-4., -2., 0., 2., 4.]);
    assert_ticks(ticks(0.0, 1.0, 5), &[0.0, 0.5, 1.0]);
    assert_ticks(ticks(0.0, 1.0, 6), &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
    assert_ticks(ticks(0.0, 100.0, 5), &[0.0, 50.0, 100.0]);
    assert_ticks(ticks(0.13, 0.31, 4), &[0.15, 0.2, 0.25, 0.3]);
}

#[test]
fn ticks_are_exact_multiples_and_zero_is_zero() {
    let t = ticks(-1.0, 1.0, 21);
    assert_eq!(t.len(), 21);
    assert!(t.contains(&0.0));
    assert!(t.iter().all(|v| !(*v == 0.0 && v.is_sign_negative())));
}

#[test]
fn ticks_of_a_bad_range_are_empty() {
    assert!(ticks(1.0, 1.0, 10).is_empty());
    assert!(ticks(2.0, 1.0, 10).is_empty());
    assert!(ticks(f64::NAN, 1.0, 10).is_empty());
    assert!(ticks(0.0, f64::INFINITY, 10).is_empty());
    assert!(ticks(0.0, 1.0, 0).is_empty());
}

#[test]
fn ticks_never_exceed_the_maximum() {
    for (lo, hi) in [(-3.7, 12.1), (1e-6, 3e-6), (-1e9, 1e9), (0.0, 7.0)] {
        for max in 1..15 {
            let t = ticks(lo, hi, max);
            assert!(t.len() <= max, "{lo}..{hi} max {max}: {t:?}");
            assert!(t.iter().all(|v| *v >= lo && *v <= hi), "{t:?}");
        }
    }
}

// ---- labels ----

#[test]
fn labels_have_the_decimals_the_step_needs() {
    assert_eq!(tick_label(2.0, 1.0), "2");
    assert_eq!(tick_label(-40.0, 20.0), "-40");
    assert_eq!(tick_label(0.5, 0.5), "0.5");
    assert_eq!(tick_label(0.4, 0.2), "0.4");
    assert_eq!(tick_label(0.15, 0.05), "0.15");
    assert_eq!(tick_label(1.0, 0.2), "1.0");
    assert_eq!(tick_label(-0.0, 1.0), "0");
    assert_eq!(tick_label(-1e-17, 0.1), "0.0");
}

// ---- pixels ----

#[test]
fn data_maps_to_pixels_with_y_up() {
    let size = (100, 200);
    assert_eq!(to_pixel(&VIEW, size, [0.0, 0.0]), [50.0, 100.0]);
    assert_eq!(to_pixel(&VIEW, size, [-5.0, 5.0]), [0.0, 0.0]);
    assert_eq!(to_pixel(&VIEW, size, [5.0, -5.0]), [100.0, 200.0]);
    let [x, y] = to_pixel(
        &View {
            x: (1.0, 3.0),
            y: (10.0, 20.0),
        },
        (400, 300),
        [1.5, 12.5],
    );
    assert!(close(x, 100.0) && close(y, 225.0), "{x} {y}");
}

// ---- the document ----

#[test]
fn the_document_has_the_size_and_a_background() {
    let svg = render(&[], &VIEW, (640, 480), false);
    assert!(svg.starts_with("<svg "), "{svg}");
    assert!(svg.contains("xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("width=\"640\""));
    assert!(svg.contains("height=\"480\""));
    assert!(svg.contains("viewBox=\"0 0 640 480\""));
    assert!(svg.contains("<rect"));
    assert!(svg.trim_end().ends_with("</svg>"));
    assert!(!svg.contains('\r'));
}

#[test]
fn the_grid_has_one_line_per_tick_and_only_when_asked() {
    let size = (640, 480);
    let xs = ticks(-5.0, 5.0, 640 / 80).len();
    let ys = ticks(-5.0, 5.0, 480 / 40).len();
    let with = render(&[], &VIEW, size, true);
    assert_eq!(count(&with, "class=\"grid\""), xs + ys);
    assert_eq!(count(&with, "class=\"tick\""), xs + ys);
    let without = render(&[], &VIEW, size, false);
    assert_eq!(count(&without, "class=\"grid\""), 0);
    assert_eq!(count(&without, "class=\"tick\""), xs + ys, "labels stay");
}

#[test]
fn a_tiny_picture_still_gets_two_ticks_per_axis_at_most() {
    let svg = render(&[], &VIEW, (50, 30), true);
    let xs = ticks(-5.0, 5.0, 2).len();
    let ys = ticks(-5.0, 5.0, 2).len();
    assert_eq!(count(&svg, "class=\"grid\""), xs + ys);
}

#[test]
fn axes_are_drawn_only_where_zero_is_in_view() {
    assert_eq!(
        count(&render(&[], &VIEW, (100, 100), false), "class=\"axis\""),
        2
    );
    let right = View {
        x: (1.0, 2.0),
        y: (-1.0, 1.0),
    };
    assert_eq!(
        count(&render(&[], &right, (100, 100), false), "class=\"axis\""),
        1
    );
    let away = View {
        x: (1.0, 2.0),
        y: (1.0, 2.0),
    };
    assert_eq!(
        count(&render(&[], &away, (100, 100), false), "class=\"axis\""),
        0
    );
    let edge = View {
        x: (0.0, 2.0),
        y: (-2.0, 0.0),
    };
    assert_eq!(
        count(&render(&[], &edge, (100, 100), false), "class=\"axis\""),
        2
    );
}

#[test]
fn each_finite_run_of_two_or_more_points_is_one_path() {
    let c = curve(
        vec![
            vec![[0.0, 0.0], [1.0, 1.0], [2.0, 4.0]],
            vec![[3.0, 0.0], [f64::NAN, 1.0], [4.0, 0.0], [4.5, 1.0]],
            vec![[1.0, 1.0]],
            vec![[1.0, f64::INFINITY], [2.0, 2.0]],
        ],
        "",
    );
    let svg = render(&[c], &VIEW, (100, 100), false);
    assert_eq!(count(&svg, "class=\"curve\""), 2, "{svg}");
    assert!(svg.contains("stroke=\"#12abef\""), "{svg}");
    assert!(!svg.contains("NaN") && !svg.contains("inf"), "{svg}");
}

#[test]
fn a_path_starts_at_the_first_points_pixel() {
    let c = curve(vec![vec![[0.0, 0.0], [5.0, 5.0]]], "");
    let svg = render(&[c], &VIEW, (100, 100), false);
    let d = svg
        .split(" d=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a path");
    let numbers: Vec<f64> = d
        .split(|c: char| c == 'M' || c == 'L' || c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().expect("a number"))
        .collect();
    assert_eq!(numbers.len(), 4, "{d}");
    assert!(close(numbers[0], 50.0) && close(numbers[1], 50.0), "{d}");
    assert!(close(numbers[2], 100.0) && close(numbers[3], 0.0), "{d}");
}

#[test]
fn the_legend_lists_labelled_curves_in_order_and_escapes_them() {
    let curves = [
        curve(vec![], "#1: x^2"),
        curve(vec![], ""),
        curve(vec![], "a < b & \"c\""),
    ];
    let svg = render(&curves, &VIEW, (100, 100), false);
    assert_eq!(count(&svg, "class=\"legend\""), 2);
    let first = svg.find("#1: x^2").expect("first label");
    let second = svg
        .find("a &lt; b &amp; &quot;c&quot;")
        .expect("escaped label");
    assert!(first < second);
    assert!(!svg.contains("a < b"));
}

// ---- tick label placement and clipping ----

/// The `(x, y)` of every `<text class="tick" …>` element.
fn tick_positions(svg: &str) -> Vec<(f64, f64)> {
    svg.lines()
        .filter(|l| l.contains("class=\"tick\""))
        .map(|l| {
            let attr = |name: &str| -> f64 {
                let start = l.find(&format!(" {name}=\"")).expect("attribute") + name.len() + 3;
                let end = start + l[start..].find('"').unwrap();
                l[start..end].parse().unwrap()
            };
            (attr("x"), attr("y"))
        })
        .collect()
}

#[test]
fn tick_labels_sit_beside_the_axes() {
    // -5..5 on both axes in 100×100: the axes cross at (50, 50).
    let svg = render(&[], &VIEW, (100, 100), false);
    let xs = ticks(-5.0, 5.0, 2).len();
    let positions = tick_positions(&svg);
    let (x_labels, y_labels) = positions.split_at(xs);
    assert!(
        x_labels.iter().all(|&(_, y)| close(y, 62.0)),
        "x labels just below the x axis: {x_labels:?}"
    );
    assert!(
        y_labels.iter().all(|&(x, _)| close(x, 53.0)),
        "y labels just right of the y axis: {y_labels:?}"
    );
}

#[test]
fn tick_labels_stay_inside_when_an_axis_is_out_of_view() {
    let away = View {
        x: (1.0, 2.0),
        y: (1.0, 2.0),
    };
    let (w, h) = (200, 100);
    let svg = render(&[], &away, (w, h), true);
    for (x, y) in tick_positions(&svg) {
        assert!((0.0..=f64::from(w) - 1.0).contains(&x), "x {x}");
        assert!((10.0..=f64::from(h) - 2.0).contains(&y), "y {y}");
    }
}

#[test]
fn the_curves_are_clipped_to_the_picture() {
    let c = curve(vec![vec![[0.0, 0.0], [5.0, 50.0]]], "");
    let svg = render(&[c], &VIEW, (100, 100), false);
    assert!(svg.contains("<clipPath id=\"plot\">"), "{svg}");
    let group = svg
        .find("<g clip-path=\"url(#plot)\">")
        .expect("a clipped group");
    let path = svg.find("class=\"curve\"").expect("a path");
    let end = svg.find("</g>").expect("the group ends");
    assert!(group < path && path < end, "{svg}");
}

// ---- raster-safe path coordinates ----

/// Every number in every `d="…"` attribute of `svg`, in order.
fn path_numbers(svg: &str) -> Vec<f64> {
    svg.split(" d=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .flat_map(|d| {
            d.split(|c: char| c == 'M' || c == 'L' || c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .map(|s| s.parse().expect("a number"))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn path_coordinates_are_clamped_to_a_few_picture_sizes() {
    // A near-pole sample point: finite, but far outside the view, so its pixel is huge and
    // breaks external rasterizers. The pane clips it anyway, so clamping loses nothing.
    let c = curve(vec![vec![[0.0, 0.0], [1.0, -1.9e14], [2.0, 4.0]]], "");
    let svg = render(&[c], &VIEW, (600, 400), false);
    let numbers = path_numbers(&svg);
    assert!(!numbers.is_empty(), "{svg}");
    for n in &numbers {
        assert!(n.abs() <= 4.0 * 600.0, "{n} in {svg}");
    }
    assert!(!svg.contains("e14"), "{svg}");
}

#[test]
fn clamping_keeps_in_view_and_mildly_out_of_view_points_exact() {
    // y = -50 is out of view (-5..5) but its pixel 2200 is within the clamp bound, and the
    // in-view points map exactly: clamping only touches extreme coordinates.
    let c = curve(vec![vec![[0.0, 0.0], [2.0, -50.0], [5.0, 5.0]]], "");
    let svg = render(&[c], &VIEW, (600, 400), false);
    let d = svg
        .split(" d=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a path");
    assert_eq!(d, "M 300 200 L 420 2200 L 600 0", "{d}");
}

// Near 1e16 a step of 0.5 is below the spacing of f64, so a tick index can stop advancing;
// a watchdog aborts the process instead of hanging.

#[test]
fn ticks_of_a_range_below_float_spacing_end() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(20));
        eprintln!("ticks: still running after 20 s, aborting");
        std::process::abort();
    });
    for (lo, hi) in [
        (1e16, 1e16 + 2.0),
        (-1e17, -1e17 + 16.0),
        (1e300, 1.000000000001e300),
    ] {
        for max in [2, 5, 10, 25] {
            let ts = ticks(lo, hi, max);
            assert!(ts.len() <= max, "{lo}..{hi}, max {max}: {ts:?}");
            assert!(
                ts.iter().all(|t| (lo..=hi).contains(t)),
                "{lo}..{hi}: {ts:?}"
            );
            assert!(ts.windows(2).all(|w| w[0] <= w[1]), "{lo}..{hi}: {ts:?}");
        }
    }
}

// ---- dots ----

#[test]
fn a_dots_curve_is_one_circle_per_point_and_no_path() {
    let svg = render(
        &[dots(
            vec![vec![[0.0, 0.0], [1.0, 1.0]], vec![[-2.0, 3.0]]],
            "",
        )],
        &VIEW,
        (100, 100),
        false,
    );
    assert_eq!(count(&svg, "class=\"dot\""), 3, "{svg}");
    assert_eq!(count(&svg, "class=\"curve\""), 0, "{svg}");
    assert!(count(&svg, "fill=\"#12abef\"") >= 3, "{svg}");
}

#[test]
fn a_dot_sits_at_its_pixel() {
    let svg = render(
        &[dots(vec![vec![[0.0, 0.0]]], "")],
        &VIEW,
        (100, 100),
        false,
    );
    assert!(svg.contains("cx=\"50\" cy=\"50\""), "{svg}");
}

#[test]
fn a_dot_outside_the_picture_is_not_drawn() {
    let svg = render(
        &[dots(vec![vec![[50.0, 0.0], [0.0, -50.0]]], "")],
        &VIEW,
        (100, 100),
        false,
    );
    assert_eq!(count(&svg, "class=\"dot\""), 0, "{svg}");
}

#[test]
fn a_labelled_dots_curve_is_in_the_legend() {
    let svg = render(
        &[dots(vec![vec![[0.0, 0.0]]], "points")],
        &VIEW,
        (100, 100),
        false,
    );
    assert!(svg.contains("points"), "{svg}");
}

// ---- regions ----

#[test]
fn a_region_is_translucent_polygons_under_its_boundaries() {
    let region = SvgCurve {
        fills: vec![vec![[0.0, 0.0], [5.0, 0.0], [0.0, 5.0]]],
        ..curve(vec![vec![[0.0, 0.0], [5.0, 0.0]]], "r")
    };
    let svg = render(&[region], &VIEW, (640, 480), false);
    assert_eq!(count(&svg, "<polygon class=\"region\""), 1, "{svg}");
    assert!(
        svg.contains("fill=\"#12abef\" fill-opacity=\"0.25\""),
        "{svg}"
    );
    let fill = svg.find("<polygon class=\"region\"").expect("a polygon");
    let line = svg.find("<path class=\"curve\"").expect("a boundary");
    assert!(fill < line, "{svg}");
    assert!(!svg.contains("stroke-dasharray"), "{svg}");
}

#[test]
fn a_strict_boundary_is_dashed() {
    let region = SvgCurve {
        dashed: vec![vec![[0.0, 0.0], [5.0, 5.0]]],
        ..curve(Vec::new(), "r")
    };
    let svg = render(&[region], &VIEW, (640, 480), false);
    assert_eq!(count(&svg, "<path class=\"curve\""), 1, "{svg}");
    assert_eq!(count(&svg, "stroke-dasharray=\"6 4\""), 1, "{svg}");
}
