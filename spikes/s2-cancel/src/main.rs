//! Spike S2: engine execution — time limits, cancellation, thread vs child process. Throwaway code.
#![allow(dead_code)] // helpers are shared by sections added step by step

mod child;
mod orphan;
mod procinfo;
mod proto;
mod slow;
mod threads;

use child::{Outcome, Worker, ms};
use proto::Req;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const GIB: u64 = 1 << 30;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--worker") {
        child::worker_main();
    }
    if let Some(i) = args.iter().position(|a| a == "--middle") {
        let state = args.get(i + 1).map_or("busy", String::as_str);
        let cap = args.get(i + 2).map_or("plain", String::as_str);
        orphan::middle(state, cap);
    }
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    println!(
        "# Spike S2 — symplex 0.60.1 ({profile} build, {} CPUs)\n",
        thread::available_parallelism().map_or(0, |n| n.get())
    );
    if args.iter().any(|a| a == "--ladder") {
        slow::ladder();
    } else if args.iter().any(|a| a == "--pathological") {
        slow::pathological();
    } else if args.iter().any(|a| a == "--orphan") {
        orphan::orphan();
    } else {
        child_basics();
        threads::scenarios();
    }
    std::process::exit(0);
}

fn outcome(o: &Outcome) -> String {
    match o {
        Outcome::Ok(r) if r.ok => format!("Ok `{}`", r.out),
        Outcome::Ok(r) => format!("Err `{}`", r.out),
        Outcome::Timeout => "Timeout".into(),
        Outcome::Cancelled => "Cancelled".into(),
        Outcome::Crashed(s) => format!("Crashed ({s})"),
    }
}

pub(crate) fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Section 1: the child-process worker itself.
fn child_basics() {
    println!("## 1. Child-process worker basics\n");
    let cap = Some(2 * GIB);

    // cold start: spawn + first tiny job
    let mut cold = Vec::new();
    let mut comm = String::new();
    for _ in 0..5 {
        let t = Instant::now();
        let mut w = Worker::spawn(cap).expect("spawn");
        let (o, _) = w.run(Req::text("simplify", "x+x"), Duration::from_secs(10), None);
        #[cfg(target_os = "linux")]
        {
            comm = std::fs::read_to_string(format!("/proc/{}/comm", w.pid))
                .unwrap_or_default()
                .trim()
                .to_string();
        }
        #[cfg(not(target_os = "linux"))]
        {
            comm = "n/a".into();
        }
        assert!(matches!(o, Outcome::Ok(_)), "{o:?}");
        cold.push(ms(t));
    }
    // warm per-request cost vs in-process
    let mut w = Worker::spawn(cap).expect("spawn");
    let _ = w.run(Req::text("simplify", "x+x"), Duration::from_secs(10), None);
    let n = 200;
    let t = Instant::now();
    for i in 0..n {
        let (o, _) = w.run(
            Req::text("expand", &format!("(x+{i})^3")),
            Duration::from_secs(10),
            None,
        );
        assert!(matches!(o, Outcome::Ok(_)));
    }
    let warm = ms(t) / n as f64;
    let t = Instant::now();
    for i in 0..n {
        let _ = proto::exec(&Req::text("expand", &format!("(x+{i})^3")));
    }
    let inproc = ms(t) / n as f64;
    println!("| measurement | value |");
    println!("|---|---|");
    println!("| process behind `prlimit` wrapper after first job (/proc/pid/comm) | `{comm}` |");
    println!(
        "| cold: spawn + first job, median of 5 | {:.1} ms (min {:.1}) |",
        median(cold.clone()),
        cold.iter().cloned().fold(f64::MAX, f64::min)
    );
    println!("| warm: per small request, child (avg of {n}) | {warm:.3} ms |");
    println!("| same request in-process (avg of {n}) | {inproc:.3} ms |");
    println!();

    println!("| scenario | outcome | requester late by | kill+reap | process gone after? |");
    println!("|---|---|---|---|---|");
    // deadline
    let mut w = Worker::spawn(cap).expect("spawn");
    let pid = w.pid;
    let (o, s) = w.run(
        Req::text("spin", "0").n(10_000),
        Duration::from_millis(300),
        None,
    );
    let gone = procinfo::cpu_secs(pid).is_none();
    println!(
        "| spin 10 s, deadline 300 ms | {} | {:.1} ms | {:.1} ms | {gone} |",
        outcome(&o),
        s.late_ms,
        s.kill_ms
    );
    // cancel from another thread at 300 ms
    let mut w = Worker::spawn(cap).expect("spawn");
    let pid = w.pid;
    let (ctx, crx) = mpsc::channel();
    let sent = Instant::now();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        let _ = ctx.send(());
    });
    let (o, s) = w.run(
        Req::text("spin", "0").n(10_000),
        Duration::from_secs(30),
        Some(&crx),
    );
    let total = ms(sent);
    let gone = procinfo::cpu_secs(pid).is_none();
    println!(
        "| spin 10 s, cancel at 300 ms | {} | {:.1} ms (returned at {total:.0} ms) | {:.1} ms | {gone} |",
        outcome(&o),
        total - 300.0 - s.kill_ms,
        s.kill_ms
    );
    // memory cap
    let mut w = Worker::spawn(Some(GIB)).expect("spawn");
    let (o, _) = w.run(
        Req::text("alloc", "0").n(2048),
        Duration::from_secs(30),
        None,
    );
    println!(
        "| allocate 2 GiB under a 1 GiB cap | {} | - | - | - |",
        outcome(&o)
    );
    // panic
    let mut w = Worker::spawn(cap).expect("spawn");
    let (o, _) = w.run(Req::text("panic", "0"), Duration::from_secs(10), None);
    println!(
        "| panic in job (job thread inside the child) | {} | - | - | - |",
        outcome(&o)
    );
    println!();
}
