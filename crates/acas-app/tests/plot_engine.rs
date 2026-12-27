//! `plot.add` on expressions that cannot be drawn as written, run on the real engine: a
//! function defined as a derivative, called with an expression.

mod engine_jobs;
use engine_jobs::drain;

use acas_commands::{Action, AppState, CommandId, Registry, update};
use acas_engine::Engine;
use acas_expr::parser::{ParseContext, parse};
use acas_session::Provenance;
use acas_symplex::SymplexEngine;

/// The curves `P` adds for `text`, below the definition of `g` as the derivative of `x^3`.
fn curves_of(text: &str) -> Vec<String> {
    let mut engine = SymplexEngine::new();
    let registry = Registry::builtin().restricted_to(&engine.capabilities());
    let mut state = AppState::new();
    for line in ["g(x) := diff(x^3, x)", text] {
        let expr = parse(line, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(line.to_owned()), Provenance::Authored);
        state.highlight = Some(id);
    }
    let effects = update(
        &mut state,
        &registry,
        Action::Run(CommandId::new("plot.add")),
    );
    drain(&mut state, &registry, &mut engine, effects);
    state
        .session
        .curves()
        .iter()
        .map(|curve| acas_expr::print_canonical(&curve.expr))
        .collect()
}

fn canonical(text: &str) -> String {
    let expr = parse(text, &ParseContext::default()).expect("parses");
    acas_expr::print_canonical(&expr)
}

#[test]
fn a_derivative_function_of_an_expression_is_plotted() {
    for (text, curves) in [
        ("g(2x)", &["12x^2"][..]),
        ("g(x) + 1", &["3x^2 + 1"]),
        ("[g(2x), x, 1]", &["12x^2", "x", "1"]),
    ] {
        let expected: Vec<String> = curves.iter().map(|curve| canonical(curve)).collect();
        assert_eq!(curves_of(text), expected, "{text}");
    }
}
