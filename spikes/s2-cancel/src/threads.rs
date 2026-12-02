//! Sections 4–5: thread worker vs child-process worker — deadline, cancel, abandon/kill, leak, panic.

use crate::child::{self, Worker};
use crate::procinfo;
use crate::proto::{Req, Resp, exec};
use crate::slow::{bernoulli_job, modgcd_job, slow_flat, slow_growing};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug)]
enum TOutcome {
    Ok(Resp),
    Timeout,
    Cancelled,
    Panicked,
}

/// Thread pattern: every job gets its own thread (8 MiB stack, fresh Context). On timeout or cancel
/// the requester simply stops waiting: the thread is abandoned and runs on.
fn thread_run(req: Req, deadline: Duration, cancel: Option<&Receiver<()>>) -> (TOutcome, f64) {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let spawned = thread::Builder::new().stack_size(8 << 20).spawn(move || {
        let _ = tx.send(exec(&req));
    });
    if spawned.is_err() {
        return (TOutcome::Panicked, 0.0);
    }
    let slice = Duration::from_millis(5);
    loop {
        if let Some(c) = cancel
            && c.try_recv().is_ok()
        {
            return (TOutcome::Cancelled, 0.0);
        }
        let left = deadline.saturating_sub(start.elapsed());
        if left.is_zero() {
            return (
                TOutcome::Timeout,
                (start.elapsed() - deadline).as_secs_f64() * 1000.0,
            );
        }
        match rx.recv_timeout(left.min(slice)) {
            Ok(r) => return (TOutcome::Ok(r), 0.0),
            Err(RecvTimeoutError::Disconnected) => return (TOutcome::Panicked, 0.0),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// A 16 ms ticker thread standing in for the UI: records the worst oversleep.
struct Ticker {
    stop: Arc<AtomicBool>,
    worst_us: Arc<AtomicU64>,
}

impl Ticker {
    fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let worst_us = Arc::new(AtomicU64::new(0));
        let (s, w) = (stop.clone(), worst_us.clone());
        thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let t = Instant::now();
                thread::sleep(Duration::from_millis(16));
                let over = t
                    .elapsed()
                    .saturating_sub(Duration::from_millis(16))
                    .as_micros() as u64;
                w.fetch_max(over, Ordering::Relaxed);
            }
        });
        Ticker { stop, worst_us }
    }
    fn stop_ms(self) -> f64 {
        self.stop.store(true, Ordering::Relaxed);
        self.worst_us.load(Ordering::Relaxed) as f64 / 1000.0
    }
}

fn me() -> u32 {
    std::process::id()
}

fn quick_jobs_thread() -> String {
    let mut out = Vec::new();
    for (name, req) in [
        ("bernoulli", bernoulli_job()),
        ("modgcd", modgcd_job()),
        ("expand", Req::text("expand", "(x+y+1)^8")),
    ] {
        let t = Instant::now();
        let (o, _) = thread_run(req, Duration::from_secs(10), None);
        let ok = matches!(&o, TOutcome::Ok(r) if r.ok);
        out.push(format!(
            "{name} {:.1} ms{}",
            child::ms(t),
            if ok { "" } else { " FAILED" }
        ));
    }
    out.join(", ")
}

fn quick_jobs_child(w: &mut Worker) -> String {
    let mut out = Vec::new();
    for (name, req) in [
        ("bernoulli", bernoulli_job()),
        ("modgcd", modgcd_job()),
        ("expand", Req::text("expand", "(x+y+1)^8")),
    ] {
        let t = Instant::now();
        let (o, _) = w.run(req, Duration::from_secs(10), None);
        let ok = matches!(&o, child::Outcome::Ok(r) if r.ok);
        out.push(format!(
            "{name} {:.1} ms{}",
            child::ms(t),
            if ok { "" } else { " FAILED" }
        ));
    }
    out.join(", ")
}

fn cancel_after(ms: u64) -> Receiver<()> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(());
    });
    rx
}

/// Section 4 + 5 side by side.
pub fn scenarios() {
    println!("## 4–5. Thread worker vs child-process worker\n");
    println!(
        "Slow job: `simplify(sin(…x))` depth 8000 (CPU-bound, memory-flat). Quick jobs after the stop:"
    );
    println!(
        "Bernoulli-cache job (`tan` series), modular-gcd job (`factor x^24-1`), small expand.\n"
    );
    println!(
        "| scenario | model | outcome | requester late by | quick jobs right after (replacement worker) | UI ticker worst oversleep |"
    );
    println!("|---|---|---|---|---|---|");
    let threads0 = procinfo::threads(me()).unwrap_or(0);

    // A: deadline 1 s
    let tk = Ticker::start();
    let (o, late) = thread_run(slow_flat(), Duration::from_secs(1), None);
    let quick = quick_jobs_thread();
    println!(
        "| A deadline 1 s | thread | {o:?} | {late:.1} ms | {quick} | {:.1} ms |",
        tk.stop_ms()
    );
    let tk = Ticker::start();
    let mut w = Worker::spawn(None).expect("spawn");
    let (o, s) = w.run(slow_flat(), Duration::from_secs(1), None);
    let mut w2 = Worker::spawn(None).expect("spawn");
    let quick = quick_jobs_child(&mut w2);
    println!(
        "| A deadline 1 s | process | {} | {:.1} ms (+ kill {:.1} ms) | {quick} (incl. respawn) | {:.1} ms |",
        short(&o),
        s.late_ms,
        s.kill_ms,
        tk.stop_ms()
    );

    // B: cancel at 300 ms
    let tk = Ticker::start();
    let t = Instant::now();
    let c = cancel_after(300);
    let (o, _) = thread_run(slow_flat(), Duration::from_secs(30), Some(&c));
    let back = child::ms(t);
    let quick = quick_jobs_thread();
    println!(
        "| B cancel at 300 ms | thread | {o:?} | {:.1} ms | {quick} | {:.1} ms |",
        back - 300.0,
        tk.stop_ms()
    );
    let tk = Ticker::start();
    let mut w = Worker::spawn(None).expect("spawn");
    let t = Instant::now();
    let c = cancel_after(300);
    let (o, _) = w.run(slow_flat(), Duration::from_secs(30), Some(&c));
    let back = child::ms(t);
    let mut w2 = Worker::spawn(None).expect("spawn");
    let quick = quick_jobs_child(&mut w2);
    println!(
        "| B cancel at 300 ms | process | {} | {:.1} ms | {quick} (incl. respawn) | {:.1} ms |",
        short(&o),
        back - 300.0,
        tk.stop_ms()
    );

    // E: panic
    let (o, _) = thread_run(Req::text("panic", "0"), Duration::from_secs(5), None);
    let quick = quick_jobs_thread();
    println!(
        "| E panic in job | thread | {o:?} | - | {quick} (Bernoulli cache not poisoned?) | - |"
    );
    let mut w = Worker::spawn(None).expect("spawn");
    let (o, _) = w.run(Req::text("panic", "0"), Duration::from_secs(5), None);
    let quick = quick_jobs_child(&mut w);
    println!(
        "| E panic in job | process | {} | - | {quick} (same worker) | - |",
        short(&o)
    );
    println!();

    leak(threads0);
    growing();
}

fn short(o: &child::Outcome) -> String {
    match o {
        child::Outcome::Ok(r) if r.ok => "Ok".into(),
        child::Outcome::Ok(r) => format!("Err `{}`", r.out),
        child::Outcome::Timeout => "Timeout".into(),
        child::Outcome::Cancelled => "Cancelled".into(),
        child::Outcome::Crashed(c) => format!("Crashed ({c})"),
    }
}

/// D: abandon k slow threads; how long they live, what they cost, and how the app feels meanwhile.
fn leak(threads0: usize) {
    println!("### D. Abandoned threads (k slow jobs abandoned after 200 ms each)\n");
    println!(
        "| k | abandoned jobs lived (after abandon) | process CPU while they ran | peak RSS MiB | quick jobs meanwhile | UI ticker worst oversleep |"
    );
    println!("|---|---|---|---|---|---|");
    // wait for leftovers from A/B to finish so they do not skew the numbers
    let _ = wait_threads(threads0, Duration::from_secs(120));
    for k in [1usize, 2, 4, 8] {
        let tk = Ticker::start();
        thread::sleep(Duration::from_millis(50));
        let base = procinfo::threads(me()).unwrap_or(0); // includes the ticker
        for _ in 0..k {
            let _ = thread_run(slow_flat(), Duration::from_millis(200), None);
        }
        let abandoned_at = Instant::now();
        let cpu0 = procinfo::cpu_secs(me()).unwrap_or(0.0);
        let quick = quick_jobs_thread();
        let (lived, peak) = wait_threads(base, Duration::from_secs(120));
        let cpu = procinfo::cpu_secs(me()).unwrap_or(0.0) - cpu0;
        let wall = abandoned_at.elapsed().as_secs_f64();
        println!(
            "| {k} | {lived} | {:.0} % of one core ({cpu:.1} s CPU in {wall:.1} s) | {peak:.0} | {quick} | {:.1} ms |",
            100.0 * cpu / wall.max(0.001),
            tk.stop_ms()
        );
    }
    println!();
}

/// Waits until the thread count drops to `base`; returns (lifetime text, peak RSS MiB).
fn wait_threads(base: usize, max: Duration) -> (String, f64) {
    let t = Instant::now();
    let mut peak = 0.0f64;
    while t.elapsed() < max {
        peak = peak.max(procinfo::rss_mib(me()).unwrap_or(0.0));
        if procinfo::threads(me()).unwrap_or(0) <= base {
            return (format!("{:.1} s", t.elapsed().as_secs_f64()), peak);
        }
        thread::sleep(Duration::from_millis(100));
    }
    (
        format!("> {:.0} s (still running)", max.as_secs_f64()),
        peak,
    )
}

/// A memory-growing job abandoned on a thread vs killed in a child.
fn growing() {
    println!("### Memory-growing job (cyclic-5 system) stopped after 1 s\n");
    println!("| model | RSS at stop | RSS 5 s after stop | RSS 10 s after stop |");
    println!("|---|---|---|---|");
    let rss = || procinfo::rss_mib(me()).unwrap_or(0.0);
    let _ = thread_run(slow_growing(), Duration::from_secs(1), None);
    let r0 = rss();
    thread::sleep(Duration::from_secs(5));
    let r5 = rss();
    thread::sleep(Duration::from_secs(5));
    let r10 = rss();
    println!("| thread (abandoned, app process) | {r0:.0} MiB | {r5:.0} MiB | {r10:.0} MiB |");
    let mut w = Worker::spawn(None).expect("spawn");
    let pid = w.pid;
    let (_, s) = w.run(slow_growing(), Duration::from_secs(1), None);
    let after =
        procinfo::rss_mib(pid).map_or("process gone".to_string(), |m| format!("{m:.0} MiB"));
    println!(
        "| process (killed) | {:.0} MiB peak | {after} | {after} |",
        s.peak_rss_mib
    );
    println!();
}
