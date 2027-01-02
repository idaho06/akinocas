//! Helpers shared by the symplex engine's integration tests: parsing, running one request on a
//! fresh engine, reading a golden fixture and rendering a single-result response as text. Each
//! test file uses only some of them.
#![allow(dead_code)]

use acas_engine::{
    CancelToken, Engine, EngineOp, EngineOutput, EngineRequest, EngineResponse, EvalSettings,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use acas_symplex::SymplexEngine;

/// Parses `text` in the default parse context, panicking with the text on error.
pub fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// A request for `op` with an empty environment, the given settings and a 30 s time limit.
pub fn request(op: EngineOp, settings: EvalSettings) -> EngineRequest {
    EngineRequest {
        op,
        env: Default::default(),
        settings,
        time_limit_ms: 30_000,
        order: acas_engine::EvalOrder::Whole,
    }
}

/// Runs `op` with `settings` on a fresh symplex engine.
pub fn run(op: EngineOp, settings: EvalSettings) -> EngineResponse {
    SymplexEngine::new().run(&request(op, settings), &CancelToken::new())
}

/// Runs `op` with the default settings on a fresh symplex engine.
pub fn run_default(op: EngineOp) -> EngineResponse {
    run(op, Default::default())
}

/// The non-empty, non-`#` lines of a golden fixture, each split once at `==>` into its trimmed
/// `(left, expected)` pair.
pub fn golden_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (left, expected) = l.split_once("==>").expect("`… ==> expected`");
            (left.trim().to_string(), expected.trim().to_string())
        })
        .collect()
}

/// The canonical text of a single result with no note, else the response's debug text.
pub fn canonical_one(response: EngineResponse) -> String {
    match response {
        Ok(EngineOutput {
            results,
            note: None,
            warning: None,
        }) if results.len() == 1 => print_canonical(&results[0]),
        other => format!("{other:?}"),
    }
}

/// Like [`canonical_one`], accepting a warning whose every part starts with one of `expected`.
pub fn canonical_warned(response: EngineResponse, expected: &[&str]) -> String {
    match response {
        Ok(EngineOutput {
            results,
            note: None,
            warning,
        }) if results.len() == 1
            && warning.iter().all(|warning| {
                warning
                    .split("; ")
                    .all(|part| expected.iter().any(|start| part.starts_with(start)))
            }) =>
        {
            print_canonical(&results[0])
        }
        other => format!("{other:?}"),
    }
}

/// The starts of the warnings for an unbounded and for an undefined result.
pub const SPECIAL_VALUES: [&str; 2] = ["`±∞`", "`?`"];

/// `base` with `assumptions`, each written as a declaration.
pub fn declared(base: EvalSettings, assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| acas_engine::Assumption::parse(text).expect("assumption"))
            .collect(),
        ..base
    }
}

/// The results as canonical texts, then the note, then the warning.
pub type Answer = (Vec<String>, Option<String>, Option<String>);

/// The [`Answer`] to `op` under `settings`.
pub fn answer(op: EngineOp, settings: EvalSettings) -> Answer {
    let shown = format!("{op:?}");
    let output = run(op, settings).unwrap_or_else(|error| panic!("{shown}: {error:?}"));
    (
        output.results.iter().map(print_canonical).collect(),
        output.note.map(String::from),
        output.warning.map(String::from),
    )
}

/// The declarations that make `n` a positive integer.
#[allow(dead_code)]
pub const POSITIVE_N: [&str; 2] = ["n integer", "n > 0"];

/// The one result of a response that shows its input back unsolved, and warns that it does.
pub fn echoed(response: EngineResponse) -> String {
    let output = response.expect("an echo");
    let warning = String::from(output.warning.unwrap_or_default());
    assert!(warning.starts_with("could not solve"), "{warning:?}");
    assert_eq!(output.results.len(), 1, "{:?}", output.results);
    print_canonical(&output.results[0])
}
