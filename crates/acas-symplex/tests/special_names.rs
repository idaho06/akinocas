//! The special functions the adapter prints read back as input: every name `from_tree` emits is
//! a known function of the matching arity, each parses to the symplex variant it was printed
//! from, and a printed `Zeta(3)` evaluates. The integer parameter `@n1` is taken as an integer
//! in both domains, unlike the arbitrary constant `@1`.

mod common;
use common::*;

use acas_engine::{Assumption, Domain, EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::build::*;
use acas_expr::names::{builtin_accepts, is_builtin_function};
use acas_expr::{Expr, Head, print_canonical};
use acas_symplex::{from_tree, to_tree};
use symplex::tree::ExprTree as T;

fn num(n: i64) -> T {
    T::Num {
        numer: n.to_string(),
        denom: "1".into(),
    }
}

fn bx(t: T) -> Box<T> {
    Box::new(t)
}

/// Every special-function variant the adapter prints, applied to small integers.
fn trees() -> Vec<T> {
    let arg = || bx(num(3));
    vec![
        T::Erfc { arg: arg() },
        T::LogGamma { arg: arg() },
        T::Digamma { arg: arg() },
        T::LambertW { arg: arg() },
        T::Si { arg: arg() },
        T::Ci { arg: arg() },
        T::Ei { arg: arg() },
        T::Li { arg: arg() },
        T::Zeta { arg: arg() },
        T::Heaviside { arg: arg() },
        T::DiracDelta { arg: arg() },
        T::Apply {
            name: "besselj".into(),
            args: vec![num(2), num(3)],
        },
        T::Beta {
            a: bx(num(2)),
            b: bx(num(3)),
        },
        T::Polygamma {
            n: bx(num(1)),
            arg: bx(num(3)),
        },
        T::KroneckerDelta {
            i: bx(num(2)),
            j: bx(num(3)),
        },
    ]
}

#[test]
fn every_printed_name_is_a_known_function_of_its_arity() {
    let trees = trees();
    assert_eq!(trees.len(), 15);
    for tree in &trees {
        let Expr::Node(Head::Fn(name), args) = from_tree(tree).expect("converts") else {
            panic!("{tree:?} is not a function call");
        };
        assert!(is_builtin_function(name.as_str()), "{name:?}");
        assert!(builtin_accepts(name.as_str(), args.len()), "{name:?}");
    }
}

#[test]
fn a_printed_call_reads_back_as_the_tree_it_came_from() {
    for tree in trees() {
        let printed = print_canonical(&from_tree(&tree).expect("converts"));
        let read = typed(&printed);
        assert_eq!(to_tree(&read).expect("converts"), tree, "{printed}");
    }
}

#[test]
fn the_apery_sum_prints_zeta_and_reads_back() {
    let result = canonical_one(run_default(EngineOp::Simplify {
        expr: typed("sum(1/n^3, n, 1, inf)"),
        options: SimplifyOptions::default(),
    }));
    assert_eq!(result, "Zeta(3)");
    assert_eq!(typed(&result), func("Zeta", vec![int(3)]));
}

#[test]
fn a_typed_zeta_approximates() {
    let got = canonical_one(run_default(EngineOp::Approximate {
        expr: typed("Zeta(3)"),
        digits: 10,
    }));
    assert_eq!(got, "1.202056903");
}

fn simplified(text: &str, settings: EvalSettings) -> String {
    canonical_one(run(
        EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        settings,
    ))
}

fn in_domain(domain: Domain) -> EvalSettings {
    EvalSettings {
        domain,
        ..EvalSettings::default()
    }
}

#[test]
fn an_integer_parameter_is_an_integer_in_both_domains() {
    let cases = [
        ("sin(pi/6 + 2*pi*@n1)", "1/2"),
        ("tan(pi/4 + pi*@n1)", "1"),
        ("cos(2*pi*@n1)", "1"),
        ("cos(2*pi*@n12)", "1"),
    ];
    for domain in [Domain::Real, Domain::Complex] {
        for (input, expected) in cases {
            assert_eq!(
                simplified(input, in_domain(domain)),
                expected,
                "{input} in {domain:?}"
            );
        }
    }
}

#[test]
fn an_arbitrary_constant_is_not_taken_as_an_integer() {
    for domain in [Domain::Real, Domain::Complex] {
        let got = simplified("sin(pi/6 + 2*pi*@1)", in_domain(domain));
        assert!(got.contains("@1"), "{got} in {domain:?}");
    }
}

#[test]
fn a_declaration_of_an_integer_parameter_wins() {
    let settings = EvalSettings {
        assumptions: vec![Assumption::parse("@n1 real").expect("assumption")],
        ..EvalSettings::default()
    };
    let got = simplified("sin(pi/6 + 2*pi*@n1)", settings);
    assert!(got.contains("@n1"), "{got}");
}
