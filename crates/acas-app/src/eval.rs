//! `akinocas --eval 'EXPR'`: the one-shot command line — parse the expression, simplify it in the
//! engine worker and print the canonical result on stdout.

/// Runs `--eval`: the process exit code (0 success, 1 engine error or timeout, 2 parse error).
pub fn run(_expr: &str) -> i32 {
    todo!()
}
