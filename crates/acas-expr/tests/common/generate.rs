//! A generator of random normal-form trees shaped like parser output, shared by the property
//! tests of the printers (canonical round trip, MathML highlight). [`grouped`] also keeps
//! same-head groups (an `Add` inside an `Add`, a `Mul` inside a `Mul`), as a rewriting command
//! on a part leaves them (input-syntax C7, ADR 0023).

use acas_expr::build::*;
use acas_expr::{Decimal, Expr, Head};
use num_bigint::BigInt;
use proptest::prelude::*;

fn dec(mantissa: i64, exp10: i32) -> Expr {
    Expr::Decimal(Decimal {
        mantissa: BigInt::from(mantissa),
        exp10,
    })
}

const VARS: &[&str] = &[
    "x", "y", "a", "b", "n", "k", "alpha", "gamma", "x_1", "pi", "e", "i",
];
const USER_FUNCTIONS: &[&str] = &["f", "g", "h_2"];
const DEFINED: &[&str] = &["v", "c2", "total"];
const PARAMS: &[&str] = &["s", "t", "u"];

pub fn var() -> impl Strategy<Value = Expr> {
    proptest::sample::select(VARS).prop_map(sym)
}

pub fn leaf() -> impl Strategy<Value = Expr> {
    prop_oneof![
        (0u64..1000).prop_map(int),
        any::<u128>().prop_map(|n| Expr::Int(BigInt::from(n))),
        (0i64..100_000, -6i32..=6).prop_map(|(m, e)| dec(m, e)),
        var(),
    ]
}

/// Builds the n-ary `head` over `children`, splicing same-head children (normal form).
pub fn flat(head: Head, children: Vec<Expr>) -> Expr {
    let mut out = Vec::new();
    for child in children {
        match child {
            Expr::Node(h, grand) if h == head => out.extend(grand),
            other => out.push(other),
        }
    }
    node(head, out)
}

fn is_vector(e: &Expr) -> bool {
    matches!(e, Expr::Node(Head::Vector, _))
}

/// Builtin functions with the argument counts the parser accepts.
fn builtin(inner: BoxedStrategy<Expr>) -> impl Strategy<Value = Expr> {
    let one = proptest::sample::select(&["sqrt", "exp", "ln", "abs", "sin", "atan", "gamma"][..]);
    prop_oneof![
        (one, inner.clone()).prop_map(|(f, a)| func(f, vec![a])),
        proptest::collection::vec(inner.clone(), 1..=2).prop_map(|args| func("log", args)),
        proptest::collection::vec(inner.clone(), 2..=3).prop_map(|args| func("max", args)),
        proptest::collection::vec(inner, 2..=2).prop_map(|args| func("comb", args)),
    ]
}

fn calculus(inner: BoxedStrategy<Expr>) -> impl Strategy<Value = Expr> {
    let i = || inner.clone();
    prop_oneof![
        (i(), var(), i()).prop_map(|(f, v, n)| node(Head::Diff, vec![f, v, n])),
        (i(), var()).prop_map(|(f, v)| node(Head::Integral, vec![f, v])),
        (i(), var(), i(), i()).prop_map(|(f, v, a, b)| node(Head::Integral, vec![f, v, a, b])),
        (i(), var(), i()).prop_map(|(f, v, p)| node(Head::Limit, vec![f, v, p])),
        (
            i(),
            var(),
            i(),
            proptest::sample::select(&["left", "right"][..])
        )
            .prop_map(|(f, v, p, d)| node(Head::Limit, vec![f, v, p, sym(d)])),
        (i(), var(), i(), i()).prop_map(|(f, v, a, b)| node(Head::Sum, vec![f, v, a, b])),
        (i(), var(), i(), i()).prop_map(|(f, v, a, b)| node(Head::Product, vec![f, v, a, b])),
        (i(), var(), i(), i()).prop_map(|(f, v, p, n)| node(Head::Taylor, vec![f, v, p, n])),
    ]
}

/// The n-ary `head` over 2–4 children, flat (normal form). With `groups`, about half of the
/// nodes also get a same-head group: one child `c` becomes `head[c, extra]`, at any position.
fn n_ary(head: Head, inner: BoxedStrategy<Expr>, groups: bool) -> impl Strategy<Value = Expr> {
    (
        proptest::collection::vec(inner.clone(), 2..=4),
        inner,
        0usize..4,
        any::<bool>(),
    )
        .prop_map(move |(children, extra, at, nest)| {
            if !groups {
                return flat(head.clone(), children);
            }
            let mut children = children;
            if nest {
                let k = at % children.len();
                let child = children[k].clone();
                children[k] = node(head.clone(), vec![child, extra]);
            }
            node(head.clone(), children)
        })
}

/// Expressions without relations or definitions, shaped like parser output.
pub fn expr() -> impl Strategy<Value = Expr> {
    expr_with(false)
}

/// Like [`expr`], with nested groups when `groups` is set.
fn expr_with(groups: bool) -> impl Strategy<Value = Expr> {
    leaf().prop_recursive(4, 40, 4, move |inner| {
        let i = || inner.clone();
        let item = inner.clone().prop_filter("not a vector", |e| !is_vector(e));
        prop_oneof![
            n_ary(Head::Add, i().boxed(), groups),
            n_ary(Head::Mul, i().boxed(), groups),
            i().prop_map(neg),
            (i(), i()).prop_map(|(a, b)| div(a, b)),
            (i(), i()).prop_map(|(a, b)| pow(a, b)),
            i().prop_map(fact),
            builtin(i().boxed()),
            (
                proptest::sample::select(USER_FUNCTIONS),
                proptest::collection::vec(i(), 1..=3)
            )
                .prop_map(|(f, args)| call(f, args)),
            proptest::collection::vec(item.clone(), 1..=3).prop_map(vector),
            (1usize..=3, 1usize..=3)
                .prop_flat_map(move |(r, c)| proptest::collection::vec(
                    proptest::collection::vec(item.clone(), c),
                    r
                ))
                .prop_map(matrix),
            calculus(i().boxed()),
        ]
    })
}

pub fn relation() -> impl Strategy<Value = Expr> {
    relation_with(false)
}

fn relation_with(groups: bool) -> impl Strategy<Value = Expr> {
    let heads =
        proptest::sample::select(&[Head::Eq, Head::Ne, Head::Lt, Head::Le, Head::Gt, Head::Ge][..]);
    (heads, expr_with(groups), expr_with(groups)).prop_map(|(h, l, r)| node(h, vec![l, r]))
}

pub fn definition() -> impl Strategy<Value = Expr> {
    definition_with(false)
}

fn definition_with(groups: bool) -> impl Strategy<Value = Expr> {
    let target = prop_oneof![
        proptest::sample::select(DEFINED).prop_map(sym),
        (
            proptest::sample::select(USER_FUNCTIONS),
            proptest::sample::subsequence(PARAMS, 1..=3)
        )
            .prop_map(|(f, ps)| call(f, ps.into_iter().map(sym).collect())),
    ];
    (
        target,
        prop_oneof![expr_with(groups), relation_with(groups)],
    )
        .prop_map(|(t, rhs)| define(t, rhs))
}

pub fn top() -> impl Strategy<Value = Expr> {
    top_with(false)
}

/// Like [`top`], keeping same-head groups: normal form except for nested `Add`/`Mul` nodes.
pub fn grouped() -> impl Strategy<Value = Expr> {
    top_with(true)
}

fn top_with(groups: bool) -> impl Strategy<Value = Expr> {
    prop_oneof![
        6 => expr_with(groups),
        2 => relation_with(groups),
        1 => definition_with(groups),
    ]
}
