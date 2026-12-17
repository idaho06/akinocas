//! The main thread's stack budget: the app parses, lays out and simplifies on the UI thread, so
//! the deepest input the parser accepts (`MAX_DEPTH`) must get through the whole pipeline
//! within [`MAIN_STACK_BYTES`]. On Windows the main thread has only 1 MiB unless the linker is
//! told otherwise; there a 2 MiB test thread overflows in debug at depth 100.

use acas_app::MAIN_STACK_BYTES;
use acas_engine::{CancelToken, Engine, EngineOp, EngineRequest};
use acas_expr::NumberStyle;
use acas_expr::parser::{MAX_DEPTH, ParseContext, parse};
use acas_render::{LoadedFont, MathFont, render};
use acas_symplex::SymplexEngine;

/// `n` nested copies of `open`…`close` around `x`.
fn nested(open: &str, close: &str, n: usize) -> String {
    format!("{}x{}", open.repeat(n), close.repeat(n))
}

/// The deepest inputs of each nesting kind.
fn deepest_inputs() -> Vec<String> {
    vec![
        nested("sin(", ")", MAX_DEPTH),
        nested("(", ")", MAX_DEPTH),
        format!("x{}", "^x".repeat(MAX_DEPTH)),
    ]
}

/// Parses, lays out and simplifies `text` like the app does.
fn pipeline(text: &str) {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let font = LoadedFont::new(MathFont::default()).expect("bundled font");
    render(&expr, None, &font, 22.0, &NumberStyle::default()).expect("layout");
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: Default::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 10_000,
        order: acas_engine::EvalOrder::Whole,
    };
    // An engine error is fine here; only a stack overflow is not.
    let _ = SymplexEngine::new().run(&request, &CancelToken::new());
}

#[test]
fn the_main_stack_is_at_least_8_mib() {
    const { assert!(MAIN_STACK_BYTES >= 8 * 1024 * 1024) };
}

#[test]
fn the_deepest_input_fits_the_main_stack() {
    for text in deepest_inputs() {
        std::thread::Builder::new()
            .stack_size(MAIN_STACK_BYTES)
            .spawn(move || pipeline(&text))
            .expect("spawn")
            .join()
            .expect("the pipeline panicked");
    }
}
