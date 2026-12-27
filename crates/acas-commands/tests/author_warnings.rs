//! The warnings an accepted author line shows on the status line, alone and next to what the
//! engine says about the job the same accept starts.

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, update};
use acas_engine::{EngineOp, EngineOutput};

mod common;
use common::{done, job, registry, status};

const SUBSCRIPT: &str = "did you mean a subscript `x_0`?";

/// Accepts `line` from the author line with `command`, returning the effects.
fn accept(state: &mut AppState, command: &str, line: &str) -> Vec<Effect> {
    state.mode = Mode::Author;
    state.author = line.to_string();
    update(
        state,
        &Registry::builtin(),
        Action::Run(CommandId::new(command)),
    )
}

fn warns(state: &AppState) -> bool {
    state.status_line(&registry()).warning
}

/// Answers the one job in `effects` with its own expression, `note` and `warning`.
fn answer(state: &mut AppState, effects: &[Effect], note: Option<&str>, warning: Option<&str>) {
    let [Effect::RunEngine(_, request)] = effects else {
        panic!("expected one engine job: {effects:?}");
    };
    let EngineOp::Simplify { expr, .. } = &request.op else {
        panic!("{:?}", request.op);
    };
    let reply = Ok(EngineOutput {
        results: vec![expr.clone()],
        note: note.map(str::to_string),
        warning: warning.map(str::to_string),
    });
    done(state, job(effects), reply);
}

#[test]
fn enter_appends_the_entry_and_warns() {
    let mut state = AppState::new();
    let effects = accept(&mut state, "author.accept", "x0+1");
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), SUBSCRIPT);
    assert!(warns(&state));
}

#[test]
fn the_next_line_clears_the_warning() {
    let mut state = AppState::new();
    accept(&mut state, "author.accept", "x0");
    accept(&mut state, "author.accept", "x_0");
    assert!(!status(&state).contains("subscript"), "{}", status(&state));
}

#[test]
fn a_line_that_does_not_parse_leaves_the_status_alone() {
    let mut state = AppState::new();
    accept(&mut state, "author.accept", "x0+");
    assert_eq!(state.session.entries().len(), 0);
    assert!(!status(&state).contains("subscript"), "{}", status(&state));
}

#[test]
fn an_engine_warning_is_added_to_the_parse_warning() {
    for (command, line) in [
        ("author.accept_simplify", "x0+1"),
        ("author.accept", "x0+1 ="),
    ] {
        let mut state = AppState::new();
        let effects = accept(&mut state, command, line);
        answer(&mut state, &effects, None, Some("engine warning"));
        assert_eq!(
            status(&state),
            format!("{SUBSCRIPT}; engine warning"),
            "{line}"
        );
        assert!(warns(&state), "{line}");
    }
}

#[test]
fn an_engine_note_or_a_silent_answer_keeps_the_parse_warning() {
    for note in [Some("engine note"), None] {
        let mut state = AppState::new();
        let effects = accept(&mut state, "author.accept_simplify", "x0+1");
        answer(&mut state, &effects, note, None);
        assert!(status(&state).starts_with(SUBSCRIPT), "{}", status(&state));
        assert!(warns(&state));
    }
}

#[test]
fn a_clean_line_shows_the_engine_message_alone() {
    let mut state = AppState::new();
    let effects = accept(&mut state, "author.accept_simplify", "x+1");
    answer(&mut state, &effects, None, Some("engine warning"));
    assert_eq!(status(&state), "engine warning");
}

const INDEX: &str = "`a_k` is one name, the same for every `k`";

#[test]
fn a_subscript_equal_to_the_index_warns_on_the_status_line() {
    let mut state = AppState::new();
    accept(&mut state, "author.accept", "sum(a_k x^k, k, 0, 2)");
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), INDEX);
    assert!(warns(&state));
}

#[test]
fn a_reference_to_a_warned_sum_does_not_repeat_its_warning() {
    let mut state = AppState::new();
    accept(&mut state, "author.accept", "sum(a_k, k, 1, 3)");
    accept(&mut state, "author.accept", "#1 + 1");
    assert_eq!(state.session.entries().len(), 2);
    assert!(!status(&state).contains(INDEX), "{}", status(&state));
}

#[test]
fn a_sum_typed_over_a_reference_warns() {
    let mut state = AppState::new();
    accept(&mut state, "author.accept", "a_k");
    accept(&mut state, "author.accept", "sum(#1, k, 1, 3)");
    assert_eq!(status(&state), INDEX);
}
