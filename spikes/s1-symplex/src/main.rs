//! Spike S1: symplex round trip and capability probe. Throwaway code.

mod ast;
mod convert;
mod corpus;
mod probes;

use convert::{Engine, from_tree, has_opaque, to_engine};
use std::panic::{AssertUnwindSafe, catch_unwind};
use symplex::context::Context;
use symplex::matrix::Matrix;

fn main() {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    println!("# Spike S1 — symplex 0.60.1 ({profile} build)\n");
    round_trip();
    parse_direction();
    probes::capabilities();
    probes::numbers();
    probes::hard();
    probes::definitions();
    // abandoned worker threads must not keep the process alive
    std::process::exit(0);
}

/// Result of one scalar round trip.
struct Trip {
    symplex: String,
    back: String,
    from_tree_canonicalizes: bool,
    class: &'static str,
}

fn scalar_trip(ctx: &Context, e: &ast::Expr, t0: &symplex::tree::ExprTree) -> Trip {
    let x = ctx.from_tree(t0);
    let t_back = x.to_tree();
    let e1 = from_tree(&t_back);
    let class = if has_opaque(&e1) {
        "opaque"
    } else if &e1 == e {
        "exact"
    } else {
        match to_engine(&e1) {
            Ok(Engine::Scalar(t1)) if ctx.from_tree(&t1) == x => "canonicalized",
            _ => "LOSSY",
        }
    };
    Trip {
        symplex: format!("{x}"),
        back: format!("{e1}"),
        from_tree_canonicalizes: t_back != *t0,
        class,
    }
}

fn round_trip() {
    println!("## 1. Round trip: our AST -> ExprTree -> Ex -> ExprTree -> our AST\n");
    println!("| group | input | symplex Display | back to our AST | from_tree canon.? | class |");
    println!("|---|---|---|---|---|---|");
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for item in corpus::corpus() {
        let ctx = Context::new();
        let row = catch_unwind(AssertUnwindSafe(|| match to_engine(&item.expr) {
            Err(u) => ("—".to_string(), u.0, "-".to_string(), "unsupported"),
            Ok(Engine::Scalar(t0)) => {
                let t = scalar_trip(&ctx, &item.expr, &t0);
                let canon = if t.from_tree_canonicalizes {
                    "yes"
                } else {
                    "no"
                };
                (t.symplex, t.back, canon.to_string(), t.class)
            }
            Ok(Engine::Matrix(rows)) => {
                let ex_rows: Vec<Vec<_>> = rows
                    .iter()
                    .map(|r| r.iter().map(|t| ctx.from_tree(t)).collect())
                    .collect();
                let fix = rows.iter().flatten().all(|t| {
                    match to_engine(&from_tree(&ctx.from_tree(t).to_tree())) {
                        Ok(Engine::Scalar(t1)) => ctx.from_tree(&t1) == ctx.from_tree(t),
                        _ => false,
                    }
                });
                let shown = match Matrix::new(ex_rows) {
                    Ok(m) => format!("{m}")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                    Err(e) => format!("Matrix::new error: {e}"),
                };
                let class = if fix { "exact (entrywise)" } else { "LOSSY" };
                (shown, "(matrix)".to_string(), "-".to_string(), class)
            }
        }));
        let (sx, back, canon, class) =
            row.unwrap_or_else(|_| ("PANIC".into(), "PANIC".into(), "-".into(), "PANIC"));
        *counts.entry(class).or_default() += 1;
        println!(
            "| {} | `{}` | `{}` | `{}` | {} | **{}** |",
            item.group,
            item.text,
            sx.replace('|', "\\|"),
            back.replace('|', "\\|"),
            canon,
            class
        );
    }
    println!("\nSummary: {counts:?}\n");
}

/// Direction A on symplex's own parser output: Ex -> our AST -> Ex must give the same Ex.
fn parse_direction() {
    println!("## 1b. symplex-produced expressions -> our AST -> Ex\n");
    println!("| symplex input | Ex | our AST | Ex equal after trip? |");
    println!("|---|---|---|---|");
    let inputs = [
        "x^2 - 2*x/3 + 1",
        "sin(x)/cos(x)",
        "sqrt(8)*x",
        "exp(-x^2)",
        "(a+b)^(-2)",
        "2*pi*I",
        "x - y - z",
        "1/(1+1/x)",
    ];
    for s in inputs {
        let ctx = Context::new();
        let Ok(x) = symplex::parse::parse(&ctx, s) else {
            println!("| `{s}` | parse error | - | - |");
            continue;
        };
        let e = from_tree(&x.to_tree());
        let ok = match to_engine(&e) {
            Ok(Engine::Scalar(t)) => ctx.from_tree(&t) == x,
            _ => false,
        };
        println!(
            "| `{s}` | `{x}` | `{e}` | {} |",
            if ok { "yes" } else { "**NO**" }
        );
    }
    println!();
}
