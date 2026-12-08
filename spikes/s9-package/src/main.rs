//! Spike S9 (P9.3a): does a `windows_subsystem = "windows"` exe still talk to a child copy of
//! itself over piped stdin/stdout, as acas-app's `--engine-worker` does, with stderr inherited
//! (no console to inherit)? The parent writes its findings to `s9-report.txt` beside the exe,
//! because a GUI-subsystem process has no console to print to.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn worker() -> i32 {
    // Writing to an inherited stderr that is no console must not fail the worker.
    eprintln!("worker: stderr line");
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { return 2 };
        if line == "panic" {
            panic!("worker panic on purpose");
        }
        if writeln!(out, "echo {line}").and_then(|()| out.flush()).is_err() {
            return 3;
        }
    }
    0
}

fn round_trip(report: &mut Vec<String>, request: &str) {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return report.push(format!("current_exe: {e}")),
    };
    let child = Command::new(exe)
        .arg("--engine-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(e) => return report.push(format!("spawn: {e}")),
    };
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return report.push("no pipes".into());
    };
    let start = std::time::Instant::now();
    let sent = writeln!(stdin, "{request}").and_then(|()| stdin.flush());
    let mut reply = String::new();
    let read = BufReader::new(stdout).read_line(&mut reply);
    drop(stdin);
    let status = child.wait();
    report.push(format!(
        "request {request:?}: sent {sent:?}, read {read:?}, reply {:?}, exit {status:?}, {:?}",
        reply.trim_end(),
        start.elapsed()
    ));
}

fn main() {
    if std::env::args().any(|a| a == "--engine-worker") {
        std::process::exit(worker());
    }
    let mut report = vec![format!("subsystem windows: {}", cfg!(windows))];
    round_trip(&mut report, "hello");
    round_trip(&mut report, "panic");
    let path = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("s9-report.txt")))
        .unwrap_or_else(|| "s9-report.txt".into());
    let _ = std::fs::write(path, report.join("\n") + "\n");
}
