//! Our AST → symplex `ExprTree`.

use acas_expr::build::*;
use acas_expr::{Expr, Head};
use acas_symplex::{ConvertError, to_tree};
use num_bigint::BigInt;
use num_rational::BigRational;
use symplex::tree::ExprTree as T;

fn num(numer: i64, denom: i64) -> T {
    T::Num {
        numer: numer.to_string(),
        denom: denom.to_string(),
    }
}

fn s(name: &str) -> T {
    T::Symbol { name: name.into() }
}

fn bx(t: T) -> Box<T> {
    Box::new(t)
}

fn conv(e: &Expr) -> T {
    to_tree(e).unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn unsupported(e: &Expr) {
    assert!(
        matches!(to_tree(e), Err(ConvertError::Unsupported(_))),
        "{e:?} → {:?}",
        to_tree(e)
    );
}

fn malformed(e: &Expr) {
    assert!(
        matches!(to_tree(e), Err(ConvertError::Malformed(_))),
        "{e:?} → {:?}",
        to_tree(e)
    );
}

// ---------------------------------------------------------------- numbers and symbols

#[test]
fn integers() {
    assert_eq!(conv(&int(0)), num(0, 1));
    assert_eq!(conv(&int(42)), num(42, 1));
    let big: BigInt = "123456789012345678901234567890".parse().unwrap();
    assert_eq!(
        conv(&Expr::Int(big)),
        T::Num {
            numer: "123456789012345678901234567890".into(),
            denom: "1".into()
        }
    );
}

#[test]
fn rationals() {
    let q = BigRational::new(BigInt::from(3), BigInt::from(4));
    assert_eq!(conv(&Expr::Rational(q)), num(3, 4));
}

#[test]
fn decimals_become_exact_rationals_in_lowest_terms() {
    assert_eq!(conv(&dec(15, -1)), num(3, 2)); // 1.5
    assert_eq!(conv(&dec(150, -2)), num(3, 2)); // 1.50
    assert_eq!(conv(&dec(1, -1)), num(1, 10)); // 0.1
    assert_eq!(conv(&dec(2, 3)), num(2000, 1)); // 2e3
    assert_eq!(conv(&dec(25, 0)), num(25, 1));
    assert_eq!(conv(&dec(0, -3)), num(0, 1));
}

// Past the lexer's cap a decimal is refused, not turned into a gigantic rational.

#[test]
fn decimals_at_the_cap_convert() {
    assert!(to_tree(&dec(1, 100_000)).is_ok());
    assert!(to_tree(&dec(1, -100_000)).is_ok());
}

#[test]
fn decimals_past_the_cap_are_unsupported() {
    unsupported(&dec(1, 100_001));
    unsupported(&dec(1, -100_001));
    unsupported(&dec(1, i32::MAX));
    unsupported(&dec(1, i32::MIN));
}

#[test]
fn constants() {
    assert_eq!(conv(&sym("pi")), T::Pi);
    assert_eq!(conv(&sym("e")), T::E);
    assert_eq!(conv(&sym("i")), T::ImaginaryUnit);
    assert_eq!(conv(&sym("inf")), T::Infinity);
}

#[test]
fn symbols() {
    assert_eq!(conv(&sym("x")), s("x"));
    assert_eq!(conv(&sym("alpha")), s("alpha"));
    assert_eq!(conv(&sym("x_1")), s("x_1"));
}

// ---------------------------------------------------------------- arithmetic

#[test]
fn sums_and_products_keep_their_order() {
    assert_eq!(
        conv(&add(vec![sym("x"), int(1), sym("y")])),
        T::Add {
            terms: vec![s("x"), num(1, 1), s("y")]
        }
    );
    assert_eq!(
        conv(&mul(vec![int(2), sym("x")])),
        T::Mul {
            factors: vec![num(2, 1), s("x")]
        }
    );
}

#[test]
fn negation() {
    assert_eq!(conv(&neg(sym("x"))), T::Neg { inner: bx(s("x")) });
    // a - b = Add[a, Neg b]
    assert_eq!(
        conv(&add(vec![sym("a"), neg(sym("b"))])),
        T::Add {
            terms: vec![s("a"), T::Neg { inner: bx(s("b")) }]
        }
    );
}

#[test]
fn division_is_a_product_with_a_negative_power() {
    assert_eq!(
        conv(&div(sym("a"), sym("b"))),
        T::Mul {
            factors: vec![
                s("a"),
                T::Pow {
                    base: bx(s("b")),
                    exp: bx(num(-1, 1))
                }
            ]
        }
    );
}

#[test]
fn powers() {
    assert_eq!(
        conv(&pow(sym("x"), int(2))),
        T::Pow {
            base: bx(s("x")),
            exp: bx(num(2, 1))
        }
    );
}

#[test]
fn factorial() {
    assert_eq!(
        conv(&fact(sym("n"))),
        T::Apply {
            name: "factorial".into(),
            args: vec![s("n")]
        }
    );
}

// ---------------------------------------------------------------- relations

#[test]
fn relations_keep_their_sides() {
    let (a, b) = (sym("a"), sym("b"));
    let (ta, tb) = (bx(s("a")), bx(s("b")));
    let rel = |h: Head| node(h, vec![a.clone(), b.clone()]);
    assert_eq!(
        conv(&rel(Head::Eq)),
        T::Eq_ {
            lhs: ta.clone(),
            rhs: tb.clone()
        }
    );
    assert_eq!(
        conv(&rel(Head::Ne)),
        T::Ne {
            lhs: ta.clone(),
            rhs: tb.clone()
        }
    );
    assert_eq!(
        conv(&rel(Head::Gt)),
        T::Gt {
            lhs: ta.clone(),
            rhs: tb.clone()
        }
    );
    assert_eq!(
        conv(&rel(Head::Ge)),
        T::Ge {
            lhs: ta.clone(),
            rhs: tb.clone()
        }
    );
}

#[test]
fn less_than_swaps_sides() {
    // symplex has no Lt/Le: a < b → b > a, a ≤ b → b ≥ a.
    let rel = |h: Head| node(h, vec![sym("a"), sym("b")]);
    assert_eq!(
        conv(&rel(Head::Lt)),
        T::Gt {
            lhs: bx(s("b")),
            rhs: bx(s("a"))
        }
    );
    assert_eq!(
        conv(&rel(Head::Le)),
        T::Ge {
            lhs: bx(s("b")),
            rhs: bx(s("a"))
        }
    );
}

// ---------------------------------------------------------------- functions

#[test]
fn one_argument_builtins_map_to_named_variants() {
    let x = || bx(s("x"));
    let cases: Vec<(&str, T)> = vec![
        ("sqrt", T::Sqrt { arg: x() }),
        ("exp", T::Exp { arg: x() }),
        ("ln", T::Ln { arg: x() }),
        ("abs", T::Abs { arg: x() }),
        ("sign", T::Sign { arg: x() }),
        ("floor", T::Floor { arg: x() }),
        ("ceil", T::Ceiling { arg: x() }),
        ("sin", T::Sin { arg: x() }),
        ("cos", T::Cos { arg: x() }),
        ("tan", T::Tan { arg: x() }),
        ("asin", T::Asin { arg: x() }),
        ("acos", T::Acos { arg: x() }),
        ("atan", T::Atan { arg: x() }),
        ("sinh", T::Sinh { arg: x() }),
        ("cosh", T::Cosh { arg: x() }),
        ("tanh", T::Tanh { arg: x() }),
        ("asinh", T::Asinh { arg: x() }),
        ("acosh", T::Acosh { arg: x() }),
        ("atanh", T::Atanh { arg: x() }),
        ("erf", T::Erf { arg: x() }),
        ("gamma", T::Gamma { arg: x() }),
    ];
    for (name, want) in cases {
        assert_eq!(conv(&func(name, vec![sym("x")])), want, "{name}");
    }
}

#[test]
fn min_and_max_are_n_ary() {
    assert_eq!(
        conv(&func("max", vec![sym("a"), sym("b"), int(1)])),
        T::Max {
            args: vec![s("a"), s("b"), num(1, 1)]
        }
    );
    assert_eq!(
        conv(&func("min", vec![sym("a"), sym("b")])),
        T::Min {
            args: vec![s("a"), s("b")]
        }
    );
}

#[test]
fn other_builtins_become_apply_with_all_arguments() {
    assert_eq!(
        conv(&func("log", vec![sym("x"), int(10)])),
        T::Apply {
            name: "log".into(),
            args: vec![s("x"), num(10, 1)]
        }
    );
    assert_eq!(
        conv(&func("cot", vec![sym("x")])),
        T::Apply {
            name: "cot".into(),
            args: vec![s("x")]
        }
    );
    assert_eq!(
        conv(&func("RootOf", vec![sym("p")])),
        T::Apply {
            name: "RootOf".into(),
            args: vec![s("p")]
        }
    );
}

#[test]
fn a_builtin_name_with_the_wrong_arity_is_apply() {
    // sin with two arguments is not a known shape: keep every argument.
    assert_eq!(
        conv(&func("sin", vec![sym("x"), sym("y")])),
        T::Apply {
            name: "sin".into(),
            args: vec![s("x"), s("y")]
        }
    );
}

#[test]
fn user_calls_become_apply() {
    assert_eq!(
        conv(&call("f", vec![sym("x"), int(2)])),
        T::Apply {
            name: "f".into(),
            args: vec![s("x"), num(2, 1)]
        }
    );
}

// ---------------------------------------------------------------- calculus

fn calc(h: Head, children: Vec<Expr>) -> Expr {
    node(h, children)
}

#[test]
fn derivatives_nest_by_order() {
    let d1 = T::Derivative {
        body: bx(s("f")),
        var: bx(s("x")),
    };
    assert_eq!(
        conv(&calc(Head::Diff, vec![sym("f"), sym("x"), int(1)])),
        d1
    );
    assert_eq!(
        conv(&calc(Head::Diff, vec![sym("f"), sym("x"), int(2)])),
        T::Derivative {
            body: bx(d1),
            var: bx(s("x"))
        }
    );
}

#[test]
fn derivative_of_order_zero_is_the_function() {
    assert_eq!(
        conv(&calc(Head::Diff, vec![sym("f"), sym("x"), int(0)])),
        s("f")
    );
}

#[test]
fn derivative_orders_up_to_1000_nest() {
    let mut expected = s("f");
    for _ in 0..1000 {
        expected = T::Derivative {
            body: bx(expected),
            var: bx(s("x")),
        };
    }
    assert_eq!(
        conv(&calc(Head::Diff, vec![sym("f"), sym("x"), int(1000)])),
        expected
    );
}

#[test]
fn derivative_orders_above_1000_are_unsupported() {
    // One cap, not u32::MAX nested nodes.
    unsupported(&calc(Head::Diff, vec![sym("f"), sym("x"), int(1001)]));
    unsupported(&calc(
        Head::Diff,
        vec![sym("f"), sym("x"), int(4_294_967_295)],
    ));
}

#[test]
fn symbolic_derivative_order_is_unsupported() {
    unsupported(&calc(Head::Diff, vec![sym("f"), sym("x"), sym("n")]));
}

#[test]
fn integrals() {
    assert_eq!(
        conv(&calc(Head::Integral, vec![sym("f"), sym("x")])),
        T::Integral {
            body: bx(s("f")),
            var: bx(s("x"))
        }
    );
    assert_eq!(
        conv(&calc(
            Head::Integral,
            vec![sym("f"), sym("x"), int(0), int(1)]
        )),
        T::DefiniteIntegral {
            body: bx(s("f")),
            var: bx(s("x")),
            lower: bx(num(0, 1)),
            upper: bx(num(1, 1))
        }
    );
}

#[test]
fn two_sided_limit() {
    assert_eq!(
        conv(&calc(Head::Limit, vec![sym("f"), sym("x"), int(0)])),
        T::Limit {
            body: bx(s("f")),
            var: bx(s("x")),
            point: bx(num(0, 1))
        }
    );
}

#[test]
fn one_sided_limits_round_trip() {
    // A one-sided limit symplex cannot evaluate stays unevaluated, so Simplify must be
    // able to convert it and get it back unchanged.
    for dir in ["left", "right"] {
        let e = calc(Head::Limit, vec![sym("f"), sym("x"), int(0), sym(dir)]);
        let tree = to_tree(&e).unwrap_or_else(|err| panic!("{dir}: {err:?}"));
        assert_eq!(acas_symplex::from_tree(&tree), Ok(e), "{dir}");
    }
}

#[test]
fn a_limit_direction_is_left_or_right() {
    malformed(&calc(
        Head::Limit,
        vec![sym("f"), sym("x"), int(0), sym("up")],
    ));
}

#[test]
fn sums_and_products() {
    let args = vec![sym("f"), sym("k"), int(1), sym("n")];
    assert_eq!(
        conv(&calc(Head::Sum, args.clone())),
        T::Sum {
            body: bx(s("f")),
            var: bx(s("k")),
            lower: bx(num(1, 1)),
            upper: bx(s("n"))
        }
    );
    assert_eq!(
        conv(&calc(Head::Product, args)),
        T::Product_ {
            body: bx(s("f")),
            var: bx(s("k")),
            lower: bx(num(1, 1)),
            upper: bx(s("n"))
        }
    );
}

#[test]
fn taylor_degree_n_is_series_order_n_plus_one() {
    // symplex's `order` is exclusive.
    assert_eq!(
        conv(&calc(
            Head::Taylor,
            vec![sym("f"), sym("x"), int(0), int(4)]
        )),
        T::Series {
            body: bx(s("f")),
            var: bx(s("x")),
            point: bx(num(0, 1)),
            order: bx(num(5, 1))
        }
    );
}

#[test]
fn symbolic_taylor_degree_is_unsupported() {
    unsupported(&calc(
        Head::Taylor,
        vec![sym("f"), sym("x"), int(0), sym("n")],
    ));
}

// ---------------------------------------------------------------- unsupported and malformed

#[test]
fn definitions_are_unsupported() {
    unsupported(&define(sym("a"), int(1)));
}

#[test]
fn declarations_are_unsupported() {
    // A declaration feeds the assumptions; it has no value to compute.
    unsupported(&declare("x", "real", "positive"));
}

#[test]
fn vectors_and_matrices_are_unsupported() {
    // Matrices are a separate symplex type; they arrive with the matrix commands.
    unsupported(&vector(vec![int(1), int(2)]));
    unsupported(&matrix(vec![vec![int(1)]]));
    unsupported(&add(vec![sym("x"), vector(vec![int(1)])]));
}

#[test]
fn opaque_nodes_are_unsupported() {
    unsupported(&node(Head::Opaque("Foo".into()), vec![sym("x")]));
}

#[test]
fn errors_inside_children_propagate() {
    unsupported(&pow(sym("x"), define(sym("a"), int(1))));
    unsupported(&func("sin", vec![node(Head::Opaque("Foo".into()), vec![])]));
}

#[test]
fn wrong_arity_is_malformed() {
    malformed(&node(Head::Pow, vec![sym("x")]));
    malformed(&node(Head::Div, vec![sym("x"), sym("y"), sym("z")]));
    malformed(&node(Head::Neg, vec![]));
    malformed(&node(Head::Eq, vec![sym("x")]));
    malformed(&node(Head::Integral, vec![sym("f"), sym("x"), int(0)]));
    malformed(&node(Head::Sum, vec![sym("f"), sym("k")]));
}

// ---------------------------------------------------------------- symplex accepts the trees

#[test]
fn symplex_accepts_every_converted_tree() {
    let corpus = vec![
        add(vec![
            pow(sym("x"), int(2)),
            mul(vec![int(2), sym("x")]),
            int(1),
        ]),
        div(func("sin", vec![sym("x")]), sym("x")),
        node(Head::Lt, vec![sym("x"), int(3)]),
        calc(
            Head::Diff,
            vec![func("exp", vec![sym("x")]), sym("x"), int(2)],
        ),
        calc(
            Head::Integral,
            vec![pow(sym("x"), int(2)), sym("x"), int(0), int(1)],
        ),
        calc(
            Head::Taylor,
            vec![func("exp", vec![sym("x")]), sym("x"), int(0), int(3)],
        ),
        dec(15, -1),
    ];
    let ctx = symplex::context::Context::new();
    for e in corpus {
        let tree = conv(&e);
        let ex = ctx.from_tree(&tree);
        // A second trip through the tree is a fixpoint.
        assert_eq!(ctx.from_tree(&ex.to_tree().unwrap()), ex, "{e:?}");
    }
}

// ---------------------------------------------------------------- piecewise

fn eq_t(a: T, b: T) -> T {
    T::Eq_ {
        lhs: bx(a),
        rhs: bx(b),
    }
}

fn ne_t(a: T, b: T) -> T {
    T::Ne {
        lhs: bx(a),
        rhs: bx(b),
    }
}

#[test]
fn piecewise_pairs_become_a_piecewise_tree() {
    let two_cases = func(
        "piecewise",
        vec![
            sym("a"),
            node(Head::Ne, vec![sym("x"), int(0)]),
            sym("b"),
            eq(sym("x"), int(0)),
        ],
    );
    assert_eq!(
        conv(&two_cases),
        T::Piecewise {
            pieces: vec![
                (s("a"), ne_t(s("x"), num(0, 1))),
                (s("b"), eq_t(s("x"), num(0, 1))),
            ]
        }
    );
}

#[test]
fn a_final_else_value_has_the_condition_true() {
    let with_else = func("piecewise", vec![sym("m"), eq(sym("r"), int(1)), sym("f")]);
    assert_eq!(
        conv(&with_else),
        T::Piecewise {
            pieces: vec![(s("m"), eq_t(s("r"), num(1, 1))), (s("f"), T::BoolTrue),]
        }
    );
}

#[test]
fn a_condition_that_is_not_a_relation_is_malformed() {
    malformed(&func("piecewise", vec![sym("a"), sym("x"), sym("b")]));
}

#[test]
fn a_chain_as_a_piecewise_condition_is_the_and_of_its_relations() {
    let chain = node(
        Head::Chain(acas_expr::ChainKind::LtLe),
        vec![int(0), sym("x"), int(3)],
    );
    let below = node(Head::Lt, vec![int(0), sym("x")]);
    let above = node(Head::Le, vec![sym("x"), int(3)]);
    let tree = conv(&func("piecewise", vec![int(1), chain]));
    let T::Piecewise { pieces } = &tree else {
        panic!("{tree:?}");
    };
    assert_eq!(
        pieces[0].1,
        T::And {
            args: vec![conv(&below), conv(&above)]
        }
    );
}
