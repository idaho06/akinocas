//! Sections 2–3: slow-input ladder (`--ladder`) and pathological typed inputs. Every input runs in a
//! fresh memory-capped child process, so nothing here can hang or exhaust the parent.

use crate::child::{Outcome, Stop, Worker};
use crate::proto::Req;
use std::time::Duration;
use symplex::tree::ExprTree;

const GIB: u64 = 1 << 30;
const CAP: u64 = 2 * GIB;

fn row(label: &str, req: Req, deadline: Duration, stack_mb: Option<usize>) -> (Outcome, Stop) {
    let mut w = Worker::spawn_with(Some(CAP), stack_mb).expect("spawn worker");
    let (o, s) = w.run(req, deadline, None);
    let (res, conv, op, size) = match &o {
        Outcome::Ok(r) if r.ok => (
            format!("Ok `{}`", r.out.replace('|', "\\|")),
            format!("{:.1}", r.convert_ms),
            format!("{:.1}", r.op_ms),
            format!(
                "{} chars / {} B json ({:.1} ms)",
                r.out_len, r.json_bytes, r.ser_ms
            ),
        ),
        Outcome::Ok(r) => (
            format!("Err `{}`", r.out.replace('|', "\\|")),
            format!("{:.1}", r.convert_ms),
            format!("{:.1}", r.op_ms),
            "-".into(),
        ),
        Outcome::Timeout => ("**Timeout**".into(), "-".into(), "-".into(), "-".into()),
        Outcome::Cancelled => ("Cancelled".into(), "-".into(), "-".into(), "-".into()),
        Outcome::Crashed(c) => (
            format!("**Crashed** ({c})"),
            "-".into(),
            "-".into(),
            "-".into(),
        ),
    };
    println!(
        "| {label} | {res} | {conv} | {op} | {:.0} | {:.0} | {size} |",
        s.wall_ms, s.peak_rss_mib
    );
    (o, s)
}

fn header() {
    println!("| input | result | convert ms | op ms | wall ms | peak RSS MiB | result size |");
    println!("|---|---|---|---|---|---|---|");
}

/// Section 2 (`--ladder`): grow each family until one rung exceeds 3 s, times out or crashes.
pub fn ladder() {
    println!(
        "## 2. Slow-input ladder (each rung: fresh child, 2 GiB cap, 10 s deadline; family stops at first rung > 3 s)\n"
    );
    header();
    let deadline = Duration::from_secs(10);
    let families: Vec<(&str, Vec<Req>)> = vec![
        (
            "expand",
            [10, 20, 30, 40, 60, 80, 120]
                .iter()
                .map(|n| Req::text("expand", &format!("(x+y+z+w+1)^{n}")))
                .collect(),
        ),
        (
            "expand_factor",
            [5, 10, 15, 20, 30, 40]
                .iter()
                .map(|n| Req::text("expand_factor", &format!("(x+y+1)^{n}*(x-y+2)^{n}*(x*y+3)")))
                .collect(),
        ),
        (
            "integrate",
            [5, 7, 9, 11, 13, 17, 21]
                .iter()
                .map(|n| Req::text("integrate", &format!("1/(x^{n}+x+1)")))
                .collect(),
        ),
        (
            "simplify",
            [10, 20, 40, 60, 80, 120]
                .iter()
                .map(|n| Req::text("simplify", &format!("((x+y)^{n}-(x-y)^{n})/y")))
                .collect(),
        ),
        (
            "system",
            [3, 4, 5, 6]
                .iter()
                .map(|n| Req::text("system", &cyclic(*n)).var(&vars(*n)))
                .collect(),
        ),
        (
            "eval_decimal pi",
            [1_000u64, 5_000, 10_000, 20_000]
                .iter()
                .map(|n| Req::text("eval_decimal", "pi").n(*n))
                .collect(),
        ),
        (
            "solve",
            [8, 12, 16, 20]
                .iter()
                .map(|n| Req::text("solve", &format!("x^{n}-{n}*x^3+x-7")))
                .collect(),
        ),
    ];
    for (name, rungs) in families {
        for req in rungs {
            let label = format!(
                "{name}: `{}`{}",
                req.text.clone().unwrap_or_default(),
                req.n.map_or(String::new(), |n| format!(" n={n}"))
            );
            let (o, s) = row(&label, req, deadline, None);
            if !matches!(o, Outcome::Ok(_)) || s.wall_ms > 3000.0 {
                break;
            }
        }
    }
    println!();
}

fn cyclic(n: usize) -> String {
    let v: Vec<String> = (1..=n).map(|i| format!("x{i}")).collect();
    let mut eqs = Vec::new();
    for k in 1..n {
        let terms: Vec<String> = (0..n)
            .map(|i| {
                (0..k)
                    .map(|j| v[(i + j) % n].clone())
                    .collect::<Vec<_>>()
                    .join("*")
            })
            .collect();
        eqs.push(terms.join("+"));
    }
    eqs.push(format!("{}-1", v.join("*")));
    eqs.join(";")
}

fn vars(n: usize) -> String {
    (1..=n)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn nested_sin_tree(depth: usize) -> ExprTree {
    let mut t = ExprTree::Symbol { name: "x".into() };
    for _ in 0..depth {
        t = ExprTree::Sin { arg: Box::new(t) };
    }
    t
}

fn nested_sin_text(depth: usize) -> String {
    format!("{}x{}", "sin(".repeat(depth), ")".repeat(depth))
}

fn nested_square_text(depth: usize) -> String {
    let mut s = "x".to_string();
    for _ in 0..depth {
        s = format!("({s}+1)^2");
    }
    s
}

/// Section 3: inputs a user might really type, plus deep nesting.
pub fn pathological() {
    println!("## 3. Pathological typed inputs (fresh child each, 2 GiB cap, 10 s deadline)\n");
    let d = Duration::from_secs(10);
    println!(
        "### 3a. Huge numbers — `convert` = parse/from_tree only (symplex evaluates eagerly)\n"
    );
    header();
    for text in [
        "9^9^9",
        "2^(10^8)",
        "10^(10^6)",
        "2^1000",
        "2^1001",
        "100000!",
        "1000!",
        "(10^6)!",
    ] {
        row(
            &format!("convert `{text}`"),
            Req::text("convert", text),
            d,
            None,
        );
    }
    for text in ["9^9^9", "100000!", "2^(10^8)"] {
        row(
            &format!("simplify `{text}`"),
            Req::text("simplify", text),
            d,
            None,
        );
        row(
            &format!("eval_decimal(30) `{text}`"),
            Req::text("eval_decimal", text).n(30),
            d,
            None,
        );
    }
    row(
        "expand `(x+y+z+1)^30` (huge but fast result)",
        Req::text("expand", "(x+y+z+1)^30"),
        d,
        None,
    );
    println!();

    println!("### 3b. Deep nesting (default 8 MiB job stack unless stated)\n");
    header();
    for depth in [1_000, 10_000, 100_000] {
        row(
            &format!("parse+convert `sin(sin(…x))` depth {depth}"),
            Req::text("convert", &nested_sin_text(depth)),
            d,
            None,
        );
    }
    for depth in [100, 1_000, 10_000, 100_000] {
        let mut req = Req::text("convert", "");
        req.text = None;
        req.tree = Some(nested_sin_tree(depth));
        row(
            &format!("JSON tree → from_tree, depth {depth}"),
            req,
            d,
            None,
        );
    }
    for depth in [1_000, 10_000, 100_000] {
        for op in [
            "deep_convert",
            "deep_totree",
            "deep_display",
            "deep_simplify",
            "deep_diff",
        ] {
            row(
                &format!("in-job tree `sin(…x)` depth {depth}: {op}"),
                Req::text(op, "").n(depth),
                d,
                None,
            );
        }
        row(
            &format!("in-job tree depth {depth}: deep_simplify, 512 MiB stack"),
            Req::text("deep_simplify", "").n(depth),
            d,
            Some(512),
        );
    }
    row(
        "in-job tree depth 100000: deep_totree, 512 MiB stack",
        Req::text("deep_totree", "").n(100_000),
        d,
        Some(512),
    );
    for depth in [1_500, 2_000, 3_000] {
        row(
            &format!("in-job tree depth {depth}: deep_simplify (memory-flat candidate)"),
            Req::text("deep_simplify", "").n(depth),
            Duration::from_secs(30),
            None,
        );
    }
    for depth in [5, 8, 10, 12] {
        row(
            &format!("expand `((x+1)^2+1)^2…` depth {depth}"),
            Req::text("expand", &nested_square_text(depth)),
            d,
            None,
        );
    }
    println!();
}

// ---- inputs pinned from the ladder and section 3, used by the thread/process scenarios ----

/// Real symplex job, CPU-bound and memory-flat (~10–15 MiB); simplify of `sin(…x)` depth 8000
/// (depth 3000 takes ~1 s, depth 10000 > 10 s).
pub fn slow_flat() -> Req {
    Req::text("deep_simplify", "").n(8_000)
}

/// Real symplex job that does not finish within 10 s and grows memory (~25 MiB/s):
/// cyclic-5 polynomial system.
pub fn slow_growing() -> Req {
    Req::text("system", &cyclic(5)).var(&vars(5))
}

/// Uses symplex's global Bernoulli cache (tan series).
pub fn bernoulli_job() -> Req {
    Req::text("series", "tan(x)").n(40)
}

/// Polynomial gcd / factoring path (modular gcd prime cache).
pub fn modgcd_job() -> Req {
    Req::text("factor_all", "x^24-1")
}
