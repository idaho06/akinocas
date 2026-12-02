//! Sections 2–4: capability matrix, numbers, hard inputs, definitions.

use crate::ast::{self, Expr, Head};
use crate::convert::{Engine, from_tree, has_opaque, to_engine};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

const TIMEOUT: Duration = Duration::from_secs(5);

/// What a probe returns: (result shape, output text, Direction-A trip verdict).
type Out = (String, String, String);

/// Runs `f` on its own thread with its own `Context`; strings only cross the channel.
fn run(f: impl FnOnce(&Context) -> Out + Send + 'static) -> (Out, String) {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    thread::spawn(move || {
        let ctx = Context::new();
        let out = f(&ctx);
        let _ = tx.send(out);
    });
    match rx.recv_timeout(TIMEOUT) {
        Ok(out) => (out, format!("{}", start.elapsed().as_millis())),
        Err(mpsc::RecvTimeoutError::Timeout) => (
            ("-".into(), "TIMEOUT (thread abandoned)".into(), "-".into()),
            format!(">{}", TIMEOUT.as_millis()),
        ),
        Err(mpsc::RecvTimeoutError::Disconnected) => (
            ("-".into(), "PANIC".into(), "-".into()),
            format!("{}", start.elapsed().as_millis()),
        ),
    }
}

fn p(ctx: &Context, s: &str) -> Ex {
    symplex::parse::parse(ctx, s).unwrap_or_else(|e| panic!("parse {s}: {e}"))
}

/// Direction A: symplex result -> our AST -> Ex, compared with `==`.
fn trip(ctx: &Context, x: &Ex) -> String {
    let e = from_tree(&x.to_tree());
    if has_opaque(&e) {
        return format!("opaque {e}");
    }
    match to_engine(&e) {
        Ok(Engine::Scalar(t)) if ctx.from_tree(&t) == *x => "ok".into(),
        _ => "**NO**".into(),
    }
}

fn trips(ctx: &Context, xs: &[Ex]) -> String {
    let bad: Vec<String> = xs
        .iter()
        .map(|x| trip(ctx, x))
        .filter(|t| t != "ok")
        .collect();
    if bad.is_empty() {
        "ok".into()
    } else {
        bad.join("; ")
    }
}

fn one(ctx: &Context, x: Ex) -> Out {
    ("Ex".into(), x.to_string(), trip(ctx, &x))
}

fn many(ctx: &Context, shape: &str, r: Result<Vec<Ex>, symplex::errors::SymplexError>) -> Out {
    match r {
        Ok(v) => {
            let text = v
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            (shape.into(), format!("[{text}]"), trips(ctx, &v))
        }
        Err(e) => (shape.into(), format!("Err: {e}"), "-".into()),
    }
}

fn matrix(ctx: &Context, rows: &[&str]) -> Matrix {
    let rows = rows
        .iter()
        .map(|r| r.split(',').map(|c| p(ctx, c.trim())).collect())
        .collect();
    Matrix::new(rows).expect("matrix")
}

fn mshow(m: &Matrix) -> String {
    m.to_vec()
        .iter()
        .map(|r| {
            format!(
                "[{}]",
                r.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn row(command: &str, call: &str, input: &str, f: impl FnOnce(&Context) -> Out + Send + 'static) {
    let ((shape, out, tr), ms) = run(f);
    println!(
        "| {command} | `{call}` | `{input}` | {shape} | `{}` | {tr} | {ms} |",
        out.replace('|', "\\|")
    );
}

pub fn capabilities() {
    println!("## 2. Capability matrix (v1 commands, ADR 0012)\n");
    println!(
        "Each probe: own thread, own Context, {}s timeout.\n",
        TIMEOUT.as_secs()
    );
    println!("| command | call | input | result shape | output | A-trip | ms |");
    println!("|---|---|---|---|---|---|---|");
    row("simplify", "simplify()", "(x^2-1)/(x-1)", |c| {
        one(c, p(c, "(x^2-1)/(x-1)").simplify())
    });
    row("simplify", "simplify()", "sin(x)^2+cos(x)^2", |c| {
        one(c, p(c, "sin(x)^2+cos(x)^2").simplify())
    });
    row("simplify", "simplify()", "(1/x + 1/y)/(x+y)", |c| {
        one(c, p(c, "(1/x+1/y)/(x+y)").simplify())
    });
    row("expand", "expand()", "(x+1)^3", |c| {
        one(c, p(c, "(x+1)^3").expand())
    });
    row("expand", "expand()", "(x+y)*(x-y)*sin(x+y)", |c| {
        one(c, p(c, "(x+y)*(x-y)*sin(x+y)").expand())
    });
    row("factor", "factor(&x)", "x^2-5x+6", |c| {
        let x = c.symbol("x");
        one(c, p(c, "x^2-5*x+6").factor(&x))
    });
    row("factor", "factor_all()", "x^2*y - y", |c| {
        one(c, p(c, "x^2*y-y").factor_all())
    });
    row("factor", "factor_all()", "x^4-4", |c| {
        one(c, p(c, "x^4-4").factor_all())
    });
    row("solve", "solve(&x)", "x^2-5x+6 (=0)", |c| {
        let x = c.symbol("x");
        many(c, "Result<Vec<Ex>>", p(c, "x^2-5*x+6").solve(&x))
    });
    row("solve", "solve(&x)", "x^2+1 (=0)", |c| {
        let x = c.symbol("x");
        many(c, "Result<Vec<Ex>>", p(c, "x^2+1").solve(&x))
    });
    row("solve", "solve(&x)", "x^5-x-1 (=0)", |c| {
        let x = c.symbol("x");
        many(c, "Result<Vec<Ex>>", p(c, "x^5-x-1").solve(&x))
    });
    row("solve", "solve(&x)", "sin(x)-1/2 (=0)", |c| {
        let x = c.symbol("x");
        many(c, "Result<Vec<Ex>>", p(c, "sin(x)-1/2").solve(&x))
    });
    row("solve", "solve(&x)", "a*x+b (=0)", |c| {
        let x = c.symbol("x");
        many(c, "Result<Vec<Ex>>", p(c, "a*x+b").solve(&x))
    });
    row(
        "solve system",
        "polysys::solve_system_ex",
        "x+y-3, x-y-1 in x,y",
        |c| {
            let (x, y) = (c.symbol("x"), c.symbol("y"));
            match symplex::polysys::solve_system_ex(&[p(c, "x+y-3"), p(c, "x-y-1")], &[x, y]) {
                Ok(sols) => {
                    let flat: Vec<Ex> = sols.iter().flatten().cloned().collect();
                    let text = sols
                        .iter()
                        .map(|s| {
                            format!("{:?}", s.iter().map(|x| x.to_string()).collect::<Vec<_>>())
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    ("Result<Vec<Vec<Ex>>>".into(), text, trips(c, &flat))
                }
                Err(e) => (
                    "Result<Vec<Vec<Ex>>>".into(),
                    format!("Err: {e}"),
                    "-".into(),
                ),
            }
        },
    );
    row("substitute", "subs(&x, &3)", "x^2+y", |c| {
        let x = c.symbol("x");
        one(c, p(c, "x^2+y").subs(&x, &c.int(3)))
    });
    row("substitute", "subs_map", "x*y with x->a+1, y->2", |c| {
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let (a1, two) = (p(c, "a+1"), c.int(2));
        one(c, p(c, "x*y").subs_map(&[(&x, &a1), (&y, &two)]))
    });
    row("diff", "diff(&x)", "x^3*sin(x)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "x^3*sin(x)").diff(&x))
    });
    row("diff", "diff_n(&x, 3)", "exp(2x)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "exp(2*x)").diff_n(&x, 3))
    });
    row("diff", "diff(&y)", "x^2*y^3 (partial)", |c| {
        let y = c.symbol("y");
        one(c, p(c, "x^2*y^3").diff(&y))
    });
    row("integrate", "integrate(&x)", "x*exp(x)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "x*exp(x)").integrate(&x))
    });
    row("integrate", "integrate(&x)", "1/(x^2+1)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "1/(x^2+1)").integrate(&x))
    });
    row("integrate", "integrate(&x)", "exp(-x^2)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "exp(-x^2)").integrate(&x))
    });
    row("integrate", "integrate(&x)", "sin(x)/x", |c| {
        let x = c.symbol("x");
        one(c, p(c, "sin(x)/x").integrate(&x))
    });
    row(
        "integrate",
        "try_integrate(&x)",
        "x^x (no closed form)",
        |c| {
            let x = c.symbol("x");
            match p(c, "x^x").try_integrate(&x) {
                Ok(r) => ("Result<Ex>".into(), r.to_string(), trip(c, &r)),
                Err(e) => ("Result<Ex>".into(), format!("Err: {e}"), "-".into()),
            }
        },
    );
    row(
        "integrate",
        "integrate(&x) (no try_)",
        "x^x (no closed form)",
        |c| {
            let x = c.symbol("x");
            one(c, p(c, "x^x").integrate(&x))
        },
    );
    row("integrate (def.)", "integrate_definite", "x^2, 0..1", |c| {
        let x = c.symbol("x");
        one(c, p(c, "x^2").integrate_definite(&x, &c.int(0), &c.int(1)))
    });
    row(
        "integrate (def.)",
        "integrate_definite",
        "exp(-x^2), -oo..oo",
        |c| {
            let x = c.symbol("x");
            one(
                c,
                p(c, "exp(-x^2)").integrate_definite(&x, &c.neg_infinity(), &c.infinity()),
            )
        },
    );
    row("limit", "limit(&x, &0)", "sin(x)/x", |c| {
        let x = c.symbol("x");
        one(c, p(c, "sin(x)/x").limit(&x, &c.int(0)))
    });
    row("limit", "limit(&x, &oo)", "(1+1/x)^x", |c| {
        let x = c.symbol("x");
        one(c, p(c, "(1+1/x)^x").limit(&x, &c.infinity()))
    });
    row("limit", "limit_right(&x, &0)", "1/x", |c| {
        let x = c.symbol("x");
        one(c, p(c, "1/x").limit_right(&x, &c.int(0)))
    });
    row("limit", "limit_left(&x, &0)", "1/x", |c| {
        let x = c.symbol("x");
        one(c, p(c, "1/x").limit_left(&x, &c.int(0)))
    });
    row("limit", "limit(&x, &0)", "1/x (two-sided)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "1/x").limit(&x, &c.int(0)))
    });
    row("taylor", "series(&x, &0, 5)", "exp(x)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "exp(x)").series(&x, &c.int(0), 5))
    });
    row("taylor", "series(&x, &1, 3)", "ln(x)", |c| {
        let x = c.symbol("x");
        one(c, p(c, "ln(x)").series(&x, &c.int(1), 3))
    });
    row("sum", "summation(&k, &1, &oo)", "1/k^2", |c| {
        let k = c.symbol("k");
        one(c, p(c, "1/k^2").summation(&k, &c.int(1), &c.infinity()))
    });
    row("sum", "summation(&k, &1, &n)", "k^2", |c| {
        let k = c.symbol("k");
        one(c, p(c, "k^2").summation(&k, &c.int(1), &c.symbol("n")))
    });
    row("product", "product_over(&k, &1, &n)", "k", |c| {
        let k = c.symbol("k");
        one(c, p(c, "k").product_over(&k, &c.int(1), &c.symbol("n")))
    });
    row("product", "product_over(&k, &1, &n)", "1+1/k", |c| {
        let k = c.symbol("k");
        one(c, p(c, "1+1/k").product_over(&k, &c.int(1), &c.symbol("n")))
    });
    row(
        "matrix det",
        "Matrix::det",
        "[[1,2,3],[4,5,6],[7,8,10]]",
        |c| match matrix(c, &["1,2,3", "4,5,6", "7,8,10"]).det() {
            Ok(d) => ("Result<Ex>".into(), d.to_string(), trip(c, &d)),
            Err(e) => ("Result<Ex>".into(), format!("Err: {e}"), "-".into()),
        },
    );
    row(
        "matrix det",
        "Matrix::det",
        "[[a,b],[c,d]]",
        |c| match matrix(c, &["a,b", "c,d"]).det() {
            Ok(d) => ("Result<Ex>".into(), d.to_string(), trip(c, &d)),
            Err(e) => ("Result<Ex>".into(), format!("Err: {e}"), "-".into()),
        },
    );
    row(
        "matrix inverse",
        "Matrix::inv",
        "[[a,b],[c,d]]",
        |c| match matrix(c, &["a,b", "c,d"]).inv() {
            Ok(m) => (
                "Result<Matrix>".into(),
                mshow(&m),
                trips(c, &m.to_vec().concat()),
            ),
            Err(e) => ("Result<Matrix>".into(), format!("Err: {e}"), "-".into()),
        },
    );
    row(
        "matrix inverse",
        "Matrix::inv",
        "[[1,2],[2,4]] (singular)",
        |c| match matrix(c, &["1,2", "2,4"]).inv() {
            Ok(m) => ("Result<Matrix>".into(), mshow(&m), "-".into()),
            Err(e) => ("Result<Matrix>".into(), format!("Err: {e}"), "-".into()),
        },
    );
    row(
        "matrix transpose",
        "Matrix::transpose",
        "[[1,x],[y,2]]",
        |c| {
            let m = matrix(c, &["1,x", "y,2"]).transpose();
            ("Matrix".into(), mshow(&m), mtrip(c, &m))
        },
    );
    row("eigenvalues", "Matrix::eigenvals", "[[2,1],[1,2]]", |c| {
        many(c, "Result<Vec<Ex>>", matrix(c, &["2,1", "1,2"]).eigenvals())
    });
    row("eigenvalues", "Matrix::eigenvals", "[[0,-1],[1,0]]", |c| {
        many(
            c,
            "Result<Vec<Ex>>",
            matrix(c, &["0,-1", "1,0"]).eigenvals(),
        )
    });
    row(
        "eigenvectors",
        "Matrix::eigenvects",
        "[[2,1],[1,2]]",
        |c| match matrix(c, &["2,1", "1,2"]).eigenvects() {
            Ok(v) => {
                let text = v
                    .iter()
                    .map(|(l, m, vs)| {
                        format!(
                            "({l}, mult {m}, {})",
                            vs.iter().map(mshow).collect::<Vec<_>>().join(" ")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                let mut all: Vec<Ex> = v.iter().map(|(l, _, _)| l.clone()).collect();
                for (_, _, vs) in &v {
                    for m in vs {
                        all.extend(m.to_vec().concat());
                    }
                }
                (
                    "Result<Vec<(Ex, usize, Vec<Matrix>)>>".into(),
                    text,
                    trips(c, &all),
                )
            }
            Err(e) => (
                "Result<Vec<(Ex, usize, Vec<Matrix>)>>".into(),
                format!("Err: {e}"),
                "-".into(),
            ),
        },
    );
    row("rref", "Matrix::rref", "[[1,2,3],[4,5,6],[7,8,9]]", |c| {
        let (m, piv) = matrix(c, &["1,2,3", "4,5,6", "7,8,9"]).rref();
        (
            "(Matrix, Vec<usize>)".into(),
            format!("{} pivots {piv:?}", mshow(&m)),
            mtrip(c, &m),
        )
    });
    matrix_arithmetic();
    println!();
}

fn mtrip(c: &Context, m: &Matrix) -> String {
    trips(c, &m.to_vec().concat())
}

fn mres(c: &Context, r: Result<Matrix, symplex::errors::SymplexError>) -> Out {
    match r {
        Ok(m) => ("Result<Matrix>".into(), mshow(&m), mtrip(c, &m)),
        Err(e) => ("Result<Matrix>".into(), format!("Err: {e}"), "-".into()),
    }
}

fn matrix_arithmetic() {
    row(
        "matrix add",
        "Matrix::add",
        "[[1,x],[0,1]] + [[a,0],[0,b]]",
        |c| {
            let r = matrix(c, &["1,x", "0,1"]).add(&matrix(c, &["a,0", "0,b"]));
            mres(c, r)
        },
    );
    row(
        "matrix add",
        "Matrix::add",
        "2x2 + 3x3 (shape error)",
        |c| {
            let r = matrix(c, &["1,0", "0,1"]).add(&matrix(c, &["1,0,0", "0,1,0", "0,0,1"]));
            mres(c, r)
        },
    );
    row(
        "matrix product",
        "Matrix::matmul",
        "[[1,2],[3,4]] · [[x],[y]]",
        |c| {
            let r = matrix(c, &["1,2", "3,4"]).matmul(&matrix(c, &["x", "y"]));
            mres(c, r)
        },
    );
    row(
        "scalar × matrix",
        "Matrix::scale",
        "k · [[1,2],[3,4]]",
        |c| {
            let m = matrix(c, &["1,2", "3,4"]).scale(&c.symbol("k"));
            ("Matrix".into(), mshow(&m), mtrip(c, &m))
        },
    );
    row("matrix power", "Matrix::powi(3)", "[[1,1],[0,1]]^3", |c| {
        let r = matrix(c, &["1,1", "0,1"]).powi(3);
        mres(c, r)
    });
}

pub fn numbers() {
    println!(
        "## 2b. Numeric approximation (eval_decimal(30)) — what an approximate result looks like\n"
    );
    println!("| command | call | input | result shape | output | A-trip | ms |");
    println!("|---|---|---|---|---|---|---|");
    for s in [
        "sqrt(2)",
        "pi",
        "exp(1)",
        "1/3",
        "(1+I)^(1/3)",
        "x+1",
        "10^40+1/7",
    ] {
        let input = s.to_string();
        row("approximate", "eval_decimal(30)", s, move |c| {
            match p(c, &input).eval_decimal(30) {
                Ok(text) => ("Result<String>".into(), text, "-".into()),
                Err(e) => ("Result<String>".into(), format!("Err: {e}"), "-".into()),
            }
        });
    }
    row("approximate", "eval_f64()", "sqrt(2)", |c| {
        (
            "?".into(),
            format!("{:?}", p(c, "sqrt(2)").eval_f64()),
            "-".into(),
        )
    });
    println!();
}

pub fn hard() {
    println!("## 3. Hard inputs: internal caps (BudgetExhausted) vs time\n");
    println!("| command | call | input | result shape | output | A-trip | ms |");
    println!("|---|---|---|---|---|---|---|");
    row("integrate", "try_integrate(&x)", "sqrt(1+x^5)", |c| {
        let x = c.symbol("x");
        match p(c, "sqrt(1+x^5)").try_integrate(&x) {
            Ok(r) => ("Result<Ex>".into(), r.to_string(), trip(c, &r)),
            Err(e) => ("Result<Ex>".into(), format!("Err: {e}"), "-".into()),
        }
    });
    row(
        "integrate",
        "try_integrate(&x)",
        "exp(sin(x))*cos(x)^3",
        |c| {
            let x = c.symbol("x");
            match p(c, "exp(sin(x))*cos(x)^3").try_integrate(&x) {
                Ok(r) => ("Result<Ex>".into(), r.to_string(), trip(c, &r)),
                Err(e) => ("Result<Ex>".into(), format!("Err: {e}"), "-".into()),
            }
        },
    );
    row("expand", "expand()", "(x+y+z+1)^25 (term count)", |c| {
        let r = p(c, "(x+y+z+1)^25").expand();
        ("Ex".into(), format!("{} terms", r.args().len()), "-".into())
    });
    row("simplify", "simplify()", "((x+1)^12-(x-1)^12)/x", |c| {
        one(c, p(c, "((x+1)^12-(x-1)^12)/x").simplify())
    });
    row(
        "limit",
        "try_limit(&x, &0)",
        "(sin(tan(x))-tan(sin(x)))/x^7",
        |c| {
            let x = c.symbol("x");
            match p(c, "(sin(tan(x))-tan(sin(x)))/x^7").try_limit(&x, &c.int(0)) {
                Ok(r) => ("Result<Ex>".into(), r.to_string(), trip(c, &r)),
                Err(e) => ("Result<Ex>".into(), format!("Err: {e}"), "-".into()),
            }
        },
    );
    row("solve", "solve(&x)", "x^7 - 3x + 1", |c| {
        let x = c.symbol("x");
        many(c, "Result<Vec<Ex>>", p(c, "x^7-3*x+1").solve(&x))
    });
    println!();
}

/// Replace every `Call(f, args)` by the definition body with parameters substituted (AST level).
fn expand_defs(e: &Expr, defs: &[(String, Vec<String>, Expr)]) -> Expr {
    match e {
        Expr::Node(Head::Call(name), args) => {
            let args: Vec<Expr> = args.iter().map(|a| expand_defs(a, defs)).collect();
            match defs
                .iter()
                .rev()
                .find(|(n, ps, _)| n == name && ps.len() == args.len())
            {
                Some((_, params, body)) => {
                    let inst = subst(body, params, &args);
                    expand_defs(&inst, defs)
                }
                None => Expr::Node(Head::Call(name.clone()), args),
            }
        }
        Expr::Node(h, args) => Expr::Node(
            h.clone(),
            args.iter().map(|a| expand_defs(a, defs)).collect(),
        ),
        other => other.clone(),
    }
}

fn subst(e: &Expr, params: &[String], args: &[Expr]) -> Expr {
    match e {
        Expr::Sym(s) => params
            .iter()
            .position(|q| q == s)
            .map_or_else(|| e.clone(), |i| args[i].clone()),
        Expr::Node(h, a) => Expr::Node(
            h.clone(),
            a.iter().map(|x| subst(x, params, args)).collect(),
        ),
        other => other.clone(),
    }
}

pub fn definitions() {
    use ast::*;
    println!("## 4. Definitions\n");
    println!("| case | approach | input | output | ms |");
    println!("|---|---|---|---|---|");
    let show =
        |case: &str, approach: &str, input: &str, f: Box<dyn FnOnce(&Context) -> String + Send>| {
            let ((_, out, _), ms) = run(move |c| ("".into(), f(c), "".into()));
            println!(
                "| {case} | {approach} | `{input}` | `{}` | {ms} |",
                out.replace('|', "\\|")
            );
        };
    show(
        "variable a := 3",
        "symplex subs",
        "a*x + a^2",
        Box::new(|c| p(c, "a*x+a^2").subs(&c.symbol("a"), &c.int(3)).to_string()),
    );
    show(
        "a := b+1, b := 2 (chained)",
        "subs_map once",
        "a*b",
        Box::new(|c| {
            let (a, b) = (c.symbol("a"), c.symbol("b"));
            let (bp1, two) = (p(c, "b+1"), c.int(2));
            p(c, "a*b").subs_map(&[(&a, &bp1), (&b, &two)]).to_string()
        }),
    );
    show(
        "a := b+1, b := 2 (chained)",
        "subs repeated to fixpoint",
        "a*b",
        Box::new(|c| {
            let (a, b) = (c.symbol("a"), c.symbol("b"));
            let (bp1, two) = (p(c, "b+1"), c.int(2));
            let mut e = p(c, "a*b");
            for _ in 0..10 {
                let next = e.subs_map(&[(&a, &bp1), (&b, &two)]);
                if next == e {
                    break;
                }
                e = next;
            }
            e.to_string()
        }),
    );
    show(
        "f(x) := x^2+1",
        "symplex subs on the applied node f(2y+1)",
        "f(2*y+1)",
        Box::new(|c| {
            let arg = p(c, "2*y+1");
            let Ok(fx) = c.apply("f", &[&arg]) else {
                return "apply failed".into();
            };
            let body = p(c, "(2*y+1)^2+1");
            let target = c.apply("f", &[&arg]).expect("apply");
            format!("{} -> {}", fx, fx.subs(&target, &body))
        }),
    );
    show(
        "f(x) := x^2+1",
        "symplex subs of f(x) pattern (expect no match)",
        "f(2*y+1)",
        Box::new(|c| {
            let x = c.symbol("x");
            let fx = c.apply("f", &[&x]).expect("apply");
            let arg = p(c, "2*y+1");
            let applied = c.apply("f", &[&arg]).expect("apply");
            applied.subs(&fx, &p(c, "x^2+1")).to_string()
        }),
    );
    let defs = vec![
        (
            "f".to_string(),
            vec!["x".to_string()],
            add(vec![pow(sym("x"), int(2)), int(1)]),
        ),
        (
            "g".to_string(),
            vec!["x".to_string(), "y".to_string()],
            mul(vec![call("f", vec![sym("x")]), sym("y")]),
        ),
    ];
    for (label, e) in [
        (
            "f(2y+1)",
            call("f", vec![add(vec![mul(vec![int(2), sym("y")]), int(1)])]),
        ),
        ("g(t, 3) (g uses f)", call("g", vec![sym("t"), int(3)])),
        ("h(x) (undefined)", call("h", vec![sym("x")])),
    ] {
        let expanded = expand_defs(&e, &defs);
        let text = format!("{expanded}");
        show(
            "f(x) := x^2+1, g(x,y) := f(x)*y",
            "our AST: expand calls, then symplex",
            label,
            Box::new(move |c| match to_engine(&expanded) {
                Ok(Engine::Scalar(t)) => format!("{text}  =>  {}", c.from_tree(&t).expand()),
                other => format!("{other:?}"),
            }),
        );
    }
    println!();
}
