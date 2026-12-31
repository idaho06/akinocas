//! `update()` for the commands the engine runs: one entry per solution. The runtime is
//! simulated: a test takes the `RunEngine` effect and answers with `EngineDone`.

use std::collections::BTreeMap;

use acas_commands::{
    Action, AppState, CommandId, DEFAULT_TIME_LIMIT_MS, Effect, JobId, Mode, Registry, Setting,
    update,
};
use acas_engine::{
    AngleUnit, Assumption, Domain, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, EnvDef, EvalSettings, FactorAmount, SimplifyOptions,
};
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, parse_canonical};
use acas_session::{ArgValue, Provenance, SessionSettings};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// A state with `texts` authored as #1, #2, …, the last one highlighted.
fn with_entries(texts: &[&str]) -> AppState {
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

/// Runs the command `id`. A math command opens its form, which is submitted at
/// once with its defaults, as `X Enter` would: the effects are the submit's.
fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form && !id.starts_with("form.") {
        return update(
            state,
            &Registry::builtin(),
            Action::Run(CommandId::new("form.submit")),
        );
    }
    effects
}

fn done(state: &mut AppState, job: JobId, response: EngineResponse) -> Vec<Effect> {
    update(
        state,
        &Registry::builtin(),
        Action::EngineDone(job, response),
    )
}

/// The one engine job in `effects`.
fn job(effects: Vec<Effect>) -> (JobId, EngineRequest) {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(job, request)]) => (job, request),
        other => panic!("expected one engine job: {other:?}"),
    }
}

/// `command` run on the highlighted entry: its job and request.
fn start(state: &mut AppState, command: &str) -> (JobId, EngineRequest) {
    job(run(state, command))
}

fn results(texts: &[&str]) -> EngineResponse {
    Ok(EngineOutput {
        results: texts
            .iter()
            .map(|t| parse_canonical(t).unwrap_or_else(|e| panic!("{t}: {e:?}")))
            .collect(),
        note: None,
        warning: None,
    })
}

fn with_note(texts: &[&str], note: &str) -> EngineResponse {
    let mut response = results(texts);
    if let Ok(output) = &mut response {
        output.note = Some(note.to_string().into());
    }
    response
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn names(vars: &[&str]) -> Vec<Name> {
    vars.iter().map(|v| Name::new(*v)).collect()
}

fn text(s: &str) -> ArgValue {
    ArgValue::Text(s.to_string())
}

fn args(pairs: &[(&str, ArgValue)]) -> BTreeMap<String, ArgValue> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

/// The provenance arguments of the entry a command appends after `response`.
fn recorded_args(texts: &[&str], command: &str, response: &[&str]) -> BTreeMap<String, ArgValue> {
    let mut state = with_entries(texts);
    let (id, _) = start(&mut state, command);
    done(&mut state, id, results(response));
    match &state.session.entries().last().expect("an entry").provenance {
        Provenance::Command { args, .. } => args.clone(),
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------- requests

#[test]
fn simplify_sends_the_highlighted_entry_with_its_default_options() {
    let mut state = with_entries(&["x + x"]);
    let (_, request) = start(&mut state, "algebra.simplify");
    assert_eq!(
        request.op,
        EngineOp::Simplify {
            expr: typed("x + x"),
            options: SimplifyOptions::default()
        }
    );
    assert_eq!(request.time_limit_ms, DEFAULT_TIME_LIMIT_MS);
    assert_eq!(DEFAULT_TIME_LIMIT_MS, 30_000);
    assert_eq!(request.settings, EvalSettings::default());
    assert!(request.env.defs.is_empty());
    assert_eq!(state.session.entries().len(), 1, "nothing appended yet");
}

#[test]
fn expand_factor_approximate_and_check_use_their_defaults() {
    // One state per command: a second job is refused while one runs.
    let fresh = || with_entries(&["(x + 1)^2"]);
    let expr = typed("(x + 1)^2");
    assert_eq!(
        start(&mut fresh(), "algebra.expand").1.op,
        EngineOp::Expand {
            expr: expr.clone(),
            vars: vec![]
        }
    );
    assert_eq!(
        start(&mut fresh(), "algebra.factor").1.op,
        EngineOp::Factor {
            expr: expr.clone(),
            amount: FactorAmount::Rational,
            vars: vec![]
        }
    );
    assert_eq!(
        start(&mut fresh(), "algebra.approximate").1.op,
        EngineOp::Approximate { expr, digits: 6 }
    );
    let mut state = with_entries(&["x = 1"]);
    assert_eq!(
        start(&mut state, "algebra.check").1.op,
        EngineOp::Check(typed("x = 1"))
    );
}

#[test]
fn solve_solves_for_the_preferred_variable() {
    for (entry, vars) in [
        ("x^2 = 4", &["x"][..]),
        ("a*x + b = 0", &["x"]),
        ("b*t + c = 0", &["b"]),
        ("2 = 2", &[]),
    ] {
        let mut state = with_entries(&[entry]);
        assert_eq!(
            start(&mut state, "algebra.solve").1.op,
            EngineOp::Solve {
                expr: typed(entry),
                vars: names(vars)
            },
            "{entry}"
        );
    }
}

#[test]
fn a_system_is_solved_for_all_its_variables() {
    let mut state = with_entries(&["[x + y = 3, x - y = 1]"]);
    assert_eq!(
        start(&mut state, "algebra.solve").1.op,
        EngineOp::Solve {
            expr: typed("[x + y = 3, x - y = 1]"),
            vars: vec![]
        }
    );
}

#[test]
fn a_vector_or_matrix_equation_is_solved_for_all_its_variables() {
    for entry in [
        "[[2, 1], [1, 1]] . [x, y] = [3, 2]",
        "a*[1, 0] + b*[0, 1] = [2, 3]",
        "[[x + 1, 2], [3, y]] = [[4, 2], [3, 5]]",
        // Neither side is a literal vector.
        "[[2, 1], [1, 1]] . [x, y] = 2*[x, y]",
        "[[2, 1], [1, 1]] . [x, y] - [3, 2] = 0*[x, y]",
    ] {
        let mut state = with_entries(&[entry]);
        assert_eq!(
            start(&mut state, "algebra.solve").1.op,
            EngineOp::Solve {
                expr: typed(entry),
                vars: vec![]
            },
            "{entry}"
        );
    }
}

#[test]
fn a_scalar_equation_built_from_vectors_is_solved_for_the_preferred_variable() {
    for (entry, var) in [
        ("det([[k, 1], [1, 1]]) = 0", "k"),
        ("[1, 2] . [x, y] = 3", "x"),
        ("[x, y] . [[1, 0], [0, 1]] . [x, y] = 1", "x"),
    ] {
        let mut state = with_entries(&[entry]);
        assert_eq!(
            start(&mut state, "algebra.solve").1.op,
            EngineOp::Solve {
                expr: typed(entry),
                vars: names(&[var])
            },
            "{entry}"
        );
    }
}

#[test]
fn the_session_s_definitions_go_with_the_request() {
    let mut state = with_entries(&["a := 2", "a*x"]);
    let (_, request) = start(&mut state, "algebra.simplify");
    assert_eq!(
        request.env.defs,
        [EnvDef {
            target: sym("a"),
            value: int(2)
        }]
    );
}

#[test]
fn the_session_s_settings_go_with_the_request() {
    let mut state = with_entries(&["x"]);
    state.session.set_settings(SessionSettings {
        domain: acas_session::Domain::Complex,
        angle_unit: acas_session::AngleUnit::Degree,
        assumptions: vec!["x > 0".into()],
        ..SessionSettings::default()
    });
    let (_, request) = start(&mut state, "algebra.simplify");
    assert_eq!(
        request.settings,
        EvalSettings {
            domain: Domain::Complex,
            angle_unit: AngleUnit::Degree,
            assumptions: vec![Assumption::parse("x > 0").expect("parses")],
            ..Default::default()
        }
    );
}

#[test]
fn an_assumption_that_does_not_parse_runs_nothing() {
    let mut state = with_entries(&["x"]);
    state.session.set_settings(SessionSettings {
        assumptions: vec!["x >".into()],
        ..SessionSettings::default()
    });
    assert!(run(&mut state, "algebra.simplify").is_empty());
    let error = Assumption::parse("x >").expect_err("refused");
    assert_eq!(status(&state), format!("Simplify(#1): {error}"));
}

#[test]
fn every_job_has_its_own_id() {
    let mut state = with_entries(&["x"]);
    let (a, _) = start(&mut state, "algebra.simplify");
    done(&mut state, a, results(&["x"]));
    let (b, _) = start(&mut state, "algebra.simplify");
    assert_ne!(a, b);
}

// ---------------------------------------------------------------- results

#[test]
fn a_result_is_appended_with_its_provenance_and_highlighted() {
    let mut state = with_entries(&["x + x"]);
    let source = state.session.entries()[0].id;
    let (id, _) = start(&mut state, "algebra.simplify");
    assert!(done(&mut state, id, results(&["2*x"])).is_empty());
    assert_eq!(state.session.entries().len(), 2);
    let entry = &state.session.entries()[1];
    assert_eq!(entry.expr(), Some(&parse_canonical("2*x").expect("parses")));
    assert_eq!(entry.input, None);
    assert_eq!(
        entry.provenance,
        Provenance::Command {
            command: "algebra.simplify".into(),
            inputs: vec![source],
            selection: None,
            args: args(&[
                ("branch", text("Principal")),
                ("log", text("Auto")),
                ("trig", text("Auto")),
            ]),
            settings: SessionSettings::default(),
        }
    );
    assert_eq!(state.highlight, Some(entry.id));
    assert_eq!(status(&state), "Simplify(#1)");
}

#[test]
fn a_result_records_the_settings_its_job_ran_with() {
    let mut state = with_entries(&["x^2 = 4"]);
    let (id, _) = start(&mut state, "algebra.solve");
    // The domain changes while the job runs.
    update(
        &mut state,
        &Registry::builtin(),
        Action::SetSetting(Setting::Domain(acas_session::Domain::Complex)),
    );
    assert_eq!(
        state.session.settings().domain,
        acas_session::Domain::Complex
    );
    done(&mut state, id, results(&["x = 2", "x = -2"]));
    assert_eq!(state.session.entries().len(), 3);
    for entry in &state.session.entries()[1..] {
        let Provenance::Command { settings, .. } = &entry.provenance else {
            panic!("a command entry: {:?}", entry.provenance);
        };
        assert_eq!(settings.domain, acas_session::Domain::Real, "{entry:?}");
    }
}

#[test]
fn every_command_records_its_arguments() {
    // Choices as their label, digits as Int, variables joined by `,`.
    assert_eq!(
        recorded_args(&["(x + 1)^2"], "algebra.expand", &["x^2 + 2*x + 1"]),
        args(&[("vars", text(""))])
    );
    assert_eq!(
        recorded_args(&["x^2 - 1"], "algebra.factor", &["(x + 1)*(x - 1)"]),
        args(&[("amount", text("Rational")), ("vars", text(""))])
    );
    assert_eq!(
        recorded_args(&["1/3"], "algebra.approximate", &["0.333333"]),
        args(&[("digits", ArgValue::Int(6))])
    );
    assert_eq!(
        recorded_args(&["a*x + b = 0"], "algebra.solve", &["x = -b/a"]),
        args(&[("vars", text("x"))])
    );
    assert_eq!(
        recorded_args(&["1 = 1"], "algebra.check", &["true"]),
        args(&[])
    );
}

#[test]
fn general_solve_without_limits_takes_the_preferred_variable() {
    for (entry, var) in [("sin(x) = 1/2", "x"), ("sin(t) = 0", "t")] {
        let mut state = with_entries(&[entry]);
        assert_eq!(
            start(&mut state, "algebra.solve_general").1.op,
            EngineOp::SolveGeneral {
                expr: typed(entry),
                var: Some(Name::new(var)),
                interval: None,
            },
            "{entry}"
        );
    }
}

#[test]
fn general_solve_appends_its_families_and_shows_the_warning() {
    let mut state = with_entries(&["sin(x) = 1/2"]);
    let (id, _) = start(&mut state, "algebra.solve_general");
    done(
        &mut state,
        id,
        results(&["x = 2*pi*@n1 + pi/6", "x = 2*pi*@n1 + 5*pi/6"]),
    );
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(status(&state), "General solve(#1)");

    let (id, _) = start(&mut state, "algebra.solve_general");
    let mut response = results(&["x = pi/6"]);
    if let Ok(output) = &mut response {
        output.warning = Some("only the principal solutions".to_string().into());
    }
    done(&mut state, id, response);
    let line = state.status_line(&Registry::builtin());
    assert_eq!(line.text, "only the principal solutions");
    assert!(line.warning);
}

#[test]
fn general_solve_sends_the_limits_of_its_form() {
    let mut state = with_entries(&["sin(x) = 0"]);
    let registry = Registry::builtin();
    update(
        &mut state,
        &registry,
        Action::Run(CommandId::new("algebra.solve_general")),
    );
    for (field, text) in [(2, "0"), (3, "2 pi")] {
        update(
            &mut state,
            &registry,
            Action::FormEdit(field, text.to_string()),
        );
    }
    let (_, request) = job(run(&mut state, "form.submit"));
    assert_eq!(
        request.op,
        EngineOp::SolveGeneral {
            expr: typed("sin(x) = 0"),
            var: Some(Name::new("x")),
            interval: Some((int(0), typed("2 pi"))),
        }
    );
}

#[test]
fn solve_appends_one_entry_per_root_and_highlights_the_last() {
    let mut state = with_entries(&["x^2 = 4"]);
    let (id, _) = start(&mut state, "algebra.solve");
    done(&mut state, id, results(&["x = 2", "x = -2"]));
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(state.highlighted_position(), Some(3));
    assert_eq!(status(&state), "Solve(#1)");
}

#[test]
fn a_note_without_results_goes_to_the_status_line() {
    let mut state = with_entries(&["x^2 = -1"]);
    let highlight = state.highlight;
    let (id, _) = start(&mut state, "algebra.solve");
    done(&mut state, id, with_note(&[], "No solutions found"));
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.highlight, highlight);
    assert_eq!(status(&state), "No solutions found");
}

#[test]
fn a_note_with_a_result_goes_to_the_status_line_too() {
    let mut state = with_entries(&["x + y = 1"]);
    let (id, _) = start(&mut state, "algebra.check");
    done(&mut state, id, with_note(&["x + y = 1"], "depends on x, y"));
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(status(&state), "depends on x, y");
}

#[test]
fn an_engine_error_names_the_command_and_its_input() {
    let mut state = with_entries(&["9^9^9"]);
    let (id, _) = start(&mut state, "algebra.simplify");
    done(&mut state, id, Err(EngineError::Timeout));
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), "Simplify(#1): time limit exceeded");
}

#[test]
fn an_error_after_the_input_was_deleted_reads_a_question_mark() {
    let mut state = with_entries(&["x", "y"]);
    run(&mut state, "nav.first");
    let (id, _) = start(&mut state, "algebra.simplify");
    run(&mut state, "entry.delete");
    done(&mut state, id, Err(EngineError::Timeout));
    assert_eq!(status(&state), "Simplify(#?): time limit exceeded");
}

#[test]
fn a_job_that_is_not_pending_is_ignored() {
    let mut state = with_entries(&["x + x"]);
    let (id, _) = start(&mut state, "algebra.simplify");
    assert!(done(&mut state, JobId(id.0 + 1000), results(&["2*x"])).is_empty());
    assert_eq!(state.session.entries().len(), 1);
    done(&mut state, id, results(&["2*x"]));
    done(&mut state, id, results(&["2*x"]));
    assert_eq!(state.session.entries().len(), 2, "a job is done only once");
}

#[test]
fn a_second_engine_command_is_refused_while_a_job_runs() {
    // A newer job never replaces the pending one; the command is refused.
    let mut state = with_entries(&["x + x"]);
    let (first, _) = start(&mut state, "algebra.simplify");
    assert!(
        run(&mut state, "algebra.expand").is_empty(),
        "no second job"
    );
    assert_eq!(status(&state), "computing… (Esc cancels)");
    done(&mut state, first, results(&["2*x"]));
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(status(&state), "Simplify(#1)");
}

// ---------------------------------------------------------------- the author line

#[test]
fn ctrl_enter_accepts_and_simplifies() {
    let mut state = AppState::new();
    state.mode = acas_commands::Mode::Author;
    state.author = "x + x".into();
    let (id, request) = start(&mut state, "author.accept_simplify");
    assert_eq!(state.session.entries().len(), 1, "the typed entry first");
    assert_eq!(state.mode, acas_commands::Mode::Home);
    assert_eq!(request.op.expr(), &typed("x + x"));
    done(&mut state, id, results(&["2*x"]));
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(status(&state), "Simplify(#1)");
}

#[test]
fn a_trailing_equals_stores_the_expression_and_its_value() {
    let mut state = AppState::new();
    state.mode = acas_commands::Mode::Author;
    state.author = "38*42 =".into();
    let (id, request) = start(&mut state, "author.accept");
    assert_eq!(state.author, "");
    assert_eq!(state.mode, acas_commands::Mode::Home);
    assert!(state.session.entries().is_empty(), "stored when simplified");
    assert_eq!(request.op.expr(), &typed("38*42"));
    done(&mut state, id, results(&["1596"]));
    let entry = &state.session.entries()[0];
    assert_eq!(entry.expr(), Some(&eq(typed("38*42"), int(1596))));
    assert_eq!(entry.input.as_deref(), Some("38*42 ="));
    assert_eq!(entry.provenance, Provenance::Authored);
    assert_eq!(state.highlight, Some(entry.id));
    assert_eq!(status(&state), "typed");
}

#[test]
fn a_trailing_equals_that_fails_says_so() {
    let mut state = AppState::new();
    state.mode = acas_commands::Mode::Author;
    state.author = "9^9^9 =".into();
    let (id, _) = start(&mut state, "author.accept");
    done(&mut state, id, Err(EngineError::Timeout));
    assert!(state.session.entries().is_empty());
    assert_eq!(status(&state), "Simplify: time limit exceeded");
}

#[test]
fn a_trailing_equals_of_a_relation_is_not_stored() {
    let mut state = with_entries(&["q := (x = 1)"]);
    state.mode = acas_commands::Mode::Author;
    state.author = "q =".into();
    let (id, _) = start(&mut state, "author.accept");
    done(&mut state, id, results(&["x = 1"]));
    assert_eq!(state.session.entries().len(), 1);
    assert!(!state.busy());
    let text = status(&state);
    assert!(text.contains("a relation cannot be used here"), "{text}");
}

// ---------------------------------------------------------------- no answer, no engine

#[test]
fn an_answer_with_neither_results_nor_a_note_says_so() {
    let mut state = with_entries(&["x"]);
    let (id, _) = start(&mut state, "algebra.simplify");
    done(&mut state, id, results(&[]));
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), "Simplify(#1): the engine gave no result");
}

#[test]
fn without_an_engine_the_command_says_why() {
    let mut state = with_entries(&["x"]);
    let (id, _) = start(&mut state, "algebra.simplify");
    let effects = update(
        &mut state,
        &Registry::builtin(),
        Action::EngineUnavailable(id, "cannot start engine worker".into()),
    );
    assert!(effects.is_empty());
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(
        status(&state),
        "Simplify(#1): engine not available: cannot start engine worker"
    );
}

#[test]
fn without_an_engine_a_trailing_equals_says_why() {
    let mut state = AppState::new();
    state.mode = acas_commands::Mode::Author;
    state.author = "38*42 =".into();
    let (id, _) = start(&mut state, "author.accept");
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineUnavailable(id, "gone".into()),
    );
    assert_eq!(status(&state), "Simplify: engine not available: gone");
}

#[test]
fn engine_unavailable_for_another_job_is_ignored() {
    let mut state = with_entries(&["x"]);
    let (id, _) = start(&mut state, "algebra.simplify");
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineUnavailable(JobId(id.0 + 1000), "gone".into()),
    );
    assert_eq!(status(&state), "typed");
}
