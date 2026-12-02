//! Wire protocol and job execution, shared by the thread worker and the child-process worker.

use serde::{Deserialize, Serialize};
use std::time::Instant;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::tree::ExprTree;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Req {
    pub id: u64,
    pub op: String,
    /// Input as symplex text (parsed inside the job, so parsing is timed with it) ...
    pub text: Option<String>,
    /// ... or as a tree (converted with `from_tree` inside the job).
    pub tree: Option<ExprTree>,
    /// Variable(s) for integrate/solve/system ("x" or "x,y,z").
    pub var: Option<String>,
    /// Numeric parameter (digits, milliseconds, megabytes, ...).
    pub n: Option<u64>,
}

impl Req {
    pub fn text(op: &str, text: &str) -> Self {
        Req {
            id: 0,
            op: op.into(),
            text: Some(text.into()),
            tree: None,
            var: None,
            n: None,
        }
    }
    pub fn var(mut self, v: &str) -> Self {
        self.var = Some(v.into());
        self
    }
    pub fn n(mut self, n: u64) -> Self {
        self.n = Some(n);
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resp {
    pub id: u64,
    pub ok: bool,
    /// Display text, truncated.
    pub out: String,
    /// Length of the full display text.
    pub out_len: usize,
    /// Size of the result as JSON `ExprTree`, and the time to serialize it.
    pub json_bytes: usize,
    pub ser_ms: f64,
    pub convert_ms: f64,
    pub op_ms: f64,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn truncate(s: &str) -> String {
    if s.chars().count() <= 100 {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(100).collect::<String>())
    }
}

fn finish(req: &Req, convert_ms: f64, op_start: Instant, result: Result<Vec<Ex>, String>) -> Resp {
    let op_ms = ms(op_start);
    match result {
        Ok(xs) => {
            let s = Instant::now();
            let json_bytes: usize = xs
                .iter()
                .map(|x| serde_json::to_string(&x.to_tree()).map_or(0, |j| j.len()))
                .sum();
            let ser_ms = ms(s);
            let text = xs
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            Resp {
                id: req.id,
                ok: true,
                out: truncate(&text),
                out_len: text.len(),
                json_bytes,
                ser_ms,
                convert_ms,
                op_ms,
            }
        }
        Err(e) => Resp {
            id: req.id,
            ok: false,
            out: truncate(&e),
            out_len: e.len(),
            json_bytes: 0,
            ser_ms: 0.0,
            convert_ms,
            op_ms,
        },
    }
}

/// Runs one request with a fresh `Context`. May panic, spin, allocate or overflow the stack: that is
/// what the spike measures.
pub fn exec(req: &Req) -> Resp {
    let ctx = Context::new();
    let start = Instant::now();
    // control ops that need no input
    match req.op.as_str() {
        "spin" => {
            let until = Instant::now() + std::time::Duration::from_millis(req.n.unwrap_or(1000));
            let mut acc = 0u64;
            while Instant::now() < until {
                acc = std::hint::black_box(acc.wrapping_mul(6364136223846793005).wrapping_add(1));
            }
            return finish(req, 0.0, start, Ok(vec![ctx.int(i64::from(acc as u8))]));
        }
        "alloc" => {
            let mb = req.n.unwrap_or(100) as usize;
            let mut v: Vec<Vec<u8>> = Vec::new();
            for _ in 0..mb {
                v.push(vec![1u8; 1 << 20]);
            }
            let total: usize = v.iter().map(Vec::len).sum();
            return finish(req, 0.0, start, Ok(vec![ctx.int(total as i64)]));
        }
        "panic" => panic!("deliberate panic in job {}", req.id),
        op if op.starts_with("deep_") => return deep(req, &ctx, start),
        _ => {}
    }
    let input = match (&req.tree, &req.text) {
        _ if req.op == "system" => Ok(ctx.int(0)),
        (Some(t), _) => Ok(ctx.from_tree(t)),
        (None, Some(s)) => symplex::parse::parse(&ctx, s).map_err(|e| format!("parse: {e}")),
        _ => Err("no input".to_string()),
    };
    let convert_ms = ms(start);
    let x = match input {
        Ok(x) => x,
        Err(e) => return finish(req, convert_ms, Instant::now(), Err(e)),
    };
    let vars: Vec<Ex> = req
        .var
        .as_deref()
        .unwrap_or("x")
        .split(',')
        .map(|v| ctx.symbol(v.trim()))
        .collect();
    let op_start = Instant::now();
    let r: Result<Vec<Ex>, String> = match req.op.as_str() {
        "convert" => Ok(vec![x]),
        "simplify" => Ok(vec![x.simplify()]),
        "expand" => Ok(vec![x.expand()]),
        "factor_all" => Ok(vec![x.factor_all()]),
        "expand_factor" => Ok(vec![x.expand().factor_all()]),
        "display" => {
            let s = x.to_string();
            Ok(vec![ctx.int(s.len() as i64)])
        }
        "integrate" => Ok(vec![x.integrate(&vars[0])]),
        "solve" => x.solve(&vars[0]).map_err(|e| e.to_string()),
        "eval_decimal" => x
            .eval_decimal(req.n.unwrap_or(30) as u32)
            .map(|s| vec![ctx.symbol(&s)])
            .map_err(|e| e.to_string()),
        "series" => Ok(vec![x.series(
            &vars[0],
            &ctx.int(0),
            req.n.unwrap_or(10) as u32,
        )]),
        "system" => {
            // text holds equations separated by ';'
            let eqs: Result<Vec<Ex>, String> = req
                .text
                .as_deref()
                .unwrap_or("")
                .split(';')
                .map(|s| symplex::parse::parse(&ctx, s.trim()).map_err(|e| e.to_string()))
                .collect();
            eqs.and_then(|eqs| {
                symplex::polysys::solve_system_ex(&eqs, &vars).map_err(|e| e.to_string())
            })
            .map(|sols| sols.into_iter().flatten().collect())
        }
        other => Err(format!("unknown op {other}")),
    };
    finish(req, convert_ms, op_start, r)
}

/// Deep `sin(sin(…x))` built as an `ExprTree` inside the job (no parser, no JSON depth limit), as our
/// own parser would hand it over. `n` = depth; op = deep_convert | deep_simplify | deep_display |
/// deep_diff | deep_totree.
fn deep(req: &Req, ctx: &Context, start: Instant) -> Resp {
    let depth = req.n.unwrap_or(1000);
    let mut t = ExprTree::Symbol { name: "x".into() };
    for _ in 0..depth {
        t = ExprTree::Sin { arg: Box::new(t) };
    }
    let x = ctx.from_tree(&t);
    let convert_ms = ms(start);
    let op_start = Instant::now();
    let r = match req.op.as_str() {
        "deep_convert" => Ok(vec![ctx.int(1)]),
        "deep_simplify" => Ok(vec![ctx.int(x.simplify().to_tree().depth_hint() as i64)]),
        "deep_display" => Ok(vec![ctx.int(x.to_string().len() as i64)]),
        "deep_diff" => Ok(vec![
            ctx.int(x.diff(&ctx.symbol("x")).to_string().len() as i64),
        ]),
        "deep_totree" => Ok(vec![ctx.int(x.to_tree().depth_hint() as i64)]),
        other => Err(format!("unknown op {other}")),
    };
    std::mem::forget(t); // dropping a 10^5-deep Box chain recursively would itself overflow
    finish(req, convert_ms, op_start, r)
}

trait DepthHint {
    fn depth_hint(&self) -> usize;
}

impl DepthHint for ExprTree {
    /// Depth along the first-argument chain, iteratively.
    fn depth_hint(&self) -> usize {
        let mut d = 0;
        let mut cur = self;
        while let ExprTree::Sin { arg } = cur {
            d += 1;
            cur = arg;
        }
        d
    }
}
