//! The session's plot: curves are undoable, the view and the pane's place are saved but not
//! undone, and the plot is in the file.

use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_session::{
    Curve, EditError, EntryId, FileError, PanePlace, PlotView, Provenance, Session,
};
use serde_json::{Value, json};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn curve(text: &str, source: Option<EntryId>) -> Curve {
    Curve {
        expr: typed(text),
        source,
        range: None,
        discrete: None,
        domain: Vec::new(),
    }
}

fn zoomed() -> PlotView {
    PlotView {
        x: (-1.0, 3.0),
        y: (-0.5, 2.5),
        lock_aspect: true,
        grid: false,
    }
}

/// `#1: x^2` (typed), plotted, and `[cos t, sin t]` on −π..π, plotted from no entry; the view
/// zoomed and the pane Beside.
fn plotted() -> Session {
    let mut s = Session::new();
    let id = s.append(typed("x^2"), Some("x^2".into()), Provenance::Authored);
    s.add_curve(curve("x^2", Some(id)));
    s.add_curve(Curve {
        expr: typed("[cos(t), sin(t)]"),
        source: None,
        range: Some((typed("-pi"), typed("pi"))),
        discrete: None,
        domain: Vec::new(),
    });
    s.set_plot_view(zoomed());
    s.set_pane(PanePlace::Beside);
    s
}

/// The golden plot file, written by version 0.0.0.
const PLOT_FILE: &str = include_str!("fixtures/v1-plot.acas");

fn saved(s: &Session) -> Value {
    serde_json::from_str(&s.to_json().expect("serializes")).expect("valid JSON")
}

fn load(v: &Value) -> Result<Session, FileError> {
    Session::from_json(&v.to_string())
}

// ---- the model ----

#[test]
fn a_new_session_has_no_curves_the_default_view_and_no_pane() {
    let s = Session::new();
    assert!(s.curves().is_empty());
    assert_eq!(
        *s.plot_view(),
        PlotView {
            x: (-5.0, 5.0),
            y: (-5.0, 5.0),
            lock_aspect: true,
            grid: true,
        }
    );
    assert_eq!(s.pane(), PanePlace::Hidden);
    assert_eq!(s.last_pane(), PanePlace::Beside);
}

#[test]
fn a_visible_pane_is_remembered_and_hiding_keeps_it() {
    // Show/hide reopens the pane where it was last visible.
    let mut s = Session::new();
    s.set_pane(PanePlace::Under);
    assert_eq!(s.last_pane(), PanePlace::Under);
    s.set_pane(PanePlace::Hidden);
    assert_eq!(s.pane(), PanePlace::Hidden);
    assert_eq!(
        s.last_pane(),
        PanePlace::Under,
        "hiding keeps the last visible place"
    );
    s.set_pane(PanePlace::Beside);
    assert_eq!(s.last_pane(), PanePlace::Beside);
}

#[test]
fn curves_are_kept_in_the_order_added() {
    let s = plotted();
    let exprs: Vec<&Expr> = s.curves().iter().map(|c| &c.expr).collect();
    assert_eq!(exprs, [&typed("x^2"), &typed("[cos(t), sin(t)]")]);
    assert_eq!(s.curves()[0].source, Some(s.entries()[0].id));
}

#[test]
fn a_curve_is_a_copy_that_outlives_its_entry() {
    // Deleting the source entry leaves the curve as it was.
    let mut s = plotted();
    let id = s.entries()[0].id;
    s.delete(id).expect("deleted");
    assert_eq!(s.curves().len(), 2);
    assert_eq!(s.curves()[0].expr, typed("x^2"));
    assert_eq!(s.curves()[0].source, Some(id));
}

#[test]
fn removing_a_curve_returns_it() {
    let mut s = plotted();
    let removed = s.remove_curve(0).expect("removed");
    assert_eq!(removed.expr, typed("x^2"));
    assert_eq!(s.curves().len(), 1);
    assert_eq!(s.remove_curve(1), Err(EditError::NoSuchCurve(1)));
    assert_eq!(s.curves().len(), 1);
}

#[test]
fn clearing_removes_every_curve() {
    let mut s = plotted();
    s.clear_curves();
    assert!(s.curves().is_empty());
}

#[test]
fn curve_changes_are_undoable() {
    let mut s = Session::new();
    s.add_curve(curve("x^2", None));
    s.add_curve(curve("x^3", None));
    s.remove_curve(0).expect("removed");
    assert!(s.undo());
    assert_eq!(s.curves().len(), 2);
    s.clear_curves();
    assert!(s.curves().is_empty());
    assert!(s.undo());
    assert_eq!(s.curves().len(), 2);
    assert!(s.undo());
    assert!(s.undo());
    assert!(s.curves().is_empty());
    assert!(!s.can_undo());
    assert!(s.redo());
    assert_eq!(s.curves()[0].expr, typed("x^2"));
}

#[test]
fn clearing_an_empty_plot_records_nothing() {
    let mut s = Session::new();
    s.clear_curves();
    assert!(!s.can_undo());
}

#[test]
fn the_view_and_the_pane_are_not_undone() {
    // Zoom keys must not flood the undo history.
    let mut s = Session::new();
    s.set_plot_view(zoomed());
    s.set_pane(PanePlace::Under);
    assert!(!s.can_undo());
    s.add_curve(curve("x^2", None));
    let mut wider = zoomed();
    wider.x = (-10.0, 10.0);
    s.set_plot_view(wider);
    assert!(s.undo());
    assert!(s.curves().is_empty());
    assert_eq!(*s.plot_view(), wider);
    assert_eq!(s.pane(), PanePlace::Under);
    assert_eq!(s.last_pane(), PanePlace::Under);
}

#[test]
fn curves_take_part_in_equality_and_the_view_does_not() {
    let mut a = Session::new();
    let mut b = Session::new();
    a.set_plot_view(zoomed());
    assert_eq!(a, b);
    a.add_curve(curve("x^2", None));
    assert_ne!(a, b);
    b.add_curve(curve("x^2", None));
    assert_eq!(a, b);
}

#[test]
fn replacing_the_session_brings_its_plot() {
    let mut s = Session::new();
    s.replace_all(plotted());
    assert_eq!(s.curves().len(), 2);
    assert_eq!(*s.plot_view(), zoomed());
    assert_eq!(s.pane(), PanePlace::Beside);
    assert_eq!(s.last_pane(), PanePlace::Beside);
}

#[test]
fn replacing_the_session_brings_its_last_pane_place() {
    let mut other = Session::new();
    other.set_pane(PanePlace::Under);
    other.set_pane(PanePlace::Hidden);
    let mut s = Session::new();
    s.replace_all(other);
    assert_eq!(s.pane(), PanePlace::Hidden);
    assert_eq!(s.last_pane(), PanePlace::Under);
}

// ---- the file ----

#[test]
fn a_session_without_a_plot_writes_no_plots_field() {
    // The format stays at version 1 and old files are unchanged.
    let mut s = Session::new();
    s.append(typed("x^2"), None, Provenance::Authored);
    assert!(saved(&s).get("plots").is_none());
}

#[test]
fn the_plot_is_written_after_the_entries() {
    let v = saved(&plotted());
    let id = v["entries"][0]["id"].clone();
    assert_eq!(
        v["plots"],
        json!([{
            "curves": [
                { "expr": "x^2", "source": id },
                { "expr": "[cos(t), sin(t)]", "range": ["-pi", "pi"] }
            ],
            "view": { "x": [-1.0, 3.0], "y": [-0.5, 2.5], "lock_aspect": true, "grid": false },
            "pane": "beside"
        }])
    );
    let text = plotted().to_json().expect("serializes");
    assert!(text.find("\"entries\"") < text.find("\"plots\""));
}

#[test]
fn a_moved_view_or_a_shown_pane_alone_is_written() {
    let mut s = Session::new();
    s.set_pane(PanePlace::Under);
    let v = saved(&s);
    assert_eq!(v["plots"][0]["curves"], json!([]));
    assert_eq!(v["plots"][0]["pane"], json!("under"));
}

#[test]
fn the_last_pane_place_is_written_only_when_not_beside() {
    // `last_pane` is left out when Beside, so the golden files stay unchanged.
    let mut s = Session::new();
    s.set_pane(PanePlace::Under);
    s.set_pane(PanePlace::Hidden);
    let v = saved(&s);
    assert_eq!(v["plots"][0]["pane"], json!("hidden"));
    assert_eq!(v["plots"][0]["last_pane"], json!("under"));
    let v = saved(&plotted());
    assert!(
        v["plots"][0].get("last_pane").is_none(),
        "beside is the default"
    );
}

#[test]
fn the_last_pane_place_reloads() {
    let mut s = Session::new();
    s.set_pane(PanePlace::Under);
    s.set_pane(PanePlace::Hidden);
    let loaded = Session::from_json(&s.to_json().expect("serializes")).expect("loads");
    assert_eq!(loaded.pane(), PanePlace::Hidden);
    assert_eq!(loaded.last_pane(), PanePlace::Under);
}

#[test]
fn a_file_without_last_pane_reads_beside() {
    // Old files have no `last_pane` field.
    let mut s = Session::new();
    s.set_pane(PanePlace::Under);
    s.set_pane(PanePlace::Hidden);
    let mut v = saved(&s);
    v["plots"][0]
        .as_object_mut()
        .expect("object")
        .remove("last_pane");
    let loaded = load(&v).expect("loads");
    assert_eq!(loaded.pane(), PanePlace::Hidden);
    assert_eq!(loaded.last_pane(), PanePlace::Beside);
}

#[test]
fn the_plot_reloads() {
    let s = plotted();
    let loaded = Session::from_json(&s.to_json().expect("serializes")).expect("loads");
    assert_eq!(loaded, s);
    assert_eq!(loaded.curves(), s.curves());
    assert_eq!(*loaded.plot_view(), zoomed());
    assert_eq!(loaded.pane(), PanePlace::Beside);
    assert!(!loaded.can_undo());
}

#[test]
fn a_file_without_plots_loads_the_default_plot() {
    let mut v = saved(&plotted());
    v.as_object_mut().expect("object").remove("plots");
    let s = load(&v).expect("loads");
    assert!(s.curves().is_empty());
    assert_eq!(*s.plot_view(), PlotView::default());
    assert_eq!(s.pane(), PanePlace::Hidden);
    assert_eq!(s.last_pane(), PanePlace::Beside);
}

#[test]
fn only_the_first_plot_is_read() {
    // A session holds one plot; the file keeps the plots as an array.
    let mut v = saved(&plotted());
    let mut second = v["plots"][0].clone();
    second["curves"] = json!([{ "expr": "x^5" }]);
    v["plots"].as_array_mut().expect("array").push(second);
    let s = load(&v).expect("loads");
    assert_eq!(s.curves().len(), 2);
}

#[test]
fn a_source_id_counts_toward_the_next_id() {
    // A curve's source may be an entry deleted before the save; its id is never reissued.
    let mut v = saved(&plotted());
    v["plots"][0]["curves"][0]["source"] = json!(40);
    let mut s = load(&v).expect("loads");
    let id = s.append(typed("x"), None, Provenance::Authored);
    assert!(id > EntryId(40), "{id:?}");
}

#[test]
fn a_curve_source_above_the_id_bound_is_refused() {
    let mut v = saved(&plotted());
    v["plots"][0]["curves"][0]["source"] = json!(u64::MAX);
    assert!(load(&v).is_err());
}

// ---- PlotView::is_usable ----

fn view(x: (f64, f64), y: (f64, f64)) -> PlotView {
    PlotView {
        x,
        y,
        ..PlotView::default()
    }
}

#[test]
fn ordinary_views_are_usable() {
    assert!(PlotView::default().is_usable());
    assert!(zoomed().is_usable());
    assert!(view((-1e-6, 1e-6), (-5.0, 5.0)).is_usable());
    assert!(view((1e9, 1e9 + 1.0), (-1e300, 1e300)).is_usable());
}

#[test]
fn an_empty_or_reversed_range_is_not_usable() {
    assert!(!view((1.0, 1.0), (-5.0, 5.0)).is_usable());
    assert!(!view((-5.0, 5.0), (2.0, -2.0)).is_usable());
}

#[test]
fn a_non_finite_range_or_span_is_not_usable() {
    assert!(!view((f64::NAN, 5.0), (-5.0, 5.0)).is_usable());
    assert!(!view((-5.0, f64::INFINITY), (-5.0, 5.0)).is_usable());
    assert!(!view((-5.0, 5.0), (f64::NEG_INFINITY, 0.0)).is_usable());
    // Both bounds finite, but the span overflows.
    assert!(!view((-1e308, 1e308), (-5.0, 5.0)).is_usable());
}

#[test]
fn a_span_below_one_e_minus_12_is_not_usable_however_small_the_bounds() {
    // The relative rule alone would accept a span of 5e-13 around 0 (5e-13 >= 1e-12 * 5e-13).
    assert!(!view((0.0, 5e-13), (-5.0, 5.0)).is_usable());
    assert!(!view((-5.0, 5.0), (1e-300, 2e-300)).is_usable());
    // The bound itself is usable.
    assert!(view((0.0, 1e-12), (-5.0, 5.0)).is_usable());
}

#[test]
fn a_span_below_float_spacing_is_not_usable() {
    assert!(!view((1e16, 1e16 + 2.0), (-5.0, 5.0)).is_usable());
    assert!(!view((-5.0, 5.0), (-1e20, -1e20 + 1e7)).is_usable());
}

#[test]
fn a_malformed_plot_is_refused() {
    let mut v = saved(&plotted());
    v["plots"][0]["curves"][0]["expr"] = json!("x^^2");
    assert!(matches!(load(&v), Err(FileError::Plot(_))));
    let mut v = saved(&plotted());
    v["plots"][0]["pane"] = json!("sideways");
    assert!(matches!(load(&v), Err(FileError::Plot(_))));
    let mut v = saved(&plotted());
    v["plots"] = json!({ "curves": [] });
    assert!(matches!(load(&v), Err(FileError::Plot(_))));
}

#[test]
fn a_curve_without_source_range_or_count_omits_them() {
    let mut s = Session::new();
    s.add_curve(Curve {
        expr: add(vec![sym("x"), int(1)]),
        source: None,
        range: None,
        discrete: None,
        domain: Vec::new(),
    });
    assert_eq!(
        saved(&s)["plots"][0]["curves"],
        json!([{ "expr": "x + 1" }])
    );
}

#[test]
fn the_golden_plot_file_loads_and_saves_byte_for_byte() {
    let loaded = Session::from_json(PLOT_FILE).expect("the fixture loads");
    assert_eq!(loaded, plotted());
    assert_eq!(loaded.curves(), plotted().curves());
    let expected = PLOT_FILE.replace(
        "\"app_version\": \"0.0.0\"",
        &format!("\"app_version\": \"{}\"", env!("CARGO_PKG_VERSION")),
    );
    assert_eq!(
        plotted().to_json().expect("serializes").trim_end(),
        expected.trim_end()
    );
}

#[test]
fn unknown_fields_in_the_plot_are_ignored() {
    let mut v = saved(&plotted());
    v["plots"][0]["title"] = json!("parabola");
    v["plots"][0]["curves"][0]["colour"] = json!("red");
    v["plots"][0]["view"]["ticks"] = json!(4);
    let s = load(&v).expect("loads");
    assert_eq!(s.curves(), plotted().curves());
}

// ---- Discrete curves and adding several curves at once ----

fn discrete_curve(count: Option<u32>) -> Curve {
    Curve {
        expr: typed("[cos(x deg), sin(x deg)]"),
        source: None,
        range: Some((typed("0"), typed("360"))),
        discrete: count,
        domain: Vec::new(),
    }
}

#[test]
fn a_discrete_count_is_written_only_when_set_and_reloads() {
    let mut s = Session::new();
    s.add_curve(discrete_curve(Some(13)));
    s.add_curve(discrete_curve(None));
    let curves = saved(&s)["plots"][0]["curves"].clone();
    assert_eq!(curves[0]["discrete"], json!(13));
    assert!(curves[1].get("discrete").is_none(), "{curves}");
    let loaded = load(&saved(&s)).expect("loads");
    assert_eq!(loaded.curves()[0].discrete, Some(13));
    assert_eq!(loaded.curves()[1].discrete, None);
    assert_eq!(loaded.curves(), s.curves());
}

#[test]
fn a_discrete_count_takes_part_in_curve_equality() {
    assert_ne!(discrete_curve(Some(13)), discrete_curve(Some(14)));
    assert_ne!(discrete_curve(Some(13)), discrete_curve(None));
}

#[test]
fn a_discrete_count_outside_2_to_10000_is_refused() {
    for bad in [
        json!(0),
        json!(1),
        json!(10001),
        json!(-3),
        json!("13"),
        json!(2.5),
    ] {
        let mut v = saved(&plotted());
        v["plots"][0]["curves"][1]["discrete"] = bad.clone();
        assert!(matches!(load(&v), Err(FileError::Plot(_))), "{bad}");
    }
    for good in [json!(2), json!(10000)] {
        let mut v = saved(&plotted());
        v["plots"][0]["curves"][1]["discrete"] = good.clone();
        assert!(load(&v).is_ok(), "{good}");
    }
}

#[test]
fn add_curves_adds_in_order_as_one_undo_step() {
    let mut s = Session::new();
    s.add_curve(curve("x", None));
    s.add_curves(vec![
        curve("x^2", None),
        curve("x^3", None),
        discrete_curve(Some(5)),
    ]);
    assert_eq!(s.curves().len(), 4);
    assert_eq!(s.curves()[1], curve("x^2", None));
    assert_eq!(s.curves()[3].discrete, Some(5));
    assert!(s.undo());
    assert_eq!(s.curves().len(), 1, "one undo removes all three");
    assert!(s.undo());
    assert!(s.curves().is_empty());
    assert!(s.redo());
    assert!(s.redo());
    assert_eq!(s.curves().len(), 4);
}

#[test]
fn adding_no_curves_records_nothing() {
    let mut s = Session::new();
    s.add_curves(Vec::new());
    assert!(!s.can_undo());
}

#[test]
fn a_domain_is_written_only_when_set_and_reloads() {
    let mut s = Session::new();
    s.add_curve(Curve {
        domain: vec![typed("x > 0"), typed("x <= 3/2")],
        ..curve("x^2", None)
    });
    s.add_curve(curve("x^2", None));
    let curves = saved(&s)["plots"][0]["curves"].clone();
    assert_eq!(curves[0]["domain"], json!(["x > 0", "x <= 3/2"]));
    assert_eq!(curves[1].get("domain"), None);
    let loaded = load(&saved(&s)).expect("loads");
    assert_eq!(loaded.curves(), s.curves());
}
