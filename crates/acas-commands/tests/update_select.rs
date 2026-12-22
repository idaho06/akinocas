//! Select mode: moving a selection inside the highlighted entry, and commands on the
//! selected part — a rewriting command replaces the part in a copy of the whole entry (kept
//! nested), a building command uses the part alone; both are recorded primed (`#1'`), and
//! afterwards the app is in Home with the whole new entry highlighted.

use acas_commands::{Action, AppState, CommandId, Effect, JobId, Mode, Registry, update};
use acas_engine::{EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse};
use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_expr::{Expr, Head, Path, parse_canonical};
use acas_session::{ArgValue, Provenance};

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

fn typed(text: &str) -> Expr {
    parse(text, &AppState::new().session.parse_context()).unwrap_or_else(|e| panic!("{e:?}"))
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

/// Runs each of `ids` in turn, ignoring their effects.
fn keys(state: &mut AppState, ids: &[&str]) {
    for id in ids {
        run(state, id);
    }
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

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

/// The highlighted entry's expression.
fn highlighted(state: &AppState) -> Expr {
    state
        .highlight
        .and_then(|id| state.session.get(id))
        .and_then(|entry| entry.expr().cloned())
        .expect("a highlighted expression")
}

/// The selected part of the highlighted entry.
fn selected(state: &AppState) -> Expr {
    let path = state.selection.clone().expect("a selection");
    highlighted(state)
        .get(&path)
        .cloned()
        .expect("the path is in the entry")
}

/// The highlighted entry's recorded selection.
fn recorded_selection(state: &AppState) -> Option<Path> {
    let entry = state
        .highlight
        .and_then(|id| state.session.get(id))
        .expect("highlight");
    match &entry.provenance {
        Provenance::Command { selection, .. } => selection.clone(),
        Provenance::Authored => panic!("a typed entry"),
    }
}

const ENTRY: &str = "(a+b)^2 + c*sin(x)";

// ---------------------------------------------------------------- starting and leaving

#[test]
fn select_start_selects_the_first_operand() {
    // → from the entry highlights its first operand.
    let mut state = with_entries(&[ENTRY]);
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(selected(&state), typed("(a+b)^2"));
}

#[test]
fn select_start_on_a_fraction_or_a_power_selects_its_first_part() {
    let mut state = with_entries(&["x/(y+1)"]);
    run(&mut state, "select.start");
    assert_eq!(selected(&state), sym("x"));
    let mut state = with_entries(&["x^3"]);
    run(&mut state, "select.start");
    assert_eq!(selected(&state), sym("x"));
}

#[test]
fn select_start_on_an_atom_selects_the_whole_entry() {
    let mut state = with_entries(&["x"]);
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(state.selection, Some(Path::root()));
}

#[test]
fn select_start_needs_an_expression() {
    let mut state = AppState::new();
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert_eq!(status(&state), "Select part: no entry highlighted");
}

#[test]
fn select_exit_returns_home_and_keeps_the_entry_highlighted() {
    let mut state = with_entries(&["1", ENTRY]);
    let entry = state.highlight;
    keys(&mut state, &["select.start", "select.exit"]);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert_eq!(state.highlight, entry);
}

// ---------------------------------------------------------------- moving

#[test]
fn next_and_prev_move_between_operands_and_stop_at_the_ends() {
    let mut state = with_entries(&[ENTRY]);
    keys(&mut state, &["select.start", "select.next"]);
    assert_eq!(selected(&state), typed("c*sin(x)"));
    run(&mut state, "select.next");
    assert_eq!(
        selected(&state),
        typed("c*sin(x)"),
        "no wrap at the last operand"
    );
    run(&mut state, "select.prev");
    assert_eq!(selected(&state), typed("(a+b)^2"));
    run(&mut state, "select.prev");
    assert_eq!(
        selected(&state),
        typed("(a+b)^2"),
        "no wrap at the first operand"
    );
}

#[test]
fn child_goes_down_to_the_first_part_and_stops_at_an_atom() {
    let mut state = with_entries(&[ENTRY]);
    keys(&mut state, &["select.start", "select.child"]);
    assert_eq!(selected(&state), typed("a+b"), "the base of the power");
    run(&mut state, "select.child");
    assert_eq!(selected(&state), sym("a"));
    run(&mut state, "select.child");
    assert_eq!(selected(&state), sym("a"), "an atom has no parts");
}

#[test]
fn down_then_right_reaches_a_function_and_its_argument() {
    let mut state = with_entries(&[ENTRY]);
    keys(
        &mut state,
        &["select.start", "select.next", "select.child", "select.next"],
    );
    assert_eq!(selected(&state), typed("sin(x)"));
    run(&mut state, "select.child");
    assert_eq!(selected(&state), sym("x"));
}

#[test]
fn the_denominator_and_the_exponent_are_second_parts() {
    let mut state = with_entries(&["x/(y+1)"]);
    keys(&mut state, &["select.start", "select.next"]);
    assert_eq!(selected(&state), typed("y+1"));
    let mut state = with_entries(&["x^3"]);
    keys(&mut state, &["select.start", "select.next"]);
    assert_eq!(selected(&state), int(3));
}

#[test]
fn parent_widens_to_the_whole_entry_and_then_leaves_select() {
    // ↑ from a top operand selects the whole entry. The next ↑ moves to the
    // previous entry; AkinoCAS leaves Select on the same entry instead.
    let mut state = with_entries(&["1", ENTRY]);
    let entry = state.highlight;
    keys(
        &mut state,
        &["select.start", "select.child", "select.child"],
    );
    assert_eq!(selected(&state), sym("a"));
    run(&mut state, "select.parent");
    assert_eq!(selected(&state), typed("a+b"));
    run(&mut state, "select.parent");
    assert_eq!(selected(&state), typed("(a+b)^2"));
    run(&mut state, "select.parent");
    assert_eq!(state.selection, Some(Path::root()));
    assert_eq!(state.mode, Mode::Select);
    run(&mut state, "select.parent");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert_eq!(state.highlight, entry);
}

#[test]
fn first_and_last_jump_to_the_ends() {
    let mut state = with_entries(&["a+b+c+d"]);
    keys(&mut state, &["select.start", "select.last"]);
    assert_eq!(selected(&state), sym("d"));
    run(&mut state, "select.first");
    assert_eq!(selected(&state), sym("a"));
}

#[test]
fn whole_selects_the_whole_entry() {
    let mut state = with_entries(&[ENTRY]);
    keys(
        &mut state,
        &["select.start", "select.child", "select.whole"],
    );
    assert_eq!(state.selection, Some(Path::root()));
    assert_eq!(state.mode, Mode::Select);
}

#[test]
fn undo_leaves_select() {
    let mut state = with_entries(&["1", ENTRY]);
    keys(&mut state, &["select.start", "edit.undo"]);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
}

#[test]
fn delete_leaves_select_and_drops_the_selection() {
    // Delete entry from the menu or the palette runs in Select mode; like undo it leaves
    // Select, so no stale path survives into another entry.
    let mut state = with_entries(&["u*v + w", ENTRY]);
    keys(&mut state, &["select.start", "entry.delete"]);
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
}

#[test]
fn a_command_after_delete_uses_the_whole_new_entry() {
    // The old selection was path [0] of the deleted entry; path [0] of `u*v + w` is `u*v`.
    let mut state = with_entries(&["u*v + w", ENTRY]);
    keys(&mut state, &["select.start", "entry.delete"]);
    let (_, request) = job(run(&mut state, "algebra.simplify"));
    assert_eq!(request.op.expr(), &typed("u*v + w"));
}

// ---------------------------------------------------------------- commands on a part

#[test]
fn a_rewriting_command_replaces_only_the_part_and_keeps_it_nested() {
    // Simplify of the fraction in `2 + 3 + (x^2-1)/(x-1)` gives
    // `2 + 3 + (x + 1)`, annotated `Simp(#18')`.
    let mut state = with_entries(&["2 + 3 + (x^2-1)/(x-1)"]);
    let source = highlighted(&state);
    keys(&mut state, &["select.start", "select.last"]);
    let path = state.selection.clone().expect("a selection");
    let (id, request) = job(run(&mut state, "algebra.simplify"));
    match &request.op {
        EngineOp::Simplify { expr, .. } => assert_eq!(expr, &typed("(x^2-1)/(x-1)")),
        other => panic!("not a Simplify: {other:?}"),
    }
    done(&mut state, id, results(&["x + 1"]));
    let expected = source.replace_at(&path, typed("x+1")).expect("path");
    assert_eq!(highlighted(&state), expected);
    assert_eq!(
        highlighted(&state),
        add(vec![int(2), int(3), add(vec![sym("x"), int(1)])]),
        "the part stays nested"
    );
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(status(&state), "Simplify(#1')");
    assert_eq!(recorded_selection(&state), Some(path));
    assert_eq!(state.mode, Mode::Home, "back to Home after the command");
    assert_eq!(state.selection, None);
}

#[test]
fn every_rewriting_command_sends_only_the_part() {
    for command in ["algebra.expand", "algebra.factor", "algebra.approximate"] {
        let mut state = with_entries(&["(a+b)^2 + (c+d)^2"]);
        run(&mut state, "select.start");
        let (_, request) = job(run(&mut state, command));
        assert_eq!(request.op.expr(), &typed("(a+b)^2"), "{command}");
    }
}

#[test]
fn a_building_command_uses_the_part_alone() {
    // Differentiate on `(a+b)^2` in `(a+b)^2 + (c+d)^2` gives `d/da (a+b)^2`,
    // annotated `Dif(#20',a)`.
    let mut state = with_entries(&["(a+b)^2 + (c+d)^2"]);
    run(&mut state, "select.start");
    let path = state.selection.clone().expect("a selection");
    let effects = run(&mut state, "calculus.diff");
    assert!(effects.is_empty(), "no engine job");
    assert_eq!(
        highlighted(&state),
        node(Head::Diff, vec![typed("(a+b)^2"), sym("a"), int(1)])
    );
    assert_eq!(status(&state), "Differentiate(#1')");
    assert_eq!(recorded_selection(&state), Some(path));
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
}

#[test]
fn solve_on_a_part_solves_the_part_and_makes_one_entry_per_root() {
    // Solve on `x^2 - 4` in `x^2 - 4 = y` gives `x = 2` and `x = -2`, `Solve(#26')`.
    let mut state = with_entries(&["x^2 - 4 = y"]);
    run(&mut state, "select.start");
    let path = state.selection.clone().expect("a selection");
    let (id, request) = job(run(&mut state, "algebra.solve"));
    assert_eq!(request.op.expr(), &typed("x^2 - 4"));
    done(&mut state, id, results(&["x = 2", "x = -2"]));
    assert_eq!(state.session.entries().len(), 3);
    for entry in &state.session.entries()[1..] {
        match &entry.provenance {
            Provenance::Command { selection, .. } => assert_eq!(selection, &Some(path.clone())),
            Provenance::Authored => panic!("a typed entry"),
        }
    }
    assert_eq!(highlighted(&state), typed("x = -2"), "the last new entry");
    assert_eq!(status(&state), "Solve(#1')");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn the_variable_defaults_come_from_the_part() {
    // Differentiate pre-fills the part's variable, not the entry's (`x` here).
    let mut state = with_entries(&["(a+b)^2 + x"]);
    run(&mut state, "select.start");
    run(&mut state, "calculus.diff");
    let entry = state
        .highlight
        .and_then(|id| state.session.get(id))
        .expect("entry");
    match &entry.provenance {
        Provenance::Command { args, .. } => {
            assert_eq!(args.get("var"), Some(&ArgValue::Text("a".to_string())));
        }
        Provenance::Authored => panic!("a typed entry"),
    }
}

#[test]
fn a_command_on_the_whole_entry_selection_is_not_primed() {
    let mut state = with_entries(&["x"]);
    run(&mut state, "select.start");
    assert_eq!(state.selection, Some(Path::root()));
    let (id, request) = job(run(&mut state, "algebra.simplify"));
    assert_eq!(request.op.expr(), &sym("x"));
    done(&mut state, id, results(&["x"]));
    assert_eq!(status(&state), "Simplify(#1)");
    assert_eq!(recorded_selection(&state), None);
}

#[test]
fn applicability_is_checked_on_the_part() {
    let mut state = with_entries(&["x = 1"]);
    run(&mut state, "select.start");
    assert_eq!(selected(&state), sym("x"));
    let effects = run(&mut state, "algebra.check");
    assert!(effects.is_empty());
    assert_eq!(status(&state), "Check: not a relation");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn an_engine_error_on_a_part_names_the_primed_input() {
    let mut state = with_entries(&["(a+b)^2 + c"]);
    run(&mut state, "select.start");
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, Err(EngineError::Timeout));
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), "Simplify(#1'): time limit exceeded");
}

#[test]
fn reevaluate_replays_the_command_on_the_same_part() {
    let mut state = with_entries(&["2 + 3 + (x^2-1)/(x-1)"]);
    keys(&mut state, &["select.start", "select.last"]);
    let path = state.selection.clone().expect("a selection");
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, results(&["x + 1"]));
    let (id, request) = job(run(&mut state, "entry.reevaluate"));
    assert_eq!(request.op.expr(), &typed("(x^2-1)/(x-1)"));
    done(&mut state, id, results(&["x + 1"]));
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(recorded_selection(&state), Some(path));
    assert_eq!(status(&state), "Simplify(#1')");
}

// ---------------------------------------------------------------- a result put back

/// `q := (x = 1)` and `entry`, with `q` — the entry's first operand — selected.
fn with_equation_part(entry: &str) -> AppState {
    let mut state = with_entries(&["q := (x = 1)", entry]);
    run(&mut state, "select.start");
    assert_eq!(selected(&state), typed("q"));
    state
}

#[track_caller]
fn assert_refused(state: &AppState) {
    assert_eq!(state.session.entries().len(), 2, "nothing is appended");
    assert!(!state.busy());
    let text = status(state);
    assert!(text.contains("a relation cannot be used here"), "{text}");
}

#[test]
fn a_part_that_becomes_a_relation_inside_a_function_is_not_stored() {
    let mut state = with_equation_part("max(q, 1)");
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    assert!(done(&mut state, id, results(&["x = 1"])).is_empty());
    assert_refused(&state);
}

#[test]
fn a_refused_part_ends_a_run_and_simplify_chain() {
    let mut state = with_equation_part("max(q, 1)");
    update(
        &mut state,
        &Registry::builtin(),
        Action::Run(CommandId::new("algebra.expand")),
    );
    let (id, _) = job(run(&mut state, "form.submit_simplify"));
    let (id, _) = job(done(&mut state, id, results(&["x = 1"])));
    assert!(done(&mut state, id, results(&["x = 1"])).is_empty());
    assert_refused(&state);
}

#[test]
fn a_part_that_becomes_a_relation_in_a_sum_is_stored_as_typing_stores_it() {
    let mut state = with_equation_part("q + 1");
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, results(&["x = 1"]));
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(highlighted(&state), typed("x + 1 = 1 + 1"));
}
