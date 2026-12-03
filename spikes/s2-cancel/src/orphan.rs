//! Section 6: parent death — when the process that spawned a worker is killed hard, does the
//! worker exit, and how fast? `--middle` is the doomed parent: it spawns a worker, prints the
//! worker's pid as its only stdout line, then keeps the worker busy (spin job) or idle forever.
//! `--orphan` spawns such a middle, kills it, and polls the worker until it is gone.

use crate::child::{Worker, ms};
use crate::procinfo;
use crate::proto::Req;
use crate::{GIB, median};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const TRIES: usize = 5;
const POLL: Duration = Duration::from_millis(10);
const GONE_TIMEOUT: Duration = Duration::from_secs(5);

/// `--middle <busy|idle> <plain|cap>`: spawn a worker (memory-capped when `cap`), print its pid as
/// the only line on stdout, then keep it busy or idle forever. Never returns normally — this
/// process is meant to be killed hard by the `--orphan` run.
pub fn middle(state: &str, cap: &str) -> ! {
    let mem_limit = if cap == "cap" { Some(2 * GIB) } else { None };
    let mut w = match Worker::spawn(mem_limit) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("middle: cannot spawn worker: {e}");
            std::process::exit(1);
        }
    };
    println!("{}", w.pid);
    let _ = std::io::stdout().flush();
    if state == "idle" {
        loop {
            thread::sleep(Duration::from_secs(60));
        }
    }
    let _ = w.run(
        Req::text("spin", "0").n(60_000),
        Duration::from_secs(120),
        None,
    );
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}

/// Section 6: for every worker state x memory cap, spawn a `--middle`, kill it hard and measure
/// how long the worker it spawned takes to exit.
pub fn orphan() {
    println!("## 6. Parent death: does the worker exit when its parent is killed?\n");
    println!(
        "Each try spawns a `--middle <state> <cap>` process that spawns a worker and prints its pid; \
         after a short warm-up the middle is killed hard (SIGKILL on Linux, TerminateProcess on \
         Windows) and the worker is polled every 10 ms for up to 5 s. The worker's own die-with-parent \
         path is stdin EOF (its reader thread exits the process); with a memory cap on Windows the \
         Job Object's kill-on-close fires as well.\n"
    );
    println!(
        "| worker | memory cap | exited (of {TRIES}) | time to exit, median | max | left over |"
    );
    println!("|---|---|---|---|---|---|");
    let mut notes = Vec::new();
    for state in ["idle", "busy"] {
        for cap in ["plain", "cap"] {
            let mut times = Vec::new();
            let mut left_over = 0usize;
            let mut errors = 0usize;
            let mut not_running = 0usize;
            for _ in 0..TRIES {
                match one_try(state, cap) {
                    Verdict::Exited(t) => times.push(t),
                    Verdict::LeftOver => left_over += 1,
                    Verdict::Error => errors += 1,
                    Verdict::NotRunning => not_running += 1,
                }
            }
            let cap_col = match cap {
                "cap" => {
                    if cfg!(target_os = "linux") {
                        "prlimit (Linux)"
                    } else {
                        "Job Object, kill-on-close (Windows)"
                    }
                }
                _ => "none",
            };
            let exited = times.len();
            let (med, max) = if times.is_empty() {
                ("-".to_string(), "-".to_string())
            } else {
                let max = times.iter().copied().max_by(f64::total_cmp).unwrap_or(0.0);
                (format!("{:.1} ms", median(times)), format!("{max:.1} ms"))
            };
            println!("| {state} | {cap_col} | {exited} | {med} | {max} | {left_over} |");
            if errors > 0 || not_running > 0 {
                notes.push(format!(
                    "{state}/{cap}: {errors} error(s), {not_running} worker-not-running"
                ));
            }
        }
    }
    println!();
    for n in notes {
        println!("note: {n}");
    }
}

/// What happened to the worker in one try.
enum Verdict {
    /// Gone within the timeout; time from the kill in ms.
    Exited(f64),
    /// Still alive after the timeout; force-killed so nothing lingers.
    LeftOver,
    /// The middle could not be spawned or its pid line read/parsed.
    Error,
    /// The worker was already gone before the middle was killed.
    NotRunning,
}

/// One try: a middle spawns the worker, we kill the middle hard, then watch the worker.
fn one_try(state: &str, cap: &str) -> Verdict {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(_) => return Verdict::Error,
    };
    let mut middle = match Command::new(&exe)
        .arg("--middle")
        .arg(state)
        .arg(cap)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return Verdict::Error,
    };
    let worker_pid = match read_worker_pid(&mut middle) {
        Some(pid) => pid,
        None => {
            reap(&mut middle);
            return Verdict::Error;
        }
    };
    // let the worker get into its state: spin job running (busy) or just alive (idle)
    thread::sleep(Duration::from_millis(if state == "busy" {
        300
    } else {
        100
    }));
    if procinfo::cpu_secs(worker_pid).is_none() {
        reap(&mut middle);
        return Verdict::NotRunning;
    }
    let t = Instant::now();
    let _ = middle.kill();
    let _ = middle.wait();
    loop {
        if procinfo::cpu_secs(worker_pid).is_none() {
            return Verdict::Exited(ms(t));
        }
        if t.elapsed() >= GONE_TIMEOUT {
            force_kill(worker_pid);
            return Verdict::LeftOver;
        }
        thread::sleep(POLL);
    }
}

/// The middle prints the worker pid as its first (and only) stdout line.
fn read_worker_pid(middle: &mut Child) -> Option<u32> {
    let stdout = middle.stdout.take()?;
    let line = BufReader::new(stdout).lines().next()?.ok()?;
    line.trim().parse().ok()
}

fn reap(middle: &mut Child) {
    let _ = middle.kill();
    let _ = middle.wait();
}

/// Last resort so no worker lingers when it survives its parent.
#[cfg(target_os = "linux")]
fn force_kill(pid: u32) {
    let pid = pid.to_string();
    let _ = Command::new("kill").args(["-9", pid.as_str()]).status();
}

#[cfg(windows)]
fn force_kill(pid: u32) {
    let pid = pid.to_string();
    let _ = Command::new("taskkill")
        .args(["/F", "/PID", pid.as_str()])
        .status();
}
