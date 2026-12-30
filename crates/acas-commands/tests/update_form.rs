//! Forms: every
//! math command opens a form whose first field is the expression (`#n`), then one field per
//! argument with its default; `Tab`/`Shift+Tab` move, a choice letter picks and moves on, `Esc`
//! goes back to the mode the form was opened from, and `Enter` runs the command with the form's
//! values from any field.

use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, FormState, JobId, Mode, Registry,
    update,
};
use acas_engine::{Branch, EngineOp, EngineOutput, EngineRequest, EngineResponse, FactorAmount};
use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_expr::{Expr, Head, Path, parse_canonical};
use acas_session::{ArgValue, Provenance};

// ---------------------------------------------------------------- helpers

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

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

/// Types `text` into field `field` of the open form.
fn edit(state: &mut AppState, field: usize, text: &str) -> Vec<Effect> {
    update(
        state,
        &Registry::builtin(),
        Action::FormEdit(field, text.to_string()),
    )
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

fn form(state: &AppState) -> &FormState {
    state.form.as_ref().expect("a form is open")
}

/// The open form's field names.
fn names(state: &AppState) -> Vec<&str> {
    form(state).fields.iter().map(|f| f.name.as_str()).collect()
}

/// The open form's field texts.
fn texts(state: &AppState) -> Vec<&str> {
    form(state).fields.iter().map(|f| f.text.as_str()).collect()
}

/// The last entry's recorded arguments.
fn last_args(state: &AppState) -> std::collections::BTreeMap<String, ArgValue> {
    match &state.session.entries().last().expect("an entry").provenance {
        Provenance::Command { args, .. } => args.clone(),
        other => panic!("not a command entry: {other:?}"),
    }
}

// ---------------------------------------------------------------- opening

#[test]
fn a_math_command_opens_its_form_instead_of_running() {
    let mut state = with_entries(&["a+b", "x^2-1"]);
    let effects = run(&mut state, "algebra.simplify");
    assert!(effects.is_empty(), "nothing runs yet: {effects:?}");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(state.return_mode, Mode::Home);
    assert_eq!(form(&state).command, CommandId::new("algebra.simplify"));
    assert_eq!(state.session.entries().len(), 2, "nothing appended");
}

#[test]
fn the_first_field_is_the_expression_prefilled_with_the_highlighted_entry() {
    let mut state = with_entries(&["a+b", "x^2-1"]);
    run(&mut state, "algebra.simplify");
    let first = &form(&state).fields[0];
    assert_eq!(first.name, "expression");
    assert_eq!(first.label, "Expression");
    assert_eq!(first.kind, FieldKind::Target);
    assert_eq!(first.text, "#2");
    assert_eq!(first.error, None);
}

#[test]
fn simplify_s_fields_hold_their_defaults() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.simplify");
    assert_eq!(names(&state), ["expression", "trig", "log", "branch"]);
    assert_eq!(texts(&state), ["#1", "Auto", "Auto", "Principal"]);
    assert!(matches!(
        form(&state).fields[1].kind,
        FieldKind::Arg(ArgKind::Choice { .. })
    ));
}

#[test]
fn text_fields_hold_their_defaults_as_text() {
    let cases: &[(&str, &str, &[&str])] = &[
        ("a*x^2", "calculus.diff", &["#1", "x", "1"]),
        ("a*x^2", "calculus.integrate", &["#1", "x", "", ""]),
        ("1/k^2", "calculus.sum", &["#1", "k", "1", "n"]),
        ("sin x", "calculus.taylor", &["#1", "x", "0", "5"]),
        ("sin x", "calculus.limit", &["#1", "x", "0", "Both"]),
        ("2^(1/2)", "algebra.approximate", &["#1", "6"]),
        ("(a+b)^2", "algebra.expand", &["#1", ""]),
        ("x^2-x-1", "algebra.factor", &["#1", "Rational", ""]),
        // A Build command's Variables default to the preferred variable.
        ("y^2=4", "algebra.solve", &["#1", "y"]),
        ("sin y = 0", "algebra.solve_general", &["#1", "y", "", ""]),
    ];
    for (entry, id, expected) in cases {
        let mut state = with_entries(&[entry]);
        run(&mut state, id);
        assert_eq!(texts(&state), *expected, "{id} on {entry}");
    }
}

#[test]
fn focus_starts_on_the_first_option_field() {
    let mut state = with_entries(&["x^2-x-1"]);
    run(&mut state, "algebra.factor");
    assert_eq!(form(&state).focus, 1);
}

#[test]
fn focus_starts_on_the_expression_field_when_there_is_no_option() {
    let mut state = with_entries(&["[[1,2],[3,4]]"]);
    run(&mut state, "matrix.det");
    assert_eq!(names(&state), ["expression"]);
    assert_eq!(form(&state).focus, 0);
}

#[test]
fn in_select_the_variable_default_is_the_selected_part_s() {
    // The whole entry prefers y; the selected part `t` has only t.
    let mut state = with_entries(&["t + y^2"]);
    run(&mut state, "calculus.diff");
    assert_eq!(texts(&state)[1], "y");
    run(&mut state, "form.cancel");
    run(&mut state, "select.start");
    run(&mut state, "calculus.diff");
    assert_eq!(texts(&state)[1], "t");
}

#[test]
fn a_form_opened_from_select_keeps_the_selection_and_the_entry_number() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.factor");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(state.return_mode, Mode::Select);
    assert_eq!(state.selection, Some(Path::root().child(0)));
    assert_eq!(texts(&state)[0], "#1", "left as it is, it keeps the part");
}

#[test]
fn a_math_command_while_a_form_is_open_is_refused_and_keeps_the_form() {
    // A math command does not run in Form mode (only the form keys reach a form).
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.factor");
    run(&mut state, "algebra.simplify");
    assert_eq!(form(&state).command, CommandId::new("algebra.factor"));
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(state.return_mode, Mode::Select);
}

// ---------------------------------------------------------------- moving and editing

#[test]
fn tab_and_shift_tab_move_the_focus_and_wrap() {
    let mut state = with_entries(&["x"]);
    run(&mut state, "algebra.simplify");
    assert_eq!(form(&state).focus, 1);
    run(&mut state, "form.next");
    run(&mut state, "form.next");
    assert_eq!(form(&state).focus, 3);
    run(&mut state, "form.next");
    assert_eq!(
        form(&state).focus,
        0,
        "past the last field, back to the expression"
    );
    run(&mut state, "form.prev");
    assert_eq!(form(&state).focus, 3);
    run(&mut state, "form.prev");
    assert_eq!(form(&state).focus, 2);
}

#[test]
fn editing_a_text_field_sets_its_text() {
    let mut state = with_entries(&["2^(1/2)"]);
    run(&mut state, "algebra.approximate");
    edit(&mut state, 1, "12");
    assert_eq!(texts(&state), ["#1", "12"]);
    edit(&mut state, 0, "#7");
    assert_eq!(texts(&state)[0], "#7");
}

#[test]
fn a_choice_letter_picks_the_option_and_moves_to_the_next_field() {
    let mut state = with_entries(&["7x+21z-35y"]);
    run(&mut state, "algebra.factor");
    edit(&mut state, 1, "t");
    assert_eq!(texts(&state)[1], "Trivial");
    assert_eq!(form(&state).focus, 2);
}

#[test]
fn a_capital_choice_letter_picks_too() {
    let mut state = with_entries(&["x^2-2"]);
    run(&mut state, "algebra.factor");
    edit(&mut state, 1, "D");
    assert_eq!(texts(&state)[1], "raDical");
}

#[test]
fn a_letter_no_option_has_changes_nothing() {
    let mut state = with_entries(&["x^2-2"]);
    run(&mut state, "algebra.factor");
    edit(&mut state, 1, "z");
    assert_eq!(texts(&state)[1], "Rational");
    assert_eq!(form(&state).focus, 1);
}

#[test]
fn a_choice_letter_on_the_last_field_submits_with_the_picked_option() {
    // The letter both picks the option and submits, so the picked value is used.
    let mut state = with_entries(&["x"]);
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.prev");
    run(&mut state, "form.prev");
    assert_eq!(form(&state).focus, 3);
    let effects = edit(&mut state, 3, "r"); // Branch: Real
    assert_eq!(state.form, None, "the form is submitted and closed");
    let [Effect::RunEngine(_, request)] = effects.as_slice() else {
        panic!("one engine job: {effects:?}");
    };
    let EngineOp::Simplify { options, .. } = &request.op else {
        panic!("simplify: {request:?}");
    };
    assert_eq!(options.branch, Branch::Real);
}

// ---------------------------------------------------------------- cancelling

#[test]
fn esc_closes_the_form_and_goes_back_home() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.simplify");
    let effects = run(&mut state, "form.cancel");
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Home);
    assert!(state.form.is_none());
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn esc_goes_back_to_select_with_the_selection_kept() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    run(&mut state, "select.next");
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(state.selection, Some(Path::root().child(1)));
    assert!(state.form.is_none());
}

// ---------------------------------------------------------------- submitting

#[test]
fn enter_alone_runs_the_command_with_its_defaults() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.simplify");
    let (id, request) = job(run(&mut state, "form.submit"));
    assert!(matches!(request.op, EngineOp::Simplify { .. }));
    assert_eq!(state.mode, Mode::Home);
    assert!(state.form.is_none());
    done(&mut state, id, results(&["x^2-1"]));
    let args = last_args(&state);
    assert_eq!(args.get("trig"), Some(&ArgValue::Text("Auto".into())));
    assert_eq!(
        args.get("branch"),
        Some(&ArgValue::Text("Principal".into()))
    );
}

#[test]
fn enter_runs_from_any_field() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.next");
    job(run(&mut state, "form.submit"));
}

#[test]
fn f_t_enter_is_factor_trivial() {
    let mut state = with_entries(&["7x+21z-35y"]);
    run(&mut state, "algebra.factor");
    edit(&mut state, 1, "t");
    let (id, request) = job(run(&mut state, "form.submit"));
    match request.op {
        EngineOp::Factor { amount, .. } => assert_eq!(amount, FactorAmount::Trivial),
        other => panic!("not a Factor: {other:?}"),
    }
    done(&mut state, id, results(&["7*(x+3*z-5*y)"]));
    assert_eq!(
        last_args(&state).get("amount"),
        Some(&ArgValue::Text("Trivial".into()))
    );
}

#[test]
fn an_edited_integer_field_is_sent_and_recorded() {
    let mut state = with_entries(&["2^(1/2)"]);
    run(&mut state, "algebra.approximate");
    edit(&mut state, 1, "10");
    let (id, request) = job(run(&mut state, "form.submit"));
    match request.op {
        EngineOp::Approximate { digits, .. } => assert_eq!(digits, 10),
        other => panic!("not an Approximate: {other:?}"),
    }
    done(&mut state, id, results(&["1.414213562"]));
    assert_eq!(last_args(&state).get("digits"), Some(&ArgValue::Int(10)));
}

#[test]
fn edited_variables_are_sent_as_a_list() {
    let mut state = with_entries(&["(a+b)^2*(c+d)"]);
    run(&mut state, "algebra.expand");
    edit(&mut state, 1, "a, b");
    let (_, request) = job(run(&mut state, "form.submit"));
    match request.op {
        EngineOp::Expand { vars, .. } => {
            let names: Vec<&str> = vars.iter().map(|v| v.as_str()).collect();
            assert_eq!(names, ["a", "b"]);
        }
        other => panic!("not an Expand: {other:?}"),
    }
}

#[test]
fn a_building_command_records_the_form_s_values() {
    let mut state = with_entries(&["a*x^3"]);
    run(&mut state, "calculus.diff");
    edit(&mut state, 2, "2");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.session.entries().len(), 2);
    let args = last_args(&state);
    assert_eq!(args.get("var"), Some(&ArgValue::Text("x".into())));
    assert_eq!(args.get("order"), Some(&ArgValue::Int(2)));
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn expression_fields_are_parsed() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.integrate");
    edit(&mut state, 2, "0");
    edit(&mut state, 3, "a+1");
    run(&mut state, "form.submit");
    let args = last_args(&state);
    assert_eq!(args.get("lower"), Some(&ArgValue::Expr(int(0))));
    assert_eq!(
        args.get("upper"),
        Some(&ArgValue::Expr(add(vec![sym("a"), int(1)])))
    );
}

#[test]
fn a_bad_field_keeps_the_form_open_with_the_error_on_it() {
    let cases: &[(&str, &str, usize, &str)] = &[
        ("2^(1/2)", "algebra.approximate", 1, "abc"),
        ("2^(1/2)", "algebra.approximate", 1, "0"),
        ("2^(1/2)", "algebra.approximate", 1, "101"),
        ("x^2", "calculus.integrate", 3, "1+"),
        ("x^2", "calculus.diff", 1, "2x"),
    ];
    for (entry, id, field, text) in cases {
        let mut state = with_entries(&[entry]);
        run(&mut state, id);
        edit(&mut state, *field, text);
        let effects = run(&mut state, "form.submit");
        assert!(effects.is_empty(), "{id} {text}: {effects:?}");
        assert_eq!(state.mode, Mode::Form, "{id} {text}");
        assert!(form(&state).fields[*field].error.is_some(), "{id} {text}");
        assert_eq!(state.session.entries().len(), 1, "{id} {text}");
    }
}

#[test]
fn general_solve_refuses_one_limit_alone() {
    for (field, blank) in [(2, 3), (3, 2)] {
        let mut state = with_entries(&["sin(x) = 0"]);
        run(&mut state, "algebra.solve_general");
        edit(&mut state, field, "1");
        assert!(run(&mut state, "form.submit").is_empty());
        assert_eq!(state.mode, Mode::Form);
        assert_eq!(
            form(&state).fields[blank].error.as_deref(),
            Some("give both bounds, or neither")
        );
    }
}

#[test]
fn editing_a_field_clears_its_error() {
    let mut state = with_entries(&["2^(1/2)"]);
    run(&mut state, "algebra.approximate");
    edit(&mut state, 1, "abc");
    run(&mut state, "form.submit");
    edit(&mut state, 1, "8");
    assert_eq!(form(&state).fields[1].error, None);
    job(run(&mut state, "form.submit"));
}

#[test]
fn a_submit_from_select_runs_on_the_part_and_goes_home() {
    let mut state = with_entries(&["2+3+(x^2-1)/(x-1)"]);
    run(&mut state, "select.start");
    run(&mut state, "select.last");
    run(&mut state, "algebra.simplify");
    let (id, request) = job(run(&mut state, "form.submit"));
    assert_eq!(*request.op.expr(), typed_expr("(x^2-1)/(x-1)"));
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    done(&mut state, id, results(&["x+1"]));
    assert_eq!(state.status_text(&Registry::builtin()), "Simplify(#1')");
}

fn typed_expr(text: &str) -> Expr {
    parse(text, &AppState::new().session.parse_context()).expect("parses")
}

// ---------------------------------------------------------------- while busy

#[test]
fn a_form_opens_while_a_job_runs() {
    let mut state = with_entries(&["9^9^9", "a*x^2"]);
    run(&mut state, "algebra.simplify");
    job(run(&mut state, "form.submit"));
    run(&mut state, "calculus.diff");
    assert_eq!(state.mode, Mode::Form);
}

#[test]
fn an_engine_command_s_submit_is_refused_while_busy_and_the_form_stays() {
    let mut state = with_entries(&["9^9^9"]);
    run(&mut state, "algebra.simplify");
    job(run(&mut state, "form.submit"));
    run(&mut state, "algebra.factor");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        state.status_text(&Registry::builtin()),
        "computing… (Esc cancels)"
    );
}

#[test]
fn a_building_command_s_submit_works_while_busy() {
    let mut state = with_entries(&["9^9^9", "a*x^2"]);
    run(&mut state, "algebra.simplify");
    job(run(&mut state, "form.submit"));
    run(&mut state, "calculus.diff");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.session.entries().len(), 3);
    assert!(state.busy(), "the first job still runs");
}

// ---------------------------------------------------------------- the expression field

/// The last entry's recorded input entries, as positions (`#n`).
fn last_inputs(state: &AppState) -> Vec<usize> {
    match &state.session.entries().last().expect("an entry").provenance {
        Provenance::Command { inputs, .. } => inputs
            .iter()
            .map(|id| state.session.position_of(*id).expect("a live input"))
            .collect(),
        other => panic!("not a command entry: {other:?}"),
    }
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

#[test]
fn hash_k_in_the_expression_field_targets_entry_k() {
    let mut state = with_entries(&["a+b", "x^2-1"]);
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, "#1");
    let (id, request) = job(run(&mut state, "form.submit"));
    assert_eq!(*request.op.expr(), typed_expr("a+b"));
    done(&mut state, id, results(&["a+b"]));
    assert_eq!(last_inputs(&state), [1]);
    assert_eq!(status(&state), "Simplify(#1)");
}

#[test]
fn hash_k_from_select_targets_the_whole_entry_k_unprimed() {
    let mut state = with_entries(&["a+b", "(x^2-1) + c"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, " #1 ");
    let (id, request) = job(run(&mut state, "form.submit"));
    assert_eq!(*request.op.expr(), typed_expr("a+b"));
    assert_eq!(state.mode, Mode::Home);
    done(&mut state, id, results(&["a+b"]));
    assert_eq!(status(&state), "Simplify(#1)");
}

#[test]
fn a_building_command_on_hash_k_records_entry_k() {
    let mut state = with_entries(&["x^3", "y"]);
    run(&mut state, "calculus.diff");
    edit(&mut state, 0, "#1");
    edit(&mut state, 1, "x");
    run(&mut state, "form.submit");
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(last_inputs(&state), [1]);
}

#[test]
fn hash_k_of_a_missing_entry_is_an_error_on_the_field() {
    let mut state = with_entries(&["a+b"]);
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, "#9");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(form(&state).fields[0].error.as_deref(), Some("no entry #9"));
}

#[test]
fn a_typed_expression_appends_only_the_result() {
    // A typed expression simplifies as `Simp(User)`.
    let mut state = with_entries(&["a+b"]);
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, "2x+x");
    let (id, request) = job(run(&mut state, "form.submit"));
    assert_eq!(*request.op.expr(), typed_expr("2x+x"));
    done(&mut state, id, results(&["3*x"]));
    assert_eq!(
        state.session.entries().len(),
        2,
        "no entry for the typed expression"
    );
    assert_eq!(last_inputs(&state), Vec::<usize>::new());
    assert_eq!(
        last_args(&state).get("target"),
        Some(&ArgValue::Expr(typed_expr("2x+x")))
    );
    assert_eq!(status(&state), "Simplify(typed)");
    assert_eq!(state.highlighted_position(), Some(2));
}

#[test]
fn a_building_command_on_a_typed_expression_appends_the_built_node() {
    let mut state = with_entries(&["a+b"]);
    run(&mut state, "calculus.diff");
    edit(&mut state, 0, "x^3");
    edit(&mut state, 1, "x");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(last_inputs(&state), Vec::<usize>::new());
    assert_eq!(
        last_args(&state).get("target"),
        Some(&ArgValue::Expr(typed_expr("x^3")))
    );
    assert_eq!(status(&state), "Differentiate(typed)");
}

#[test]
fn a_typed_expression_from_select_is_not_put_back_into_the_entry() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.expand");
    edit(&mut state, 0, "(x+1)^2");
    let (id, _) = job(run(&mut state, "form.submit"));
    done(&mut state, id, results(&["x^2+2*x+1"]));
    let last = state.session.entries().last().expect("an entry");
    assert_eq!(
        last.expr(),
        Some(&parse_canonical("x^2+2*x+1").expect("parses"))
    );
}

#[test]
fn a_typed_expression_that_does_not_parse_is_an_error_on_the_field() {
    let mut state = with_entries(&["a+b"]);
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, "1+");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.mode, Mode::Form);
    assert!(form(&state).fields[0].error.is_some());
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn applicability_is_checked_on_the_resolved_target() {
    // Check needs a relation; the highlighted `x+1` is not one, #1 is.
    let mut state = with_entries(&["1 = 1", "x+1"]);
    run(&mut state, "algebra.check");
    edit(&mut state, 0, "#1");
    job(run(&mut state, "form.submit"));

    let mut state = with_entries(&["1 = 1"]);
    run(&mut state, "algebra.check");
    edit(&mut state, 0, "a+b");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(status(&state), "Check: not a relation");
}

#[test]
fn a_comment_as_hash_k_is_refused() {
    let mut state = with_entries(&["x"]);
    state.session.append_comment("a note".into());
    run(&mut state, "nav.first");
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, "#2");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(status(&state), "Simplify: the entry is a comment");
}

#[test]
fn a_typed_expression_works_with_nothing_highlighted() {
    let mut state = AppState::new();
    run(&mut state, "algebra.simplify");
    assert_eq!(texts(&state)[0], "");
    edit(&mut state, 0, "x+x");
    let (id, _) = job(run(&mut state, "form.submit"));
    done(&mut state, id, results(&["2*x"]));
    assert_eq!(state.session.entries().len(), 1);
}

// ---------------------------------------------------------------- re-evaluate replays the form

#[test]
fn reevaluate_replays_the_recorded_arguments() {
    let mut state = with_entries(&["7x+21z-35y"]);
    run(&mut state, "algebra.factor");
    edit(&mut state, 1, "t");
    let (id, _) = job(run(&mut state, "form.submit"));
    done(&mut state, id, results(&["7*(x+3*z-5*y)"]));
    let (_, request) = job(run(&mut state, "entry.reevaluate"));
    match request.op {
        EngineOp::Factor { amount, .. } => assert_eq!(amount, FactorAmount::Trivial),
        other => panic!("not a Factor: {other:?}"),
    }
}

#[test]
fn reevaluate_replays_a_typed_target() {
    let mut state = with_entries(&["a+b"]);
    run(&mut state, "algebra.simplify");
    edit(&mut state, 0, "2x+x");
    let (id, _) = job(run(&mut state, "form.submit"));
    done(&mut state, id, results(&["3*x"]));
    let (id, request) = job(run(&mut state, "entry.reevaluate"));
    assert_eq!(*request.op.expr(), typed_expr("2x+x"));
    done(&mut state, id, results(&["3*x"]));
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(status(&state), "Simplify(typed)");
}

// ---------------------------------------------------------------- Ctrl+Enter

/// The outer command recorded by Ctrl+Enter.
fn then_simplify() -> Option<ArgValue> {
    Some(ArgValue::Text("algebra.simplify".into()))
}

/// The Simplify job in `effects`: its id and the expression it simplifies.
fn simplify_job(effects: Vec<Effect>) -> (JobId, Expr) {
    let (id, request) = job(effects);
    match request.op {
        EngineOp::Simplify { expr, .. } => (id, expr),
        other => panic!("not a Simplify: {other:?}"),
    }
}

#[test]
fn ctrl_enter_on_a_building_command_simplifies_the_built_node() {
    // Integrate + Ctrl+Enter appends one entry, `Simp(Int(#1,x))`.
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.integrate");
    let (id, expr) = simplify_job(run(&mut state, "form.submit_simplify"));
    assert_eq!(expr, typed_expr("int(x^2, x)"));
    assert_eq!(state.session.entries().len(), 1, "the integral is not kept");
    assert_eq!(state.mode, Mode::Home);
    done(&mut state, id, results(&["x^3/3"]));
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(last_inputs(&state), [1]);
    assert_eq!(last_args(&state).get("then"), then_simplify().as_ref());
    assert_eq!(
        last_args(&state).get("var"),
        Some(&ArgValue::Text("x".into()))
    );
    assert_eq!(status(&state), "Simplify(Integrate(#1))");
}

/// An answer with `texts` as results and `warning` as its warning.
fn warned(texts: &[&str], warning: &str) -> EngineResponse {
    let mut response = results(texts);
    if let Ok(output) = &mut response {
        output.warning = Some(warning.to_string().into());
    }
    response
}

#[test]
fn the_warning_of_a_built_command_simplify_shows_in_the_status_line() {
    let mut state = with_entries(&["x^n"]);
    run(&mut state, "calculus.integrate");
    let (id, _) = simplify_job(run(&mut state, "form.submit_simplify"));
    done(&mut state, id, warned(&["x^3/3"], "check the bounds"));
    let line = state.status_line(&Registry::builtin());
    assert_eq!(line.text, "check the bounds");
    assert!(line.warning);
}

#[test]
fn the_warning_of_a_chain_simplify_job_shows_when_the_chain_ends() {
    let mut state = with_entries(&["x^2-1 = 0"]);
    run(&mut state, "algebra.solve");
    let (first, _) = job(run(&mut state, "form.submit_simplify"));
    let (second, _) = simplify_job(done(&mut state, first, results(&["x = 1", "x = -1"])));
    let (third, _) = simplify_job(done(&mut state, second, warned(&["x = 1"], "a warning")));
    assert!(done(&mut state, third, results(&["x = -1"])).is_empty());
    let line = state.status_line(&Registry::builtin());
    assert_eq!(line.text, "a warning");
    assert!(line.warning);
}

#[test]
fn ctrl_enter_on_an_engine_command_simplifies_each_result_in_turn() {
    // Factor, then Simplify on each result; one entry per result.
    let mut state = with_entries(&["x^2-1 = 0"]);
    run(&mut state, "algebra.solve");
    let (first, _) = job(run(&mut state, "form.submit_simplify"));
    assert!(done(&mut state, first, results(&["x = 1", "x = -1"])).len() == 1);
    // The answer above started the Simplify of the first result; it is still pending.
    assert!(state.busy());
    assert_eq!(
        state.session.entries().len(),
        1,
        "nothing appended until simplified"
    );
}

#[test]
fn the_simplify_chain_appends_each_simplified_result() {
    let mut state = with_entries(&["x^2-1 = 0"]);
    run(&mut state, "algebra.solve");
    let (first, _) = job(run(&mut state, "form.submit_simplify"));
    let (second, expr) = simplify_job(done(&mut state, first, results(&["x = 1", "x = -1"])));
    assert_eq!(expr, parse_canonical("x = 1").expect("parses"));
    let (third, expr) = simplify_job(done(&mut state, second, results(&["x = 1"])));
    assert_eq!(expr, parse_canonical("x = -1").expect("parses"));
    assert!(done(&mut state, third, results(&["x = -1"])).is_empty());
    assert!(!state.busy());
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(status(&state), "Simplify(Solve(#1))");
    assert_eq!(last_args(&state).get("then"), then_simplify().as_ref());
}

#[test]
fn esc_cancels_the_simplify_chain() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.factor");
    let (first, _) = job(run(&mut state, "form.submit_simplify"));
    let (second, _) = simplify_job(done(&mut state, first, results(&["(x+1)*(x-1)"])));
    let cancel = run(&mut state, "job.cancel");
    assert_eq!(cancel, [Effect::CancelEngine(second)]);
    done(&mut state, second, Err(acas_engine::EngineError::Cancelled));
    assert!(!state.busy());
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), "Factor(#1): aborted");
}

#[test]
fn ctrl_enter_on_simplify_is_plain_simplify() {
    let mut state = with_entries(&["x+x"]);
    run(&mut state, "algebra.simplify");
    let (id, _) = job(run(&mut state, "form.submit_simplify"));
    assert!(done(&mut state, id, results(&["2*x"])).is_empty());
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(last_args(&state).get("then"), None);
    assert_eq!(status(&state), "Simplify(#1)");
}

#[test]
fn ctrl_enter_on_a_part_simplifies_the_result_then_puts_it_back() {
    // `(x^2-1)*c`: the first operand is the sum (a sum's terms would be flattened).
    let mut state = with_entries(&["(x^2-1)*c"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.factor");
    let (first, _) = job(run(&mut state, "form.submit_simplify"));
    let (second, expr) = simplify_job(done(&mut state, first, results(&["(x+1)*(x-1)"])));
    assert_eq!(
        expr,
        parse_canonical("(x+1)*(x-1)").expect("parses"),
        "only the part"
    );
    done(&mut state, second, results(&["(x+1)*(x-1)"]));
    let last = state.session.entries().last().expect("an entry");
    let factored = parse_canonical("(x+1)*(x-1)").expect("parses");
    let whole = typed_expr("(x^2-1)*c")
        .replace_at(&Path::root().child(0), factored)
        .expect("the part exists");
    assert_eq!(last.expr(), Some(&whole));
    assert_eq!(status(&state), "Simplify(Factor(#1'))");
}

#[test]
fn ctrl_enter_on_a_typed_expression_reads_typed() {
    let mut state = with_entries(&["a"]);
    run(&mut state, "calculus.diff");
    edit(&mut state, 0, "x^3");
    let (id, _) = simplify_job(run(&mut state, "form.submit_simplify"));
    done(&mut state, id, results(&["3*x^2"]));
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(status(&state), "Simplify(Differentiate(typed))");
}

#[test]
fn ctrl_enter_on_a_building_command_is_refused_while_busy() {
    // Ctrl+Enter on a Build command needs the engine.
    let mut state = with_entries(&["9^9^9", "x^2"]);
    run(&mut state, "algebra.simplify");
    job(run(&mut state, "form.submit"));
    run(&mut state, "calculus.integrate");
    assert!(run(&mut state, "form.submit_simplify").is_empty());
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(status(&state), "computing… (Esc cancels)");
}

#[test]
fn ctrl_enter_keeps_a_bad_field_s_form_open() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.diff");
    edit(&mut state, 2, "0");
    assert!(run(&mut state, "form.submit_simplify").is_empty());
    assert_eq!(state.mode, Mode::Form);
}

#[test]
fn reevaluate_replays_run_and_simplify() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.integrate");
    let (id, _) = simplify_job(run(&mut state, "form.submit_simplify"));
    done(&mut state, id, results(&["x^3/3"]));
    let (id, expr) = simplify_job(run(&mut state, "entry.reevaluate"));
    assert_eq!(expr, typed_expr("int(x^2, x)"));
    done(&mut state, id, results(&["x^3/3"]));
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(status(&state), "Simplify(Integrate(#1))");
}

// ---------------------------------------------------------------- F3 and F4

/// The canonical text of `text` as typed.
fn canonical(text: &str) -> String {
    acas_expr::print_canonical(&typed_expr(text))
}

#[test]
fn f3_in_the_author_line_inserts_the_highlighted_entry() {
    let mut state = with_entries(&["a+b", "x"]);
    run(&mut state, "nav.first");
    run(&mut state, "author.start");
    let effects = run(&mut state, "author.insert_entry");
    assert_eq!(effects, [Effect::InsertText(canonical("a+b"))]);
    assert_eq!(state.mode, Mode::Author);
}

#[test]
fn f4_inserts_it_in_parentheses() {
    let mut state = with_entries(&["a+b"]);
    run(&mut state, "author.start");
    let effects = run(&mut state, "author.insert_entry_paren");
    assert_eq!(
        effects,
        [Effect::InsertText(format!("({})", canonical("a+b")))]
    );
}

#[test]
fn f3_in_a_form_opened_from_select_inserts_the_selected_part() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    run(&mut state, "calculus.diff");
    let effects = run(&mut state, "author.insert_entry");
    assert_eq!(effects, [Effect::InsertText(canonical("(a+b)^2"))]);
    assert_eq!(state.mode, Mode::Form, "the form stays open");
}

#[test]
fn f3_in_select_opens_author_with_the_part_and_keeps_the_selection() {
    // F3 in Select starts the author line with the selected part inserted; the selection is
    // kept, so F3 in the author line re-pastes the part.
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    let selection = state.selection.clone();
    let effects = run(&mut state, "author.insert_entry");
    assert_eq!(effects, [Effect::InsertText(canonical("(a+b)^2"))]);
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.selection, selection);
}

#[test]
fn f4_in_select_wraps_the_selected_part_in_parentheses() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    let effects = run(&mut state, "author.insert_entry_paren");
    assert_eq!(
        effects,
        [Effect::InsertText(format!("({})", canonical("(a+b)^2")))]
    );
    assert_eq!(state.mode, Mode::Author);
    assert!(state.selection.is_some());
}

#[test]
fn f3_with_nothing_highlighted_inserts_nothing() {
    let mut state = AppState::new();
    run(&mut state, "author.start");
    assert!(run(&mut state, "author.insert_entry").is_empty());
    assert_eq!(status(&state), "Insert entry: no entry highlighted");
    assert_eq!(state.mode, Mode::Author);
}

// ---------------------------------------------------------------- option letter submits

#[test]
fn an_option_letter_on_the_last_field_submits_the_form_at_once() {
    // Simplify's form: expression, then Trigonometry, Logarithm, Branch — the last field is a
    // choice, so its option letter accepts the form without Enter.
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "algebra.simplify");
    assert_eq!(state.mode, Mode::Form);
    let form = state.form.as_ref().expect("the form is open");
    let last = form.fields.len() - 1;
    assert!(
        matches!(
            form.fields[last].kind,
            FieldKind::Arg(ArgKind::Choice { .. })
        ),
        "the last field is a choice: {:?}",
        form.fields[last].kind
    );
    // The Branch option 'a' (Any), as a key press sends it.
    let effects = edit(&mut state, last, "a");
    assert!(state.form.is_none(), "the form is submitted and closed");
    assert_eq!(state.mode, Mode::Home);
    assert!(!effects.is_empty(), "the simplify job started: {effects:?}");
}

#[test]
fn an_option_letter_on_a_non_last_field_only_picks_and_moves_on() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "algebra.simplify");
    // Focus starts on the first option field (Trigonometry, index 1), which is not the last.
    assert_eq!(state.form.as_ref().expect("form").focus, 1);
    let effects = edit(&mut state, 1, "e"); // Trigonometry: Expand
    assert!(effects.is_empty(), "no submit: {effects:?}");
    let form = state.form.as_ref().expect("the form stays open");
    assert_eq!(form.fields[1].text, "Expand");
    assert_eq!(form.focus, 2, "the focus moved on");
}

// ---------------------------------------------------------------- Substitute

/// `expr` with each `(variable, value)` of `pairs` substituted, unsimplified.
fn substituted(expr: &str, pairs: &[(&str, &str)]) -> Expr {
    let pairs: Vec<(Expr, Expr)> = pairs
        .iter()
        .map(|(var, value)| (typed_expr(var), typed_expr(value)))
        .collect();
    acas_expr::substitute(&typed_expr(expr), &pairs)
}

#[test]
fn substitute_on_a_whole_entry_asks_one_value_per_variable() {
    // Each pre-filled with its name.
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "algebra.substitute");
    assert_eq!(names(&state), ["expression", "sub:a", "sub:b", "sub:c"]);
    let labels: Vec<&str> = form(&state)
        .fields
        .iter()
        .map(|f| f.label.as_str())
        .collect();
    assert_eq!(labels, ["Expression", "a", "b", "c"]);
    assert_eq!(texts(&state), ["#1", "a", "b", "c"]);
    assert_eq!(form(&state).focus, 1);
}

#[test]
fn substitute_replaces_the_variables_without_simplifying() {
    // `(2 + 4)^2 + 8`, `Sub(#3)`.
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "algebra.substitute");
    edit(&mut state, 1, "2");
    edit(&mut state, 2, "4");
    edit(&mut state, 3, "8");
    assert!(run(&mut state, "form.submit").is_empty(), "no engine job");
    let last = state.session.entries().last().expect("an entry");
    assert_eq!(
        last.expr(),
        Some(&substituted(
            "(a+b)^2 + c",
            &[("a", "2"), ("b", "4"), ("c", "8")]
        ))
    );
    assert_eq!(status(&state), "Substitute(#1)");
    let args = last_args(&state);
    assert_eq!(args.get("sub:a"), Some(&ArgValue::Expr(int(2))));
    assert_eq!(args.get("sub:c"), Some(&ArgValue::Expr(int(8))));
}

#[test]
fn substitute_with_enter_alone_copies_the_entry() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "algebra.substitute");
    run(&mut state, "form.submit");
    assert_eq!(state.session.entries().len(), 2);
    let last = state.session.entries().last().expect("an entry");
    assert_eq!(last.expr(), Some(&typed_expr("(a+b)^2 + c")));
}

#[test]
fn substitute_on_an_entry_without_variables_has_only_the_expression_field() {
    let mut state = with_entries(&["2+3"]);
    run(&mut state, "algebra.substitute");
    assert_eq!(names(&state), ["expression"]);
    run(&mut state, "form.submit");
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn substitute_on_a_part_asks_one_value_for_the_part() {
    let mut state = with_entries(&["(a+b)^2 + c*(a+b)^2"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.substitute");
    assert_eq!(names(&state), ["expression", "value"]);
    assert_eq!(form(&state).fields[1].label, "Value");
    assert_eq!(
        texts(&state)[1],
        canonical("(a+b)^2"),
        "pre-filled with the part (P)"
    );
}

#[test]
fn substitute_on_a_part_replaces_every_copy_and_is_recorded_unprimed() {
    // `(a+b)^2 + c*(a+b)^2` → `2 + c*2`, `Sub(#1)`.
    let mut state = with_entries(&["(a+b)^2 + c*(a+b)^2"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.substitute");
    edit(&mut state, 1, "2");
    assert!(run(&mut state, "form.submit").is_empty());
    let last = state.session.entries().last().expect("an entry");
    assert_eq!(
        last.expr(),
        Some(&substituted("(a+b)^2 + c*(a+b)^2", &[("(a+b)^2", "2")]))
    );
    assert_eq!(status(&state), "Substitute(#1)");
    assert_eq!(state.mode, Mode::Home);
    let args = last_args(&state);
    assert_eq!(
        args.get("part"),
        Some(&ArgValue::Expr(typed_expr("(a+b)^2")))
    );
    assert_eq!(args.get("value"), Some(&ArgValue::Expr(int(2))));
}

#[test]
fn substitute_of_an_equation_is_stored_as_typing_stores_it() {
    let mut state = with_entries(&["y + 1"]);
    run(&mut state, "algebra.substitute");
    edit(&mut state, 1, "x = 1");
    assert!(run(&mut state, "form.submit").is_empty());
    let last = state.session.entries().last().expect("an entry");
    assert_eq!(last.expr(), Some(&typed_expr("x + 1 = 1 + 1")));
}

#[test]
fn a_built_expression_that_typing_refuses_is_not_stored() {
    for (entry, command, value) in [
        ("max(y, 1)", "algebra.substitute", Some("x = 1")),
        ("y = x^2", "calculus.integrate", None),
        ("y = x^2", "calculus.diff", None),
    ] {
        for submit in ["form.submit", "form.submit_simplify"] {
            let mut state = with_entries(&[entry]);
            run(&mut state, command);
            if let Some(value) = value {
                edit(&mut state, 1, value);
            }
            let effects = run(&mut state, submit);
            assert!(effects.is_empty(), "{command} {submit}: {effects:?}");
            assert_eq!(state.session.entries().len(), 1, "{command} {submit}");
            assert!(!state.busy(), "{command} {submit}");
            let text = status(&state);
            assert!(text.contains("a relation cannot be used here"), "{text}");
        }
    }
}

#[test]
fn substitute_on_a_part_refuses_another_target() {
    // The part's value applies to the highlighted entry only: another `#k` or a typed
    // expression keeps the form open with the error on the expression field.
    for target in ["#1", "q + 1"] {
        let mut state = with_entries(&["z", "(a+b)^2 + c*(a+b)^2"]);
        run(&mut state, "select.start");
        run(&mut state, "algebra.substitute");
        edit(&mut state, 0, target);
        edit(&mut state, 1, "5");
        assert!(run(&mut state, "form.submit").is_empty(), "{target}");
        assert_eq!(state.mode, Mode::Form, "{target}");
        assert_eq!(
            form(&state).fields[0].error.as_deref(),
            Some("a part's value applies to the highlighted entry"),
            "{target}"
        );
        assert_eq!(
            state.session.entries().len(),
            2,
            "{target}: nothing appended"
        );
    }
}

#[test]
fn ctrl_enter_on_substitute_simplifies_the_result() {
    // Ctrl+Enter runs and simplifies in the Substitute form too.
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "algebra.substitute");
    edit(&mut state, 1, "2");
    edit(&mut state, 2, "4");
    edit(&mut state, 3, "8");
    let (id, expr) = simplify_job(run(&mut state, "form.submit_simplify"));
    assert_eq!(
        expr,
        substituted("(a+b)^2 + c", &[("a", "2"), ("b", "4"), ("c", "8")])
    );
    done(&mut state, id, results(&["44"]));
    assert_eq!(status(&state), "Simplify(Substitute(#1))");
}

#[test]
fn reevaluate_replays_a_substitution_on_a_part() {
    let mut state = with_entries(&["(a+b)^2 + c*(a+b)^2"]);
    run(&mut state, "select.start");
    run(&mut state, "algebra.substitute");
    edit(&mut state, 1, "2");
    run(&mut state, "form.submit");
    run(&mut state, "entry.reevaluate");
    let entries = state.session.entries();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2].expr(), entries[1].expr());
}

// ---------------------------------------------------------------- a click focuses

/// A click on a form's text field gives it the keys: `Action::FormFocus(index)` makes the
/// clicked field the focused one.
#[test]
fn a_click_focuses_the_field() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.factor");
    assert_eq!(form(&state).focus, 1);
    update(&mut state, &Registry::builtin(), Action::FormFocus(0));
    assert_eq!(form(&state).focus, 0);
    update(&mut state, &Registry::builtin(), Action::FormFocus(2));
    assert_eq!(form(&state).focus, 2);
}

#[test]
fn a_click_outside_the_fields_or_without_a_form_changes_nothing() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.factor");
    update(&mut state, &Registry::builtin(), Action::FormFocus(99));
    assert_eq!(form(&state).focus, 1);
    let mut state = with_entries(&["x"]);
    assert!(update(&mut state, &Registry::builtin(), Action::FormFocus(0)).is_empty());
    assert_eq!(state.form, None);
}

// ---------------------------------------------------------------- arrows in a choice

#[test]
fn a_step_moves_through_a_choice_wrapping_and_keeps_the_focus() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.factor");
    assert_eq!(form(&state).focus, 1);
    assert_eq!(form(&state).fields[1].text, "Rational");
    let step = |state: &mut AppState, by: i32| {
        update(state, &Registry::builtin(), Action::FormStep(1, by));
    };
    step(&mut state, 1);
    assert_eq!(form(&state).fields[1].text, "raDical");
    step(&mut state, 1);
    step(&mut state, 1);
    assert_eq!(
        form(&state).fields[1].text,
        "Trivial",
        "past the last wraps to the first"
    );
    step(&mut state, -1);
    assert_eq!(
        form(&state).fields[1].text,
        "Complex",
        "before the first wraps to the last"
    );
    assert_eq!(form(&state).focus, 1);
}

#[test]
fn a_step_on_a_text_field_changes_nothing() {
    let mut state = with_entries(&["x^2-1"]);
    run(&mut state, "algebra.factor");
    let before = form(&state).fields[0].text.clone();
    update(&mut state, &Registry::builtin(), Action::FormStep(0, 1));
    assert_eq!(form(&state).fields[0].text, before);
}

// ---------------------------------------------------------------- required fields

/// The index of the open form's field `name`.
fn field_index(state: &AppState, name: &str) -> usize {
    form(state)
        .fields
        .iter()
        .position(|f| f.name == name)
        .unwrap_or_else(|| panic!("no field {name}"))
}

/// Opens `command` on `x^2`, blanks the field `blank` and submits.
fn submit_with_a_blank(command: &str, blank: &str) -> AppState {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, command);
    let index = field_index(&state, blank);
    edit(&mut state, index, "");
    assert!(run(&mut state, "form.submit").is_empty());
    state
}

#[test]
fn a_blank_required_field_keeps_the_form_open_with_the_error_on_it() {
    for (command, name, blank) in [
        ("calculus.limit", "Limit", "point"),
        ("calculus.taylor", "Taylor", "point"),
        ("calculus.sum", "Sum", "lower"),
        ("calculus.sum", "Sum", "upper"),
        ("calculus.product", "Product", "lower"),
    ] {
        let state = submit_with_a_blank(command, blank);
        let id = format!("{command} {blank}");
        assert_eq!(state.mode, Mode::Form, "{id}");
        assert_eq!(state.session.entries().len(), 1, "{id}: nothing appended");
        assert!(
            form(&state).fields[field_index(&state, blank)]
                .error
                .is_some(),
            "{id}"
        );
        assert_eq!(
            state.status_text(&Registry::builtin()),
            format!("{name}: check the form"),
            "{id}"
        );
    }
}

#[test]
fn one_integral_bound_without_the_other_is_an_error_on_the_blank_one() {
    for (given, blank) in [("lower", "upper"), ("upper", "lower")] {
        let mut state = with_entries(&["x^2"]);
        run(&mut state, "calculus.integrate");
        let index = field_index(&state, given);
        edit(&mut state, index, "1");
        assert!(run(&mut state, "form.submit").is_empty());
        assert_eq!(state.mode, Mode::Form, "{given}");
        assert_eq!(
            state.session.entries().len(),
            1,
            "{given}: nothing appended"
        );
        assert_eq!(form(&state).fields[index].error, None, "{given}");
        assert_eq!(
            form(&state).fields[field_index(&state, blank)]
                .error
                .as_deref(),
            Some("give both bounds, or neither"),
            "{given}"
        );
    }
}

#[test]
fn an_integral_with_both_bounds_blank_is_indefinite() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.integrate");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.session.entries().len(), 2);
    let expr = state.session.entries()[1].expr().expect("an expression");
    assert_eq!(
        expr,
        &node(Head::Integral, vec![pow(sym("x"), int(2)), sym("x")])
    );
}

#[test]
fn a_form_building_a_sum_over_a_subscript_warns() {
    for submit in ["form.submit", "form.submit_simplify"] {
        let mut state = with_entries(&["a_k x^k"]);
        run(&mut state, "calculus.sum");
        let var = field_index(&state, "var");
        edit(&mut state, var, "k");
        let effects = run(&mut state, submit);
        if submit == "form.submit_simplify" {
            let (id, _) = simplify_job(effects);
            done(&mut state, id, results(&["a_k*x"]));
        }
        let line = state.status_line(&Registry::builtin());
        assert_eq!(
            line.text, "`a_k` is one name, the same for every `k`",
            "{submit}"
        );
        assert!(line.warning, "{submit}");
    }
}

#[test]
fn a_command_around_a_sum_does_not_repeat_its_warning() {
    let mut state = with_entries(&["sum(a_k, k, 1, 3)"]);
    run(&mut state, "calculus.integrate");
    let var = field_index(&state, "var");
    edit(&mut state, var, "x");
    run(&mut state, "form.submit");
    assert_eq!(state.session.entries().len(), 2);
    let line = state.status_line(&Registry::builtin());
    assert!(!line.text.contains("is one name"), "{}", line.text);
}
