//! The engine's notes, warnings and errors rendered in Spanish; each reads in English as it
//! is, and keeps both across the worker's protocol.

mod common;
use common::*;

use acas_engine::{Domain, EngineError, EngineOp, EngineOutput, EvalSettings};
use acas_i18n::{Lang, Text};

fn solve(text: &str, settings: EvalSettings) -> EngineOutput {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: Vec::new(),
    };
    run(op, settings).expect("solves")
}

fn real() -> EvalSettings {
    EvalSettings {
        domain: Domain::Real,
        ..EvalSettings::default()
    }
}

fn check(text: &str) -> EngineOutput {
    run(EngineOp::Check(typed(text)), EvalSettings::default()).expect("checks")
}

#[track_caller]
fn assert_says(text: &Option<Text>, english: &str, spanish: &str) {
    let text = text.as_ref().expect("a text");
    assert_eq!(text, english);
    assert_eq!(text.render(Lang::Es), spanish);
    let wire = serde_json::to_string(text).expect("serializes");
    let back: Text = serde_json::from_str(&wire).expect("parses");
    assert_eq!(back.render(Lang::Es), spanish);
}

#[test]
fn an_equation_with_no_solutions_says_so() {
    let output = solve("x = x + 1", real());
    assert_says(
        &output.note,
        "No solutions found",
        "No se han encontrado soluciones",
    );
}

#[test]
fn a_verdict_that_cannot_be_decided_says_so() {
    let output = check("[1, 2] = x");
    let note = output.note.expect("a note");
    assert_ne!(note.render(Lang::Es), note.as_str());
}

#[test]
fn an_unsupported_request_reads_in_spanish() {
    let error =
        run(EngineOp::Check(typed("x + 1")), EvalSettings::default()).expect_err("not a relation");
    assert_eq!(
        error,
        EngineError::Unsupported("Check needs a relation".into())
    );
    assert_eq!(
        error.render(Lang::Es),
        "no admitido: Comprobar necesita una relación"
    );
    assert_eq!(error.render(Lang::En), error.to_string());
}

#[test]
fn a_divergence_found_numerically_reads_in_spanish() {
    let op = EngineOp::Approximate {
        expr: typed("int(1/(t + sin(t)), t, 1, inf)"),
        digits: 6,
    };
    let Err(EngineError::Math(message)) = run(op, EvalSettings::default()) else {
        panic!("a math error");
    };
    assert_says(
        &Some(message),
        "the integral diverges at t = inf",
        "la integral diverge en t = inf",
    );
}

#[test]
fn the_conditions_of_a_verdict_read_in_spanish() {
    assert_says(
        &check("x/x = 1").note,
        "holds only where x /= 0",
        "solo vale donde x /= 0",
    );
    assert_says(
        &check("sqrt(x) + 1 > sqrt(x)").note,
        "depends on x: true where x >= 0",
        "depende de x: se cumple donde x >= 0",
    );
}

#[test]
fn matrix_refusals_read_in_spanish() {
    let simplify = |text: &str| EngineOp::Simplify {
        expr: typed(text),
        options: Default::default(),
    };
    for (input, english, spanish) in [
        (
            "[[1,2],[3,4]]*[1,2,3]",
            "cannot multiply a 2x2 matrix by a vector of 3",
            "no se puede multiplicar una matriz 2x2 por un vector de 3",
        ),
        (
            "[1,2]+[1,2,3]",
            "cannot add a vector of 2 and a vector of 3",
            "no se puede sumar un vector de 2 y un vector de 3",
        ),
        (
            "[1,2]^2",
            "a power needs a square matrix, not a vector of 2",
            "una potencia necesita una matriz cuadrada, no un vector de 2",
        ),
    ] {
        let Err(EngineError::Math(message)) = run(simplify(input), EvalSettings::default()) else {
            panic!("{input}: a math error");
        };
        assert_says(&Some(message), english, spanish);
    }
    for (input, english, spanish) in [
        (
            "[[1,2],[2,4]]^-1",
            "the matrix is singular, so it has no inverse",
            "la matriz es singular, así que no tiene inversa",
        ),
        (
            "[[1,2,3],[4,5,6]]^-1",
            "only a square matrix has an inverse; this one is 2x3",
            "solo una matriz cuadrada tiene inversa; esta es 2x3",
        ),
        (
            "[1,2]^-1",
            "only a square matrix has an inverse, not a vector of 2",
            "solo una matriz cuadrada tiene inversa, no un vector de 2",
        ),
        (
            "[[1,2],[3,4]]+1",
            "a matrix and a number cannot be added; use 1*identity_matrix(2)",
            "no se pueden sumar una matriz y un número; usa 1*identity_matrix(2)",
        ),
        (
            "[1,2]+1",
            "a vector and a number cannot be added",
            "no se pueden sumar un vector y un número",
        ),
        (
            "eigenvalues([[1,2,3],[4,5,6],[7,8,10]])",
            "the exact values are roots of a polynomial; Approximate gives them as numbers",
            "los valores exactos son raíces de un polinomio; Aproximar los da como números",
        ),
    ] {
        let output = run(simplify(input), EvalSettings::default()).expect("stays");
        assert_says(&output.warning, english, spanish);
    }
}

#[test]
fn a_symbolic_power_of_a_matrix_asks_in_spanish() {
    let op = EngineOp::Simplify {
        expr: typed("[[2,1],[1,2]]^n"),
        options: Default::default(),
    };
    let output = run(op, EvalSettings::default()).expect("stays");
    assert_says(
        &output.warning,
        "to get a formula, declare n :∈ Integer (0, inf)",
        "para obtener una fórmula, declara n :∈ Integer (0, inf)",
    );
}

#[test]
fn the_refusals_of_the_matrix_functions_read_in_spanish() {
    for (input, english, spanish) in [
        (
            "ln([[1,2],[2,4]])",
            "the matrix is singular, so it has no logarithm",
            "la matriz es singular, así que no tiene logaritmo",
        ),
        (
            "sqrt([[0,1],[0,0]])",
            "no square root of this matrix was found",
            "no se ha encontrado una raíz cuadrada de esta matriz",
        ),
        (
            "exp([[a,b],[c,d]])",
            "the exact matrix is too long to read",
            "la matriz exacta es demasiado larga para leerla",
        ),
        (
            "exp([[1,2,3],[4,5,6],[7,8,10]])",
            "the exact matrix is too long to read; Approximate gives its numbers",
            "la matriz exacta es demasiado larga para leerla; Aproximar da sus números",
        ),
    ] {
        let op = EngineOp::Simplify {
            expr: typed(input),
            options: Default::default(),
        };
        let output = run(op, EvalSettings::default()).expect("stays");
        assert_says(&output.warning, english, spanish);
    }
}
