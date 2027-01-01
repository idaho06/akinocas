//! symplex `ExprTree` → our AST.

use acas_expr::build::*;
use acas_expr::{Expr, Head, is_normal_form};
use acas_symplex::{ConvertError, from_tree, to_tree};
use num_bigint::BigInt;
use num_rational::BigRational;
use symplex::tree::ExprTree as T;

fn num(numer: &str, denom: &str) -> T {
    T::Num {
        numer: numer.into(),
        denom: denom.into(),
    }
}

fn s(name: &str) -> T {
    T::Symbol { name: name.into() }
}

fn bx(t: T) -> Box<T> {
    Box::new(t)
}

fn back(t: &T) -> Expr {
    from_tree(t).unwrap_or_else(|err| panic!("{t:?}: {err}"))
}

fn rational(p: i64, q: i64) -> Expr {
    Expr::Rational(BigRational::new(BigInt::from(p), BigInt::from(q)))
}

fn opaque(name: &str, children: Vec<Expr>) -> Expr {
    node(Head::Opaque(name.into()), children)
}

// ---------------------------------------------------------------- numbers and symbols

#[test]
fn integers() {
    assert_eq!(back(&num("0", "1")), int(0));
    assert_eq!(back(&num("42", "1")), int(42));
    let big = "123456789012345678901234567890";
    assert_eq!(back(&num(big, "1")), Expr::Int(big.parse().unwrap()));
}

#[test]
fn negative_numbers_are_negated_literals() {
    // Normal form: literals are ≥ 0, a negative value is Neg(x).
    assert_eq!(back(&num("-3", "1")), neg(int(3)));
    assert_eq!(back(&num("-1", "2")), neg(rational(1, 2)));
}

#[test]
fn fractions_are_rationals_in_lowest_terms() {
    assert_eq!(back(&num("3", "4")), rational(3, 4));
    assert_eq!(back(&num("6", "8")), rational(3, 4));
    assert_eq!(
        back(&num("4", "2")),
        int(2),
        "a whole fraction is an integer"
    );
}

#[test]
fn malformed_numbers_are_errors() {
    for t in [num("x", "1"), num("1", "y"), num("1", "0"), num("", "1")] {
        assert!(
            matches!(from_tree(&t), Err(ConvertError::Malformed(_))),
            "{t:?}"
        );
    }
}

#[test]
fn constants_and_symbols() {
    assert_eq!(back(&T::Pi), sym("pi"));
    assert_eq!(back(&T::E), sym("e"));
    assert_eq!(back(&T::ImaginaryUnit), sym("i"));
    assert_eq!(back(&T::Infinity), sym("inf"));
    assert_eq!(back(&T::NegInfinity), neg(sym("inf")));
    assert_eq!(back(&s("x")), sym("x"));
}

// ---------------------------------------------------------------- arithmetic and relations

#[test]
fn arithmetic_is_structural() {
    // No rewriting here: `a + (-1)·b` stays as it is (rewriting is the presentation pass).
    let t = T::Add {
        terms: vec![
            s("a"),
            T::Mul {
                factors: vec![num("-1", "1"), s("b")],
            },
        ],
    };
    assert_eq!(
        back(&t),
        add(vec![sym("a"), mul(vec![neg(int(1)), sym("b")])])
    );
    assert_eq!(back(&T::Neg { inner: bx(s("x")) }), neg(sym("x")));
    assert_eq!(
        back(&T::Pow {
            base: bx(s("x")),
            exp: bx(num("1", "2"))
        }),
        pow(sym("x"), rational(1, 2))
    );
}

#[test]
fn relations() {
    let (a, b) = (bx(s("a")), bx(s("b")));
    let rel = |h: Head| node(h, vec![sym("a"), sym("b")]);
    assert_eq!(
        back(&T::Eq_ {
            lhs: a.clone(),
            rhs: b.clone()
        }),
        rel(Head::Eq)
    );
    assert_eq!(
        back(&T::Ne {
            lhs: a.clone(),
            rhs: b.clone()
        }),
        rel(Head::Ne)
    );
    // symplex has no Lt/Le; Gt/Ge come back as they are (swapping is presentation).
    assert_eq!(
        back(&T::Gt {
            lhs: a.clone(),
            rhs: b.clone()
        }),
        rel(Head::Gt)
    );
    assert_eq!(back(&T::Ge { lhs: a, rhs: b }), rel(Head::Ge));
}

fn gt(lhs: T, rhs: T) -> T {
    T::Gt {
        lhs: bx(lhs),
        rhs: bx(rhs),
    }
}

fn ge(lhs: T, rhs: T) -> T {
    T::Ge {
        lhs: bx(lhs),
        rhs: bx(rhs),
    }
}

#[test]
fn a_relation_with_a_constant_left_and_a_symbolic_right_reads_with_the_symbol_first() {
    assert_eq!(
        back(&gt(num("0", "1"), s("x"))),
        node(Head::Lt, vec![sym("x"), int(0)])
    );
    assert_eq!(
        back(&ge(num("5", "1"), s("x"))),
        node(Head::Le, vec![sym("x"), int(5)])
    );
    assert_eq!(
        back(&gt(s("pi"), s("x"))),
        node(Head::Lt, vec![sym("x"), sym("pi")])
    );
}

#[test]
fn every_other_relation_keeps_its_sides() {
    let sum = || T::Add {
        terms: vec![s("y"), num("1", "1")],
    };
    let square = || T::Add {
        terms: vec![
            T::Pow {
                base: bx(s("x")),
                exp: bx(num("2", "1")),
            },
            num("1", "1"),
        ],
    };
    // The constant is already on the right.
    assert_eq!(
        back(&gt(s("x"), num("0", "1"))),
        node(Head::Gt, vec![sym("x"), int(0)])
    );
    assert_eq!(
        back(&ge(s("x"), num("0", "1"))),
        node(Head::Ge, vec![sym("x"), int(0)])
    );
    assert_eq!(
        back(&gt(square(), num("0", "1"))),
        node(
            Head::Gt,
            vec![add(vec![pow(sym("x"), int(2)), int(1)]), int(0)]
        )
    );
    // Symbols on both sides, or on neither.
    assert_eq!(
        back(&gt(sum(), s("x"))),
        node(Head::Gt, vec![add(vec![sym("y"), int(1)]), sym("x")])
    );
    assert_eq!(
        back(&gt(num("2", "1"), num("1", "1"))),
        node(Head::Gt, vec![int(2), int(1)])
    );
}

// ---------------------------------------------------------------- functions

#[test]
fn named_functions_get_our_names() {
    let x = || bx(s("x"));
    let cases: Vec<(T, &str)> = vec![
        (T::Sqrt { arg: x() }, "sqrt"),
        (T::Exp { arg: x() }, "exp"),
        (T::Ln { arg: x() }, "ln"),
        (T::Abs { arg: x() }, "abs"),
        (T::Sign { arg: x() }, "sign"),
        (T::Floor { arg: x() }, "floor"),
        (T::Ceiling { arg: x() }, "ceil"),
        (T::Sin { arg: x() }, "sin"),
        (T::Cos { arg: x() }, "cos"),
        (T::Tan { arg: x() }, "tan"),
        (T::Asin { arg: x() }, "asin"),
        (T::Acos { arg: x() }, "acos"),
        (T::Atan { arg: x() }, "atan"),
        (T::Sinh { arg: x() }, "sinh"),
        (T::Cosh { arg: x() }, "cosh"),
        (T::Tanh { arg: x() }, "tanh"),
        (T::Asinh { arg: x() }, "asinh"),
        (T::Acosh { arg: x() }, "acosh"),
        (T::Atanh { arg: x() }, "atanh"),
        (T::Erf { arg: x() }, "erf"),
        (T::Gamma { arg: x() }, "gamma"),
    ];
    for (t, name) in cases {
        assert_eq!(back(&t), func(name, vec![sym("x")]), "{name}");
    }
}

#[test]
fn min_and_max() {
    assert_eq!(
        back(&T::Max {
            args: vec![s("a"), s("b"), num("1", "1")]
        }),
        func("max", vec![sym("a"), sym("b"), int(1)])
    );
    assert_eq!(
        back(&T::Min {
            args: vec![s("a"), s("b")]
        }),
        func("min", vec![sym("a"), sym("b")])
    );
}

#[test]
fn the_complex_part_nodes_are_the_built_in_functions() {
    let x = || bx(s("x"));
    let one = |name: &str| func(name, vec![sym("x")]);
    assert_eq!(back(&T::Re { arg: x() }), one("re"));
    assert_eq!(back(&T::Im { arg: x() }), one("im"));
    assert_eq!(back(&T::Conjugate { arg: x() }), one("conj"));
    assert_eq!(back(&T::Arg { arg: x() }), one("phase"));
}

#[test]
fn engine_functions_keep_the_symplex_name_and_every_argument() {
    let x = || bx(s("x"));
    let one = |name: &str| func(name, vec![sym("x")]);
    assert_eq!(back(&T::Erfc { arg: x() }), one("Erfc"));
    assert_eq!(back(&T::LambertW { arg: x() }), one("LambertW"));
    assert_eq!(back(&T::Si { arg: x() }), one("Si"));
    assert_eq!(back(&T::Ci { arg: x() }), one("Ci"));
    assert_eq!(back(&T::Zeta { arg: x() }), one("Zeta"));
    assert_eq!(
        back(&T::Beta {
            a: bx(s("a")),
            b: bx(s("b"))
        }),
        func("Beta", vec![sym("a"), sym("b")])
    );
    assert_eq!(
        back(&T::Polygamma {
            n: bx(num("1", "1")),
            arg: x()
        }),
        func("Polygamma", vec![int(1), sym("x")])
    );
    assert_eq!(
        back(&T::Atan2 {
            y: bx(s("y")),
            x: x()
        }),
        func("Atan2", vec![sym("y"), sym("x")])
    );
}

#[test]
fn root_of_keeps_all_its_parts() {
    // Results contain RootOf(p, k); no argument may be dropped.
    let p = T::Add {
        terms: vec![
            T::Pow {
                base: bx(s("x")),
                exp: bx(num("5", "1")),
            },
            T::Neg { inner: bx(s("x")) },
            num("-1", "1"),
        ],
    };
    let p_back = add(vec![pow(sym("x"), int(5)), neg(sym("x")), neg(int(1))]);
    assert_eq!(
        back(&T::RootOf {
            poly: bx(p.clone()),
            var: None,
            index: bx(num("2", "1"))
        }),
        func("RootOf", vec![p_back.clone(), int(2)])
    );
    assert_eq!(
        back(&T::RootOf {
            poly: bx(p),
            var: Some(bx(s("x"))),
            index: bx(num("2", "1"))
        }),
        func("RootOf", vec![p_back, sym("x"), int(2)])
    );
}

#[test]
fn factorial_comes_back_as_a_factorial() {
    assert_eq!(
        back(&T::Apply {
            name: "factorial".into(),
            args: vec![s("n")]
        }),
        fact(sym("n"))
    );
}

#[test]
fn apply_of_a_builtin_name_is_a_builtin() {
    assert_eq!(
        back(&T::Apply {
            name: "cot".into(),
            args: vec![s("x")]
        }),
        func("cot", vec![sym("x")])
    );
    assert_eq!(
        back(&T::Apply {
            name: "log".into(),
            args: vec![s("x"), num("10", "1")]
        }),
        func("log", vec![sym("x"), int(10)])
    );
}

#[test]
fn apply_of_any_other_name_is_a_user_call() {
    assert_eq!(
        back(&T::Apply {
            name: "f".into(),
            args: vec![s("x"), num("2", "1")]
        }),
        call("f", vec![sym("x"), int(2)])
    );
}

// ---------------------------------------------------------------- calculus

#[test]
fn derivative_is_order_one() {
    // Nested derivatives stay nested here; folding them is presentation.
    let d = T::Derivative {
        body: bx(s("f")),
        var: bx(s("x")),
    };
    assert_eq!(back(&d), node(Head::Diff, vec![sym("f"), sym("x"), int(1)]));
}

#[test]
fn integrals_limits_sums_products() {
    let (f, x) = (|| bx(s("f")), || bx(s("x")));
    assert_eq!(
        back(&T::Integral {
            body: f(),
            var: x()
        }),
        node(Head::Integral, vec![sym("f"), sym("x")])
    );
    assert_eq!(
        back(&T::DefiniteIntegral {
            body: f(),
            var: x(),
            lower: bx(num("0", "1")),
            upper: bx(num("1", "1"))
        }),
        node(Head::Integral, vec![sym("f"), sym("x"), int(0), int(1)])
    );
    assert_eq!(
        back(&T::Limit {
            body: f(),
            var: x(),
            point: bx(num("0", "1"))
        }),
        node(Head::Limit, vec![sym("f"), sym("x"), int(0)])
    );
    let k = || bx(s("k"));
    assert_eq!(
        back(&T::Sum {
            body: f(),
            var: k(),
            lower: bx(num("1", "1")),
            upper: bx(s("n"))
        }),
        node(Head::Sum, vec![sym("f"), sym("k"), int(1), sym("n")])
    );
    assert_eq!(
        back(&T::Product_ {
            body: f(),
            var: k(),
            lower: bx(num("1", "1")),
            upper: bx(s("n"))
        }),
        node(Head::Product, vec![sym("f"), sym("k"), int(1), sym("n")])
    );
}

#[test]
fn series_order_n_is_taylor_degree_n_minus_one() {
    // symplex's order is exclusive.
    assert_eq!(
        back(&T::Series {
            body: bx(s("f")),
            var: bx(s("x")),
            point: bx(num("0", "1")),
            order: bx(num("5", "1"))
        }),
        node(Head::Taylor, vec![sym("f"), sym("x"), int(0), int(4)])
    );
}

#[test]
fn series_with_a_non_integer_order_is_opaque() {
    assert_eq!(
        back(&T::Series {
            body: bx(s("f")),
            var: bx(s("x")),
            point: bx(num("0", "1")),
            order: bx(s("n"))
        }),
        opaque("Series", vec![sym("f"), sym("x"), int(0), sym("n")])
    );
}

// ---------------------------------------------------------------- unknown variants

#[test]
fn eulers_constant_takes_its_name() {
    assert_eq!(back(&T::EulerGamma), sym("eulergamma"));
}

#[test]
fn catalans_constant_takes_its_name() {
    assert_eq!(back(&T::Catalan), sym("catalanconstant"));
}

#[test]
fn the_golden_ratio_is_its_exact_value() {
    let value = div(add(vec![int(1), func("sqrt", vec![int(5)])]), int(2));
    assert_eq!(back(&T::GoldenRatio), value);
}

#[test]
fn unknown_leaves_are_opaque() {
    assert_eq!(back(&T::BoolTrue), opaque("BoolTrue", vec![]));
    assert_eq!(back(&T::EmptySet), opaque("EmptySet", vec![]));
}

#[test]
fn unknown_nodes_keep_their_children() {
    assert_eq!(
        back(&T::And {
            args: vec![s("a"), s("b")]
        }),
        opaque("And", vec![sym("a"), sym("b")])
    );
    assert_eq!(
        back(&T::Not { arg: bx(s("a")) }),
        opaque("Not", vec![sym("a")])
    );
    assert_eq!(
        back(&T::FiniteSet {
            elements: vec![num("1", "1"), num("2", "1")]
        }),
        opaque("FiniteSet", vec![int(1), int(2)])
    );
}

#[test]
fn errors_inside_children_propagate() {
    let t = T::Add {
        terms: vec![s("x"), num("1", "0")],
    };
    assert!(matches!(from_tree(&t), Err(ConvertError::Malformed(_))));
}

// ---------------------------------------------------------------- round trip

/// Normal-form expressions whose tree has a direct inverse come back unchanged (rationals are not
/// parser normal form; they are covered above).
#[test]
fn round_trip_through_the_tree() {
    let corpus = vec![
        int(7),
        neg(sym("x")),
        add(vec![
            pow(sym("x"), int(2)),
            mul(vec![int(2), sym("x")]),
            int(1),
        ]),
        node(Head::Eq, vec![sym("y"), func("sin", vec![sym("x")])]),
        node(Head::Ge, vec![sym("x"), int(0)]),
        func("max", vec![sym("a"), sym("b")]),
        func("cot", vec![sym("x")]),
        call("f", vec![sym("x")]),
        fact(sym("n")),
        node(
            Head::Diff,
            vec![func("exp", vec![sym("x")]), sym("x"), int(1)],
        ),
        node(Head::Integral, vec![sym("f"), sym("x"), int(0), sym("pi")]),
        node(Head::Limit, vec![sym("f"), sym("x"), sym("inf")]),
        node(Head::Sum, vec![sym("k"), sym("k"), int(1), sym("n")]),
        node(
            Head::Taylor,
            vec![func("cos", vec![sym("x")]), sym("x"), int(0), int(6)],
        ),
    ];
    for e in corpus {
        let tree = to_tree(&e).unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let again = back(&tree);
        assert_eq!(again, e);
        assert!(is_normal_form(&again), "{again:?}");
    }
}

/// Every symplex result is valid input again: real symplex output converts without error.
#[test]
fn symplex_results_convert() {
    use symplex::context::Context;
    let ctx = Context::new();
    let inputs = vec![
        add(vec![sym("x"), neg(sym("y"))]),
        div(int(1), add(vec![pow(sym("x"), int(2)), int(1)])),
        pow(func("sqrt", vec![sym("x")]), int(3)),
        node(Head::Lt, vec![sym("x"), int(3)]),
        dec(15, -1),
    ];
    for e in inputs {
        let ex = ctx.from_tree(&to_tree(&e).expect("converts"));
        let result = from_tree(&ex.to_tree().unwrap());
        assert!(result.is_ok(), "{e:?} → {result:?}");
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
fn a_piecewise_with_relation_conditions_is_a_piecewise_call() {
    let tree = T::Piecewise {
        pieces: vec![
            (s("m"), eq_t(s("r"), num("1", "1"))),
            (s("f"), ne_t(s("r"), num("1", "1"))),
        ],
    };
    let expected = func(
        "piecewise",
        vec![
            sym("m"),
            eq(sym("r"), int(1)),
            sym("f"),
            node(Head::Ne, vec![sym("r"), int(1)]),
        ],
    );
    assert_eq!(back(&tree), expected);
    assert!(is_normal_form(&back(&tree)));
}

#[test]
fn a_final_true_condition_is_the_else_value() {
    let tree = T::Piecewise {
        pieces: vec![(s("m"), eq_t(s("r"), num("1", "1"))), (s("f"), T::BoolTrue)],
    };
    assert_eq!(
        back(&tree),
        func("piecewise", vec![sym("m"), eq(sym("r"), int(1)), sym("f")])
    );
}

#[test]
fn a_piecewise_the_call_cannot_hold_stays_opaque() {
    // A condition that is not a relation, a true condition before the last pair, and a false
    // condition have no `piecewise` call, so the node keeps its engine form.
    for pieces in [
        vec![(
            s("a"),
            T::And {
                args: vec![s("p"), s("q")],
            },
        )],
        vec![(s("a"), T::BoolTrue), (s("b"), eq_t(s("x"), num("0", "1")))],
        vec![(s("a"), T::BoolFalse), (s("b"), T::BoolTrue)],
    ] {
        let got = back(&T::Piecewise { pieces });
        assert!(
            matches!(&got, Expr::Node(Head::Opaque(name), _) if name == "Piecewise"),
            "{got:?}"
        );
    }
}

#[test]
fn a_piecewise_survives_the_round_trip_through_the_tree() {
    for e in [
        func("piecewise", vec![sym("m"), eq(sym("r"), int(1)), sym("f")]),
        func(
            "piecewise",
            vec![
                sym("a"),
                node(Head::Ne, vec![sym("x"), int(0)]),
                sym("b"),
                eq(sym("x"), int(0)),
            ],
        ),
    ] {
        assert_eq!(back(&to_tree(&e).expect("converts")), e);
    }
}

#[test]
fn a_piecewise_with_and_or_conditions_is_a_piecewise_call() {
    let r1 = eq_t(s("r"), num("1", "1"));
    let r2 = ne_t(s("t"), num("0", "1"));
    let r3 = ne_t(s("u"), num("0", "1"));
    let c1 = eq(sym("r"), int(1));
    let c2 = node(Head::Ne, vec![sym("t"), int(0)]);
    let c3 = node(Head::Ne, vec![sym("u"), int(0)]);
    for (condition, expected) in [
        (
            T::And {
                args: vec![r1.clone(), r2.clone()],
            },
            node(Head::And, vec![c1.clone(), c2.clone()]),
        ),
        (
            T::Or {
                args: vec![r1.clone(), r2.clone()],
            },
            node(Head::Or, vec![c1.clone(), c2.clone()]),
        ),
        // Nested conditions of one kind are one flat condition.
        (
            T::And {
                args: vec![
                    T::And {
                        args: vec![r1.clone(), r2.clone()],
                    },
                    r3.clone(),
                ],
            },
            node(Head::And, vec![c1.clone(), c2.clone(), c3.clone()]),
        ),
    ] {
        let got = back(&T::Piecewise {
            pieces: vec![(s("m"), condition), (s("f"), T::BoolTrue)],
        });
        assert!(is_normal_form(&got), "{got:?}");
        assert_eq!(got, func("piecewise", vec![sym("m"), expected, sym("f")]));
    }
}

#[test]
fn a_piecewise_whose_condition_holds_a_negation_stays_opaque() {
    let r = eq_t(s("r"), num("1", "1"));
    let got = back(&T::Piecewise {
        pieces: vec![(
            s("a"),
            T::And {
                args: vec![r.clone(), T::Not { arg: bx(r) }],
            },
        )],
    });
    assert!(
        matches!(&got, Expr::Node(Head::Opaque(name), _) if name == "Piecewise"),
        "{got:?}"
    );
}
