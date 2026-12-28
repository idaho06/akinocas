//! The engine's own functions of several arguments, `RootOf` and `Atan2`: they convert back to
//! the engine's nodes, so a result holding one can be worked with again, and a root without
//! parameters is one number to Approximate.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings, Precision};
use acas_expr::{Expr, Name, parse_canonical, print_canonical};
use acas_symplex::{from_tree, to_tree};
use symplex::tree::ExprTree as T;

fn bx(t: T) -> Box<T> {
    Box::new(t)
}

fn s(name: &str) -> Box<T> {
    bx(T::Symbol { name: name.into() })
}

/// One tree of every function node `from_tree` writes as a named function.
fn function_trees() -> Vec<T> {
    let one: [fn(Box<T>) -> T; 36] = [
        |arg| T::Sqrt { arg },
        |arg| T::Exp { arg },
        |arg| T::Ln { arg },
        |arg| T::Abs { arg },
        |arg| T::Sign { arg },
        |arg| T::Floor { arg },
        |arg| T::Ceiling { arg },
        |arg| T::Sin { arg },
        |arg| T::Cos { arg },
        |arg| T::Tan { arg },
        |arg| T::Asin { arg },
        |arg| T::Acos { arg },
        |arg| T::Atan { arg },
        |arg| T::Sinh { arg },
        |arg| T::Cosh { arg },
        |arg| T::Tanh { arg },
        |arg| T::Asinh { arg },
        |arg| T::Acosh { arg },
        |arg| T::Atanh { arg },
        |arg| T::Erf { arg },
        |arg| T::Gamma { arg },
        |arg| T::Re { arg },
        |arg| T::Im { arg },
        |arg| T::Conjugate { arg },
        |arg| T::Arg { arg },
        |arg| T::Erfc { arg },
        |arg| T::LogGamma { arg },
        |arg| T::Digamma { arg },
        |arg| T::LambertW { arg },
        |arg| T::Si { arg },
        |arg| T::Ci { arg },
        |arg| T::Ei { arg },
        |arg| T::Li { arg },
        |arg| T::Zeta { arg },
        |arg| T::Heaviside { arg },
        |arg| T::DiracDelta { arg },
    ];
    let mut trees: Vec<T> = one.iter().map(|make| make(s("y"))).collect();
    trees.extend([
        T::Beta {
            a: s("y"),
            b: s("z"),
        },
        T::Polygamma {
            n: s("y"),
            arg: s("z"),
        },
        T::KroneckerDelta {
            i: s("y"),
            j: s("z"),
        },
        T::Atan2 {
            y: s("y"),
            x: s("z"),
        },
        T::Max {
            args: vec![*s("y"), *s("z")],
        },
        T::Min {
            args: vec![*s("y"), *s("z")],
        },
        T::RootOf {
            poly: s("x"),
            var: Some(s("x")),
            index: s("k"),
        },
        T::RootOf {
            poly: s("x"),
            var: None,
            index: s("k"),
        },
    ]);
    trees
}

/// Canonical text read back: an engine name such as `RootOf` is a plain call there.
fn read(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

#[test]
fn every_named_function_converts_back_to_its_node() {
    for tree in function_trees() {
        let expr = from_tree(&tree).unwrap_or_else(|e| panic!("{tree:?}: {e}"));
        assert_eq!(to_tree(&expr).as_ref(), Ok(&tree), "{expr:?}");
        // The printed form reads back as a plain call, which converts to the same node.
        let read = read(&print_canonical(&expr));
        assert_eq!(to_tree(&read).as_ref(), Ok(&tree), "{read:?}");
    }
}

fn approximate(text: &str, digits: u32) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: read(text),
        digits,
    }))
}

#[test]
fn a_root_is_approximated_to_the_digits_asked_for() {
    let root = "RootOf(x^3 - 2, x, 0)";
    assert_eq!(approximate(root, 10), "1.259921050");
    assert_eq!(
        approximate(root, 50),
        "1.2599210498948731647672106072782283505702514647015"
    );
}

#[test]
fn every_index_approximates_to_a_root() {
    let mut roots = Vec::new();
    for index in 0..5 {
        let value = approximate(&format!("RootOf(x^5 + 3*x - 5, x, {index})"), 30);
        assert!(!value.contains("RootOf"), "{index}: {value}");
        let residual = approximate(&format!("abs(({value})^5 + 3*({value}) - 5)"), 10);
        assert!(
            residual.parse::<f64>().is_ok_and(|r| r < 1e-20),
            "{index}: {value} leaves {residual}"
        );
        roots.push(value);
    }
    roots.sort();
    roots.dedup();
    assert_eq!(roots.len(), 5);
}

#[test]
fn a_root_with_a_parameter_stays_symbolic() {
    let text = approximate("RootOf(x^5 + a*x - 1/2, x, 0)", 10);
    assert!(text.starts_with("RootOf("), "{text}");
}

#[test]
fn solve_in_a_decimal_precision_gives_numbers_for_the_roots() {
    for precision in [Precision::Approximate, Precision::Mixed] {
        let settings = EvalSettings {
            precision,
            ..EvalSettings::default()
        };
        let op = EngineOp::Solve {
            expr: typed("x^5 + 3*x - 5 = 0"),
            vars: vec![Name::new("x")],
        };
        let (results, _, _) = answer(op, settings);
        assert_eq!(results.len(), 5, "{precision:?}");
        for result in &results {
            assert!(!result.contains("RootOf"), "{precision:?}: {result}");
        }
    }
}
