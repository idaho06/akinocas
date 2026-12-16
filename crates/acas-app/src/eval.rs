//! `akinocas --eval 'EXPR'`: the one-shot command line — parse the expression, simplify it in the
//! engine worker and print the canonical result on stdout; the engine's note and its warning
//! (`warning: …`) go to stderr.

use acas_engine::{
    CancelToken, Engine, EngineOp, EngineRequest, Env, EvalSettings, ProcessRunner, SimplifyOptions,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::print_canonical;

use crate::worker;

/// Runs `--eval`: the process exit code (0 success, 1 engine error or timeout, 2 parse error).
pub fn run(expr: &str) -> i32 {
    // No session, so the default context: empty entries, which makes `#n` a parse error.
    let expr = match parse(expr, &ParseContext::default()) {
        Ok(expr) => expr,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        env: Env::default(),
        settings: EvalSettings::default(),
        time_limit_ms: acas_mcp::DEFAULT_TIME_LIMIT_MS,
        order: acas_engine::EvalOrder::Whole,
    };
    // The engine runs in a worker process of this same executable, so a hang or a crash in it
    // is reported as an engine error instead of taking the command line down.
    let cmd = match worker::command() {
        Ok(cmd) => cmd,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut runner = match ProcessRunner::new(cmd) {
        Ok(runner) => runner,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    match runner.run(&request, &CancelToken::new()) {
        Ok(output) => {
            if let Some(note) = output.note {
                eprintln!("{note}");
            }
            if let Some(warning) = output.warning {
                eprintln!("warning: {warning}");
            }
            for result in &output.results {
                println!("{}", print_canonical(result));
            }
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
