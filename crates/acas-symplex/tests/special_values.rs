//! Warnings for matrix answers that are the ones for general parameter values: the reply of
//! `rank`, `nullspace`, `row_reduce` and `eigenvectors` names the values to check, and says
//! nothing where no value changes the answer.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, Assumption, CancelToken, Engine, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, Env, EnvDef, EvalOrder, EvalSettings, SimplifyOptions, run_ordered,
};
use acas_expr::print_canonical;
use acas_symplex::SymplexEngine;

fn simplify_op(text: &str) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }
}

/// The one result and the warning of a successful response.
fn answer(response: EngineResponse) -> (String, Option<String>) {
    match response {
        Ok(EngineOutput {
            results, warning, ..
        }) if results.len() == 1 => (print_canonical(&results[0]), warning.map(String::from)),
        other => panic!("{other:?}"),
    }
}

fn simplify(text: &str) -> (String, Option<String>) {
    answer(run_default(simplify_op(text)))
}

/// Asserts that `text` warns, and that the warning holds every one of `parts`.
fn assert_warns(text: &str, warning: Option<String>, parts: &[&str]) {
    let warning = warning.unwrap_or_else(|| panic!("{text}: no warning"));
    for part in parts {
        assert!(warning.contains(part), "{text}: {warning:?} lacks {part:?}");
    }
}

#[test]
fn a_special_value_is_named() {
    for (text, parts) in [
        (
            "rank([[1,1],[1,a]])",
            ["rank holds for general a", "check a = 1 separately"],
        ),
        (
            "row_reduce([[a,1]])",
            ["row_reduce holds for general a", "check a = 0 separately"],
        ),
        (
            "nullspace([[1,1],[1,a]])",
            ["nullspace holds for general a", "check a = 1 separately"],
        ),
        (
            "eigenvectors([[1,0,0],[a,1,0],[1,1,2]])",
            ["eigenvectors holds for general a", "a = 0"],
        ),
        // Two eigenvalues become equal and an eigenvector is lost.
        (
            "eigenvectors([[1,0],[1,a]])",
            ["eigenvectors holds for general a", "a = 1"],
        ),
        // At zero the count of vectors stays two, but the two general ones coincide.
        (
            "eigenvectors([[0,a^3],[a,0]])",
            ["eigenvectors holds for general a", "check a = 0 separately"],
        ),
        // The argument is evaluated before it is read.
        (
            "rank([[1,0,0],[a,1,0],[1,1,2]] - identity_matrix(3))",
            ["rank holds for general a", "check a = 0 separately"],
        ),
        (
            "vector(rank([[1,0],[0,a]]), k, 3)",
            ["rank holds for general a", "check a = 0 separately"],
        ),
    ] {
        let (_, warning) = simplify(text);
        assert_warns(text, warning, &parts);
    }
}

#[test]
fn the_answer_is_the_general_one() {
    assert_eq!(simplify("rank([[1,1],[1,a]])").0, "2");
    assert_eq!(simplify("row_reduce([[a,1]])").0, "[[1, 1/a]]");
}

#[test]
fn an_answer_that_holds_for_every_value_has_no_warning() {
    for text in [
        "rank([[1,1],[1,2]])",
        "rank([[a,1]])",
        "rank([[a,1,0],[b,0,1]])",
        "rank([[1/a,1]])",
        "nullspace([[1,0,a],[0,1,b]])",
        "rank([[1,a],[-a,1]])",
        "rank([[cos(t),-sin(t)],[sin(t),cos(t)]])",
        "row_reduce([[cos(t),-sin(t)],[sin(t),cos(t)]])",
        "rank(piecewise([[a]], x > 0, [[1]]))",
        "det([[1,1],[1,a]])",
    ] {
        assert_eq!(simplify(text).1, None, "{text}");
    }
}

#[test]
fn several_parameters_give_the_condition() {
    let text = "rank([[1,0],[0,a*b-1]])";
    let (_, warning) = simplify(text);
    assert_warns(
        text,
        warning,
        &["rank holds for general a, b", "only where", "a*b"],
    );
}

#[test]
fn a_declaration_leaves_out_the_values_it_excludes() {
    let positive = EvalSettings {
        assumptions: vec![Assumption::parse("a > 0").expect("assumption")],
        ..EvalSettings::default()
    };
    let response = run(simplify_op("rank([[1,0],[0,a]])"), positive);
    assert_eq!(answer(response).1, None);
}

#[test]
fn degree_mode_speaks_of_the_typed_angle() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let text = "rank([[1,0],[0,sin(t)]])";
    let (_, warning) = answer(run(simplify_op(text), degrees));
    let warning = warning.expect("a warning");
    assert!(warning.contains("sin(t)"), "{warning}");
    assert!(!warning.contains("pi"), "{warning}");
}

#[test]
fn a_defined_matrix_is_read() {
    let env = Env {
        defs: vec![EnvDef {
            target: typed("N"),
            value: typed("[[1,1],[1,a]]"),
        }],
    };
    let request = EngineRequest {
        env,
        ..request(simplify_op("rank(N)"), EvalSettings::default())
    };
    let response = SymplexEngine::new().run(&request, &CancelToken::new());
    assert_warns("rank(N)", answer(response).1, &["check a = 1 separately"]);
}

#[test]
fn every_operation_that_answers_warns() {
    let text = "rank([[1,1],[1,a]])";
    let solve = EngineOp::Solve {
        expr: typed("x = rank([[1,1],[1,a]])"),
        vars: vec![acas_expr::Name::new("x")],
    };
    for op in [
        EngineOp::Expand {
            expr: typed(text),
            vars: Vec::new(),
        },
        EngineOp::Factor {
            expr: typed(text),
            amount: acas_engine::FactorAmount::default(),
            vars: Vec::new(),
        },
        EngineOp::Approximate {
            expr: typed(text),
            digits: 10,
        },
        solve,
    ] {
        let name = format!("{op:?}");
        let (_, warning) = answer(run_default(op));
        assert_warns(&name, warning, &["check a = 1 separately"]);
    }
}

#[test]
fn the_innermost_first_order_warns_too() {
    let text = "1 + rank([[1,1],[1,a]])";
    let request = EngineRequest {
        order: EvalOrder::InnermostFirst,
        ..request(simplify_op(text), EvalSettings::default())
    };
    let response = run_ordered(&mut SymplexEngine::new(), &request, &CancelToken::new());
    let (result, warning) = answer(response);
    assert_eq!(result, "3");
    assert_warns(text, warning, &["check a = 1 separately"]);
}

#[test]
fn eigenvector_conditions_are_about_eigenvalues_and_listed_once() {
    let text = "eigenvectors([[a,0],[0,b]])";
    assert_eq!(
        simplify(text).1.as_deref(),
        Some("eigenvectors holds for general a, b; it can differ only where a - b = 0"),
        "{text}"
    );
}

#[test]
fn a_condition_carries_no_leading_minus() {
    let text = "row_reduce([[1,0,y],[0,0,z]])";
    assert_eq!(
        simplify(text).1.as_deref(),
        Some("row_reduce holds for general y, z; it can differ only where z = 0"),
        "{text}"
    );
    let text = "rank([[1,0],[0,-b*c]])";
    assert_eq!(
        simplify(text).1.as_deref(),
        Some("rank holds for general b, c; it can differ only where b*c = 0"),
        "{text}"
    );
}

// A condition in many parameters is too long to print, so no work goes into finding one.
#[test]
fn many_parameters_get_the_general_wording_at_once() {
    let text = "rank([[a,0],[0,b*c*d*f*g*h-1]])";
    assert_eq!(
        simplify(text).1.as_deref(),
        Some("rank holds for general a, b, c, d, f, g, h; special values can differ"),
        "{text}"
    );
}

#[test]
fn a_value_in_radicals_is_given_as_the_condition() {
    let text = "rank([[k,2],[1,k]])";
    assert_eq!(
        simplify(text).1.as_deref(),
        Some("rank holds for general k; it can differ only where k^2 - 2 = 0"),
        "{text}"
    );
}

#[test]
fn a_dense_reduction_in_one_parameter_answers_in_time() {
    let text = "row_reduce([[k,1,2,k,0],[3,1,k+1,5,2],[7,k,1,2,k],[0,3,1,k+1,5]])";
    let (_, warning) = simplify(text);
    assert_warns(text, warning, &["row_reduce holds for general k"]);
}

// The condition of a dense matrix in several parameters is too long to print.
#[test]
fn a_dense_matrix_in_several_parameters_gets_the_general_wording() {
    let text = "rank([[a,b,1,2],[c,a,b,1],[1,c,a,b],[b,1,c,a]])";
    assert_eq!(
        simplify(text).1.as_deref(),
        Some("rank holds for general a, b, c; special values can differ"),
        "{text}"
    );
}
