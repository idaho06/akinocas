//! Spike S6: symplex relations, zero test and command options. Throwaway code.
//!
//! Reuses the S1 AST and converter (no copy).

#![allow(dead_code)]

#[path = "../../s1-symplex/src/ast.rs"]
mod ast;
#[path = "../../s1-symplex/src/convert.rs"]
mod convert;

mod options;
mod relations;
mod zero;

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use symplex::prelude::Context;

const TIMEOUT: Duration = Duration::from_secs(5);

/// Runs `f` on its own thread with its own `Context`; only strings cross the channel.
/// Returns the cells and the elapsed time (or TIMEOUT / PANIC cells).
pub fn run(
    width: usize,
    f: impl FnOnce(&Context) -> Vec<String> + Send + 'static,
) -> (Vec<String>, String) {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    thread::spawn(move || {
        let ctx = Context::new();
        let _ = tx.send(f(&ctx));
    });
    let fill = |s: &str| vec![s.to_string(); width];
    match rx.recv_timeout(TIMEOUT) {
        Ok(cells) => (cells, format!("{}", start.elapsed().as_millis())),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            (fill("TIMEOUT"), format!(">{}", TIMEOUT.as_millis()))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            (fill("PANIC"), format!("{}", start.elapsed().as_millis()))
        }
    }
}

/// Markdown cell: code span, with `|` escaped.
pub fn code(s: &str) -> String {
    format!("`{}`", s.replace('|', "\\|"))
}

fn main() {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    println!("# Spike S6 — symplex 0.60.1 relations, zero test, options ({profile} build)\n");
    relations::section();
    zero::section();
    options::section();
    // abandoned worker threads must not keep the process alive
    std::process::exit(0);
}
