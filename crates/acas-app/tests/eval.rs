//! `akinocas --eval 'EXPR'`: parse the expression, simplify it in the engine worker and print the
//! canonical result on stdout — no window, no session file. Exit codes: 0 success, 1 engine
//! error or timeout, 2 parse error (clap usage errors also exit 2).

use std::process::{Command, Output};

/// Runs the built executable with `args` and returns its output.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_acas-app"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("utf-8 stdout")
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("utf-8 stderr")
}

#[test]
fn a_sum_is_simplified_to_canonical_text() {
    let out = run(&["--eval", "2x+3x"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "5*x\n");
}

#[test]
fn a_trig_identity_gives_one() {
    let out = run(&["--eval", "sin(x)^2+cos(x)^2"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "1\n");
}

#[test]
fn a_parse_error_exits_2_and_writes_to_stderr_only() {
    let out = run(&["--eval", "2+"]);
    assert_eq!(out.status.code(), Some(2), "stdout: {}", stdout(&out));
    assert!(out.stdout.is_empty());
    assert!(!stderr(&out).is_empty());
}

#[test]
fn an_entry_reference_without_a_session_is_a_parse_error() {
    let out = run(&["--eval", "#1 + 1"]);
    assert_eq!(out.status.code(), Some(2), "stdout: {}", stdout(&out));
    assert!(out.stdout.is_empty());
    assert!(!stderr(&out).is_empty());
}

#[test]
fn eval_and_a_file_argument_are_a_clap_error() {
    let out = run(&["--eval", "x", "session.acas"]);
    assert_eq!(out.status.code(), Some(2), "stdout: {}", stdout(&out));
    let err = stderr(&out);
    assert!(err.contains("Usage:"), "{err}");
}
