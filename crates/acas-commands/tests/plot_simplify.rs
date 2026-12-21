//! Simplify before plotting: `P` sends a Simplify job on the expanded expression and the reply
//! becomes the curve, when that expression cannot be plotted as written and, with
//! `Preferences::simplify_first` on, for every expression.

use acas_commands::{Action, AppState, CommandId, Effect, JobId, Mode, Registry, update};
use acas_engine::{EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, parse_canonical};
use acas_session::{AngleUnit, PanePlace, Provenance};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// `texts` authored as #1, #2, …, the last one highlighted, with simplify-first on.
fn simplifying(texts: &[&str]) -> AppState {
    let mut state = authored(texts);
    state.prefs.simplify_first = true;
    state
}

/// `texts` authored as #1, #2, …, the last one highlighted, with the default preferences.
fn authored(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

fn done(state: &mut AppState, job: JobId, response: EngineResponse) -> Vec<Effect> {
    update(
        state,
        &Registry::builtin(),
        Action::EngineDone(job, response),
    )
}

fn job(effects: Vec<Effect>) -> (JobId, EngineRequest) {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(job, request)]) => (job, request),
        other => panic!("expected one engine job: {other:?}"),
    }
}

fn result(text: &str) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![parse_canonical(text).expect("canonical")],
        note: None,
        warning: None,
    })
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

#[test]
fn it_is_off_by_default() {
    assert!(!AppState::new().prefs.simplify_first);
}

#[test]
fn p_sends_a_simplify_job_on_the_expanded_expression() {
    let mut state = simplifying(&["a := 3", "a*x + a*x"]);
    let (_, request) = job(run(&mut state, "plot.add"));
    match request.op {
        EngineOp::Simplify { expr, .. } => assert_eq!(expr, typed("3*x + 3*x")),
        other => panic!("{other:?}"),
    }
    assert!(
        state.session.curves().is_empty(),
        "plotted before the reply"
    );
    assert_eq!(state.mode, Mode::Home);
    assert!(state.busy());
}

#[test]
fn the_reply_becomes_the_curve() {
    let mut state = simplifying(&["x + x"]);
    let source = state.highlight;
    let (id, _) = job(run(&mut state, "plot.add"));
    let effects = done(&mut state, id, result("2*x"));
    assert!(effects.is_empty(), "{effects:?}");
    assert!(!state.busy());
    let curves = state.session.curves();
    assert_eq!(curves.len(), 1);
    assert_eq!(curves[0].expr, typed("2*x"));
    assert_eq!(curves[0].source, source);
    assert_eq!(state.session.pane(), PanePlace::Beside);
    assert_eq!(state.mode, Mode::Plot);
    // Nothing is appended to the entries.
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn a_simplified_two_vector_then_asks_for_its_range() {
    let mut state = simplifying(&["[cos(t), sin(t)]"]);
    let (id, _) = job(run(&mut state, "plot.add"));
    done(&mut state, id, result("[cos(t), sin(t)]"));
    assert_eq!(state.mode, Mode::Form);
    assert!(state.session.curves().is_empty());
    run(&mut state, "form.submit");
    assert_eq!(state.session.curves().len(), 1);
    assert_eq!(state.mode, Mode::Plot);
}

#[test]
fn an_engine_error_is_reported_and_nothing_is_plotted() {
    let mut state = simplifying(&["x + x"]);
    let (id, _) = job(run(&mut state, "plot.add"));
    done(&mut state, id, Err(EngineError::Math("too hard".into())));
    assert!(state.session.curves().is_empty());
    assert!(status(&state).starts_with("Plot: "), "{}", status(&state));
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn it_is_refused_while_a_job_runs() {
    let mut state = simplifying(&["x + x"]);
    let _ = job(run(&mut state, "plot.add"));
    assert!(run(&mut state, "plot.add").is_empty());
    assert_eq!(status(&state), "computing… (Esc cancels)");
}

// ---------------------------------------------------------------- a form opened meanwhile

fn field_texts(state: &AppState) -> Vec<String> {
    let form = state.form.as_ref().expect("a form is open");
    form.fields.iter().map(|f| f.text.clone()).collect()
}

fn field_names(state: &AppState) -> Vec<String> {
    let form = state.form.as_ref().expect("a form is open");
    form.fields.iter().map(|f| f.name.clone()).collect()
}

#[test]
fn a_parametric_answer_waits_for_a_form_opened_while_the_job_ran() {
    let mut state = simplifying(&["[cos(t), sin(t)]"]);
    let (id, _) = job(run(&mut state, "plot.add"));
    // The user opens the Declare function form and types into it while the job runs.
    run(&mut state, "declare.function");
    assert_eq!(state.mode, Mode::Form);
    update(
        &mut state,
        &Registry::builtin(),
        Action::FormEdit(0, "f(x) := x + 1".to_string()),
    );
    let declare = field_texts(&state);
    assert!(declare.iter().any(|text| text == "f(x) := x + 1"));
    done(&mut state, id, result("[cos(t), sin(t)]"));
    // The Declare form and its text are intact.
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(field_texts(&state), declare);
    assert_eq!(
        status(&state),
        "Plot: the range form opens when this form closes"
    );
    assert!(state.session.curves().is_empty());
    // Closing it opens the range form.
    run(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(field_names(&state), ["min", "max", "points"]);
    run(&mut state, "form.submit");
    assert_eq!(state.session.curves().len(), 1);
    assert_eq!(state.mode, Mode::Plot);
}

// ---------------------------------------------------------------- what cannot be plotted as written

/// `check` on a session holding `text`, with the preference off and then on.
fn with_either_preference(text: &str, check: impl Fn(AppState)) {
    check(authored(&[text]));
    check(simplifying(&[text]));
}

#[test]
fn it_is_simplified_and_the_reply_becomes_the_curve() {
    with_either_preference("diff(x^2, x)", |mut state| {
        let (id, request) = job(run(&mut state, "plot.add"));
        match request.op {
            EngineOp::Simplify { expr, .. } => assert_eq!(expr, typed("diff(x^2, x)")),
            other => panic!("{other:?}"),
        }
        assert!(state.message.is_none(), "{}", status(&state));
        done(&mut state, id, result("2*x"));
        assert_eq!(state.session.curves().len(), 1);
        assert_eq!(state.session.curves()[0].expr, typed("2*x"));
        assert_eq!(state.mode, Mode::Plot);
        assert_eq!(state.session.entries().len(), 1);
    });
}

#[test]
fn a_reply_that_is_a_list_of_points_is_plotted() {
    with_either_preference("diff([[x, 2*x], [3*x, 4*x]], x)", |mut state| {
        let (id, _) = job(run(&mut state, "plot.add"));
        done(&mut state, id, result("[[1, 2], [3, 4]]"));
        assert_eq!(state.session.curves().len(), 1);
        assert_eq!(state.session.curves()[0].expr, typed("[[1, 2], [3, 4]]"));
        assert_eq!(state.mode, Mode::Plot);
    });
}

#[test]
fn a_parametric_reply_opens_the_range_form() {
    with_either_preference("diff([sin(t), cos(t)], t)", |mut state| {
        let (id, _) = job(run(&mut state, "plot.add"));
        done(&mut state, id, result("[cos(t), -sin(t)]"));
        assert_eq!(state.mode, Mode::Form);
        assert_eq!(field_names(&state), ["min", "max", "points"]);
    });
}

#[test]
fn a_reply_that_cannot_be_plotted_gives_its_own_error() {
    with_either_preference("diff(erf(x), x, 0)", |mut state| {
        let (id, _) = job(run(&mut state, "plot.add"));
        done(&mut state, id, result("erf(x)"));
        assert_eq!(status(&state), "Plot: cannot plot erf");
        assert!(state.session.curves().is_empty());
        assert_eq!(state.session.pane(), PanePlace::Hidden);
        assert_eq!(state.mode, Mode::Home);
    });
}

#[test]
fn while_a_job_runs_it_is_refused_but_a_plain_curve_is_not() {
    let mut state = authored(&["x^2", "diff(x^2, x)"]);
    let _ = job(run(&mut state, "plot.add"));
    assert!(run(&mut state, "plot.add").is_empty());
    assert_eq!(status(&state), "computing… (Esc cancels)");
    state.highlight = Some(state.session.entries()[0].id);
    run(&mut state, "plot.add");
    assert_eq!(state.session.curves().len(), 1);
}

#[test]
fn what_plots_as_written_sends_no_job_when_the_preference_is_off() {
    let mut state = authored(&["x^2"]);
    assert!(run(&mut state, "plot.add").is_empty());
    assert_eq!(state.session.curves().len(), 1);
    assert!(!state.busy());
}

#[test]
fn the_curve_of_a_reply_is_read_in_degrees() {
    let mut state = authored(&["sum(sin(k*x), k, 1, 3)"]);
    let mut settings = state.session.settings().clone();
    settings.angle_unit = AngleUnit::Degree;
    state.session.set_settings(settings);
    let (id, _) = job(run(&mut state, "plot.add"));
    done(&mut state, id, result("sin(x) + sin(2*x) + sin(3*x)"));
    run(&mut state, "plot.trace");
    let [x, y] = state.plot.cross;
    let degrees: f64 = (1..=3).map(|k| (f64::from(k) * x).to_radians().sin()).sum();
    assert!((y - degrees).abs() < 1e-9, "y = {y} at x = {x}");
}
