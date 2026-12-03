//! Section 1: Simplify on a relation keeps the relation as typed (ADR 0018 item 2).
//!
//! The relation is built in our AST (as `acas-expr` would hand it over), so nothing is
//! evaluated before the probe. Three ways are compared:
//! - A: the whole relation through `from_tree` (what symplex does on the way in);
//! - B: the whole relation, then `Ex::simplify`;
//! - C: our AST split into sides, each side converted and simplified, relation rebuilt by us
//!   (the planned `acas-symplex` workaround);
//! - D: `Equation::simplify` (equations only).

use crate::ast::{Expr, Head};
use crate::convert::{from_tree, to_tree};
use crate::{code, run};
use num_bigint::BigInt;
use symplex::prelude::{Context, Equation, Ex};
use symplex::tree::ExprTree as T;

fn i(n: i64) -> Expr {
    Expr::Int(BigInt::from(n))
}
fn s(name: &str) -> Expr {
    Expr::Sym(name.into())
}
fn nd(h: Head, args: Vec<Expr>) -> Expr {
    Expr::Node(h, args)
}
fn add(a: Expr, b: Expr) -> Expr {
    nd(Head::Add, vec![a, b])
}
fn sub(a: Expr, b: Expr) -> Expr {
    nd(Head::Sub, vec![a, b])
}
fn mul(a: Expr, b: Expr) -> Expr {
    nd(Head::Mul, vec![a, b])
}
fn pow(a: Expr, b: Expr) -> Expr {
    nd(Head::Pow, vec![a, b])
}
fn f(name: &str, a: Expr) -> Expr {
    nd(Head::Builtin(name.into()), vec![a])
}

fn op(h: &Head) -> &'static str {
    match h {
        Head::Eq => "=",
        Head::Ne => "!=",
        Head::Lt => "<",
        Head::Le => "<=",
        Head::Gt => ">",
        _ => ">=",
    }
}

/// (typed text, relation head, lhs, rhs)
fn rows() -> Vec<(&'static str, Head, Expr, Expr)> {
    let x = || s("x");
    vec![
        ("38*42 = 1596", Head::Eq, mul(i(38), i(42)), i(1596)),
        ("38*42 = 1600", Head::Eq, mul(i(38), i(42)), i(1600)),
        ("2+3 = 7", Head::Eq, add(i(2), i(3)), i(7)),
        ("x+x = 2x", Head::Eq, add(x(), x()), mul(i(2), x())),
        (
            "x^2-1 = (x-1)(x+1)",
            Head::Eq,
            sub(pow(x(), i(2)), i(1)),
            mul(sub(x(), i(1)), add(x(), i(1))),
        ),
        (
            "2x+3 = 11",
            Head::Eq,
            add(mul(i(2), x()), i(3)),
            i(11),
        ),
        ("38*42 < 1600", Head::Lt, mul(i(38), i(42)), i(1600)),
        ("38*42 > 1600", Head::Gt, mul(i(38), i(42)), i(1600)),
        ("x <= x+1", Head::Le, x(), add(x(), i(1))),
        ("x != 0", Head::Ne, x(), i(0)),
        ("sqrt(8) >= 2", Head::Ge, f("sqrt", i(8)), i(2)),
        (
            "sin(x)^2+cos(x)^2 = 1",
            Head::Eq,
            add(pow(f("sin", x()), i(2)), pow(f("cos", x()), i(2))),
            i(1),
        ),
    ]
}

fn is_relation(t: &T) -> bool {
    matches!(
        t,
        T::Eq_ { .. } | T::Ne { .. } | T::Gt { .. } | T::Ge { .. }
    )
}

fn shown(x: &Ex) -> String {
    let t = x.to_tree();
    let kind = if is_relation(&t) {
        "relation"
    } else {
        "**collapsed**"
    };
    format!("{} ({kind})", code(&x.to_string()))
}

/// One side: our AST -> Ex -> simplify; returns the Ex and whether our AST survives the trip back.
fn side(ctx: &Context, e: &Expr) -> (Ex, bool) {
    let x = ctx.from_tree(&to_tree(e).expect("convert side")).simplify();
    let back = from_tree(&x.to_tree());
    let again = ctx.from_tree(&to_tree(&back).expect("convert back"));
    (x.clone(), again == x)
}

pub fn section() {
    println!("## 1. Simplify on a relation (ADR 0018 item 2)\n");
    println!(
        "| typed | A: from_tree(relation) | B: A.simplify() | C: per side, rebuilt by us | sides trip back | D: Equation::simplify | ms |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (typed, head, l, r) in rows() {
        let (cells, ms) = run(5, move |ctx| {
            let rel = nd(head.clone(), vec![l.clone(), r.clone()]);
            let whole = ctx.from_tree(&to_tree(&rel).expect("convert relation"));
            let a = shown(&whole);
            let b = shown(&whole.simplify());
            let (sl, okl) = side(ctx, &l);
            let (sr, okr) = side(ctx, &r);
            let c = code(&format!("{sl} {} {sr}", op(&head)));
            let trip = if okl && okr { "ok" } else { "**NO**" }.to_string();
            let d = if head == Head::Eq {
                let lx = ctx.from_tree(&to_tree(&l).unwrap());
                let rx = ctx.from_tree(&to_tree(&r).unwrap());
                code(&Equation::new(lx, rx).simplify().to_string())
            } else {
                "-".into()
            };
            vec![a, b, c, trip, d]
        });
        println!(
            "| `{typed}` | {} | {} | {} | {} | {} | {ms} |",
            cells[0], cells[1], cells[2], cells[3], cells[4]
        );
    }
    println!();
}
