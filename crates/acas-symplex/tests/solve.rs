//! Solve: one entry per solution, and the messages a `solve` call inside an expression hands
//! to the operation around it. Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{
    Capability, Domain, Engine, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings,
    FactorAmount, OpKind, SimplifyOptions,
};
use acas_expr::{Name, print_canonical};
use acas_symplex::SymplexEngine;

fn run_in(settings: EvalSettings, text: &str, vars: &[&str]) -> EngineResponse {
    common::run(
        EngineOp::Solve {
            expr: typed(text),
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        settings,
    )
}

/// The solutions joined by ` ; `, or `(none)` with the note "No solutions found", followed by
/// `! ` and the warning when the empty answer carries one.
fn solve_in(settings: EvalSettings, text: &str, vars: &[&str]) -> String {
    match run_in(settings, text, vars) {
        Ok(EngineOutput {
            results,
            note,
            warning,
        }) if results.is_empty() => {
            assert_eq!(note.as_deref(), Some("No solutions found"), "{text}");
            match warning {
                Some(warning) => format!("(none) ! {warning}"),
                None => "(none)".to_string(),
            }
        }
        Ok(EngineOutput {
            results,
            note: None,
            warning: None,
        }) => results
            .iter()
            .map(print_canonical)
            .collect::<Vec<_>>()
            .join(" ; "),
        other => format!("{other:?}"),
    }
}

fn solve(text: &str, vars: &[&str]) -> String {
    solve_in(EvalSettings::default(), text, vars)
}

/// `(vars, input, expected)`.
fn golden() -> Vec<(Vec<String>, String, String)> {
    golden_lines(include_str!("fixtures/solve.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (vars, input) = left.split_once('|').expect("`vars | input`");
            let vars = vars
                .split(',')
                .map(str::trim)
                .filter(|v| *v != "-")
                .map(String::from)
                .collect();
            (vars, input.trim().to_string(), expected)
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (vars, input, expected) in golden() {
        let vars: Vec<&str> = vars.iter().map(String::as_str).collect();
        let got = solve(&input, &vars);
        if got != expected {
            failures.push(format!(
                "{vars:?} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 12);
}

#[test]
fn complex_roots_are_found_in_the_real_domain_too() {
    // Branch does not apply to Solve, and the domain does not hide complex roots.
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    let expected = "x = -2 ; x = 1 + sqrt(3)*i ; x = 1 - sqrt(3)*i";
    assert_eq!(solve("x^3 = -8", &[]), expected);
    assert_eq!(solve_in(complex, "x^3 = -8", &[]), expected);
}

#[test]
fn the_chosen_variable_is_solved_for() {
    assert_eq!(solve("a*x + b = 0", &["a"]), "a = -(b/x)");
}

#[test]
fn several_variables_need_a_choice() {
    assert!(matches!(
        run_in(EvalSettings::default(), "a*x + b = 0", &[]),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn the_capabilities_list_solve() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Solve))
    );
}

#[test]
fn a_bound_variable_is_no_candidate_for_the_unknown() {
    // The index `k` of the sum is bound, so `x` is the only variable and needs no choice.
    assert_eq!(solve("x = sum(k, k, 1, 3)", &[]), "x = 6");
}

// ---- Linear systems with symbolic coefficients ----

/// The `value` of `name = value` in a one-vector solution, in the order of the vector.
fn entries(text: &str, vars: &[&str]) -> Vec<String> {
    let Ok(EngineOutput {
        results,
        note: None,
        warning: None,
    }) = run_in(EvalSettings::default(), text, vars)
    else {
        panic!("{text}: no solution vector");
    };
    assert_eq!(results.len(), 1, "{text}: one solution vector");
    let acas_expr::Expr::Node(acas_expr::Head::Vector, items) = &results[0] else {
        panic!("{text}: {:?}", results[0]);
    };
    items.iter().map(print_canonical).collect()
}

#[test]
fn two_free_unknowns_are_numbered_in_the_order_of_the_unknowns() {
    let items = entries("[x + y + z = 1, 2*x + 2*y + 2*z = 2]", &["x", "y", "z"]);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0], "x = @1");
    assert_eq!(items[1], "y = @2");
    // The dependent unknown is `1 - @1 - @2` in whatever term order the printer gives it.
    assert!(items[2].starts_with("z = "), "{items:?}");
    for part in ["1", "@1", "@2"] {
        assert!(items[2].contains(part), "{items:?}");
    }
}

#[test]
fn unknowns_are_given_in_any_order_and_answered_in_that_order() {
    assert_eq!(
        entries("[x + y = 27, 2*x + 2*y = 54]", &["y", "x"]),
        ["y = @1", "x = 27 - @1"]
    );
}

#[test]
fn a_system_with_more_names_than_equations_needs_the_unknowns() {
    match run_in(
        EvalSettings::default(),
        "[a*x + b*y = c, d*x + h*y = f]",
        &[],
    ) {
        Err(EngineError::Unsupported(message)) => assert_eq!(
            message,
            "name the unknowns: the system has more variables than equations (use vars)"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_nonlinear_system_is_still_solved() {
    assert_eq!(
        solve("[x^2 + y^2 = 1, y = x]", &["x", "y"]),
        "[x = sqrt(2)/2, y = sqrt(2)/2] ; [x = -(sqrt(2)/2), y = -(sqrt(2)/2)]"
    );
}

#[test]
fn a_numeric_system_keeps_its_answer_with_or_without_the_unknowns() {
    assert_eq!(solve("[x + y = 27, x - y = 5]", &[]), "[x = 16, y = 11]");
    assert_eq!(
        solve("[x + y = 27, x - y = 5]", &["x", "y"]),
        "[x = 16, y = 11]"
    );
}

// ---- The warning of a partial list ----

/// The warning of an answer that lists only principal solutions of a periodic equation.
const PERIODIC: &str =
    "periodic equation: only its principal solutions are listed; try General solve";

fn results_and_warning(text: &str) -> (Vec<String>, Option<String>) {
    let out =
        run_in(EvalSettings::default(), text, &["x"]).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    (
        out.results.iter().map(print_canonical).collect(),
        out.warning,
    )
}

#[test]
fn a_periodic_equation_warns_that_the_list_is_partial() {
    for text in [
        "sin(x) = 1/2",
        "sin(x)^3 = 1/8",
        "sin(x)/x = 0",
        "tan(x) = 1",
        "sin(x) = a",
    ] {
        let (results, warning) = results_and_warning(text);
        assert!(!results.is_empty(), "{text}");
        assert_eq!(warning.as_deref(), Some(PERIODIC), "{text}");
    }
}

#[test]
fn a_periodic_equation_keeps_its_solutions() {
    let (results, _) = results_and_warning("sin(x) = 1/2");
    assert_eq!(results, ["x = pi/6", "x = 5*pi/6"]);
}

#[test]
fn an_answer_that_is_not_a_partial_list_has_no_warning() {
    for text in [
        "x^2 = 4",
        "e^x = 2",
        "asin(x) = pi/6",
        "sin(x)^2 + cos(x)^2 = 1",
    ] {
        assert_eq!(results_and_warning(text).1, None, "{text}");
    }
}

// Matrix arithmetic, matrix functions, integrals and list generators are evaluated before the
// equation is solved, both by the operation and by a `solve` call inside an expression.

/// The Solve answer for `equation` and `vars`, and the Simplify answer for the same `solve`
/// call.
fn solve_both(equation: &str, vars: &[&str]) -> (String, String) {
    let call = format!("solve({equation}, [{}])", vars.join(", "));
    let nested = canonical_one(run_default(EngineOp::Simplify {
        expr: typed(&call),
        options: SimplifyOptions::default(),
    }));
    (solve(equation, vars), nested)
}

fn assert_solves(equation: &str, vars: &[&str], operation: &str, call: &str) {
    assert_eq!(
        solve_both(equation, vars),
        (operation.to_owned(), call.to_owned()),
        "{equation}"
    );
}

#[test]
fn a_matrix_product_is_evaluated_before_solving() {
    assert_solves(
        "[[1, 0], [0, 1]] . [x, y] = [1, 2]",
        &["x", "y"],
        "[x = 1, y = 2]",
        "[x = 1, y = 2]",
    );
    assert_solves(
        "a*[1, 0] + b*[0, 1] = [2, 3]",
        &["a", "b"],
        "[a = 2, b = 3]",
        "[a = 2, b = 3]",
    );
}

#[test]
fn a_determinant_is_evaluated_before_solving() {
    assert_solves("det([[k, 1], [1, 1]]) = 0", &["k"], "k = 1", "[k = 1]");
    assert_solves("det([[k, 1], [1, 1]]) > 0", &["k"], "k > 1", "[k > 1]");
}

#[test]
fn an_integral_is_evaluated_before_solving() {
    assert_solves("int(m*x, x, 0, 1) = 1", &["m"], "m = 2", "[m = 2]");
}

#[test]
fn solve_general_evaluates_a_determinant() {
    let response = run_default(EngineOp::SolveGeneral {
        expr: typed("det([[k, 1], [1, 1]]) = 0"),
        var: Some(Name::new("k")),
        interval: None,
    });
    assert_eq!(canonical_one(response), "k = 1");
}

#[test]
fn a_list_generator_is_evaluated_before_solving() {
    assert_eq!(
        solve(
            "vector(a*x^3 + b*x^2 + c*x + d, x, 0, 3) = [0, 0, 0, 0]",
            &["a", "b", "c", "d"]
        ),
        "[a = 0, b = 0, c = 0, d = 0]"
    );
    // det [[1 + m, 2 + m], [2 + m, 4 + m]] = m.
    assert_eq!(
        solve("det(vector(vector(r*c + m, c, 2), r, 2)) = 1", &["m"]),
        "m = 1"
    );
}

#[test]
fn a_scalar_side_is_not_simplified_before_solving() {
    // Cancelling `x - 1` would lose the pole.
    assert_eq!(solve("(x^2 - 1)/(x - 1) = 0", &["x"]), "x = -1");
}

#[test]
fn a_component_inside_an_integer_call_is_a_number() {
    assert_eq!(solve("x = mod(element([7, 3], 1), 4)", &["x"]), "x = 3");
}

#[test]
fn a_determinant_of_computed_rows_is_evaluated_before_solving() {
    assert_solves("det([[1, 0]*k, [0, 1]]) = 0", &["k"], "k = 0", "[k = 0]");
}

#[test]
fn a_matrix_equation_is_the_system_of_its_cells() {
    assert_solves(
        "[[x + 1, 2], [3, y]] = [[4, 2], [3, 5]]",
        &["x", "y"],
        "[x = 3, y = 5]",
        "[x = 3, y = 5]",
    );
}

#[test]
fn a_name_that_a_product_drops_is_still_an_unknown() {
    // Without named unknowns, `z` or `y` has only zero coefficients, so it is free.
    for (equation, expected) in [
        (
            "[[-6, -6, 0], [3, 3, 0], [0, 0, 0]] . [x, y, z] = [0, 0, 0]",
            "[x = @1, y = -@1, z = @3]",
        ),
        (
            "[[-1, 0, 1], [0, 0, 0], [1, 0, -1]] . [x, y, z] = [0, 0, 0]",
            "[x = @1, y = @2, z = @1]",
        ),
        (
            "[[1, 0], [0, 0]] . [[x], [y]] = [[1], [0]]",
            "[x = 1, y = @2]",
        ),
    ] {
        assert_eq!(solve(equation, &[]), expected, "{equation}");
    }
}

#[test]
fn a_name_that_a_product_drops_counts_when_the_unknowns_are_not_named() {
    // `a` is a parameter: with `z` there are more names than equations.
    let got = solve(
        "[[-1, 0, 0], [a, -1, 0], [1, 1, 0]] . [x, y, z] = [0, 0, 0]",
        &[],
    );
    assert!(got.contains("name the unknowns"), "{got}");
}

#[test]
fn a_list_of_equations_takes_the_names_that_evaluating_leaves() {
    assert_eq!(
        solve("[element([a, b], 1) = 1, c = 2]", &[]),
        "[a = 1, c = 2]"
    );
}

#[test]
fn matrices_of_different_shapes_are_refused_with_both_shapes() {
    for (equation, shapes) in [
        ("[[x, 2], [3, 4]] = [[1, 2, 3], [4, 5, 6]]", ["2x2", "2x3"]),
        ("[[x], [2]] = [1, 2]", ["2x1", "vector of 2"]),
    ] {
        let got = solve(equation, &["x"]);
        assert!(
            shapes.iter().all(|shape| got.contains(shape)),
            "{equation}: {got}"
        );
    }
}

#[test]
fn a_matrix_against_a_scalar_is_refused() {
    let got = solve("[[x, 2], [3, 4]] = 1", &["x"]);
    assert!(got.contains("against a scalar"), "{got}");
}

// An unknown that the equation does not hold.

#[test]
fn an_unknown_that_is_not_in_the_equation_is_refused_by_name() {
    for equation in ["x = 1", "x = x", "x^2 > 1"] {
        let (operation, call) = solve_both(equation, &["q"]);
        for got in [operation, call] {
            assert!(got.contains("q does not occur"), "{equation}: {got}");
        }
    }
    let response = run_default(EngineOp::SolveGeneral {
        expr: typed("x = 1"),
        var: Some(Name::new("q")),
        interval: None,
    });
    assert!(
        matches!(&response, Err(EngineError::Unsupported(m)) if m.contains("q does not occur")),
        "{response:?}"
    );
}

#[test]
fn an_unknown_that_cancels_while_evaluating_occurs() {
    // det [[x + 1, x], [1, 1]] = 1.
    assert_eq!(solve("det([[x + 1, x], [1, 1]]) = 1", &["x"]), "x = @1");
}

#[test]
fn an_equation_without_names_and_a_system_take_any_unknown() {
    assert_eq!(solve("1 = 2", &["x"]), "(none)");
    assert_eq!(solve("x = x", &["x"]), "x = @1");
    assert_eq!(solve("[x = 1]", &["x", "q"]), "[x = 1, q = @2]");
}

#[test]
fn a_system_that_cannot_be_solved_says_so_in_the_users_terms() {
    let got = solve("[sin(x) + y = 1, x*cos(y) = 2]", &["x", "y"]);
    assert!(got.contains("system cannot be solved"), "{got}");
    assert!(!got.contains("solve_system_ex"), "{got}");
}

#[test]
fn a_system_with_infinitely_many_solutions_says_so_in_the_users_terms() {
    const CANNOT_LIST: &str =
        "this system has infinitely many solutions, which the solver cannot list";
    // Without unknowns, `a` is one of them, so the advice is to name them.
    let advised = format!(
        "{CANNOT_LIST}; name the unknowns (use vars) so that other names count as parameters"
    );
    for (system, vars, expected) in [
        (
            "[-x = 0, a*x - y = 0, x + y = 0]",
            &[][..],
            advised.as_str(),
        ),
        ("[x^2 = 1, 0*z = 0]", &["x", "z"][..], CANNOT_LIST),
    ] {
        match run_in(EvalSettings::default(), system, vars) {
            Err(EngineError::Math(message)) => assert_eq!(message, expected, "{system}"),
            other => panic!("{system}: {other:?}"),
        }
    }
    assert_eq!(
        solve("[-x = 0, a*x - y = 0, x + y = 0]", &["x", "y"]),
        "[x = 0, y = 0]"
    );
}

#[test]
fn the_roots_of_a_characteristic_polynomial() {
    let mut roots: Vec<String> = solve("charpoly([[2, 0], [0, 3]]) = 0", &["w"])
        .split(" ; ")
        .map(str::to_owned)
        .collect();
    roots.sort();
    assert_eq!(roots, ["w = 2", "w = 3"]);
    // The unknown is only in the value of `charpoly`, not in what was asked.
    assert_eq!(
        solve("charpoly([[a, 0], [0, 3]]) = 0", &["w"]),
        solve("w^2 - (a + 3)*w + 3*a = 0", &["w"])
    );
}

// ---- rank and nullspace ----

/// Asserts that `text` cannot be solved because an unknown is inside a call of `name`.
fn assert_refused_inside(text: &str, vars: &[&str], name: &str) {
    let response = run_in(EvalSettings::default(), text, vars);
    let message = format!("cannot solve for k inside {name}");
    assert!(
        matches!(&response, Err(EngineError::Unsupported(got)) if got.starts_with(&message)),
        "{text}: {response:?}"
    );
}

#[test]
fn an_unknown_inside_rank_or_nullspace_is_refused() {
    assert_refused_inside("rank([[k, 1], [1, 1]]) = 1", &["k"], "rank");
    assert_refused_inside(
        "element(nullspace([[k, 1]]), 1, 1) = 2",
        &["k"],
        "nullspace",
    );
    // Without named unknowns every name is one.
    assert_refused_inside("rank([[k, 1], [1, 1]]) = 1", &[], "rank");
    assert_refused_inside("rank([[k, 1], [1, 1]]) > 1", &["k"], "rank");
}

#[test]
fn general_solve_refuses_an_unknown_inside_rank() {
    let response = common::run(
        EngineOp::SolveGeneral {
            expr: typed("rank([[k, 1], [1, 1]]) = 1"),
            var: Some(Name::new("k")),
            interval: None,
        },
        EvalSettings::default(),
    );
    assert!(
        matches!(&response, Err(EngineError::Unsupported(got)) if got.contains("inside rank")),
        "{response:?}"
    );
}

#[test]
fn a_solve_call_refuses_an_unknown_inside_rank() {
    let response = common::run(
        EngineOp::Simplify {
            expr: typed("solve(rank([[k, 1], [1, 1]]) = 1, k)"),
            options: SimplifyOptions::default(),
        },
        EvalSettings::default(),
    );
    assert!(
        matches!(&response, Err(EngineError::Unsupported(got)) if got.contains("inside rank")),
        "{response:?}"
    );
}

#[test]
fn an_unknown_outside_rank_is_solved() {
    let response = run_default(EngineOp::Solve {
        expr: typed("x = rank([[k, 1], [1, 1]])"),
        vars: vec![Name::new("x")],
    });
    let Ok(output) = response else {
        panic!("{response:?}");
    };
    assert_eq!(print_canonical(&output.results[0]), "x = 2");
    assert_eq!(
        output.warning.as_deref(),
        Some("rank holds for general k; check k = 1 separately")
    );
    assert_eq!(solve("rank([[1, 0], [0, 1]]) * x = 4", &["x"]), "x = 2");
}

#[test]
fn an_unknown_inside_row_reduce_or_eigenvectors_is_refused() {
    assert_refused_inside(
        "element(row_reduce([[k, 1], [1, 1]]), 2, 2) = 0",
        &["k"],
        "row_reduce",
    );
    assert_refused_inside(
        "element(rref([[k, 1], [1, 1]]), 2, 2) = 0",
        &[],
        "row_reduce",
    );
    assert_refused_inside(
        "element(element(element(eigenvectors([[k, 1], [0, 2]]), 2), 2), 1) = 1",
        &["k"],
        "eigenvectors",
    );
}

#[test]
fn an_unknown_outside_row_reduce_is_solved() {
    assert_eq!(
        solve(
            "element(row_reduce([[1, 2], [3, 4]]), 1, 1) * x = 4",
            &["x"]
        ),
        "x = 4"
    );
}

// ---- The messages of a solve inside an expression ----

/// The warning and the note of `op` under `assumptions`.
fn messages(op: EngineOp, assumptions: &[&str]) -> (Option<String>, Option<String>) {
    let settings = declared(EvalSettings::default(), assumptions);
    let out = common::run(op, settings).unwrap_or_else(|e| panic!("{e:?}"));
    (out.warning, out.note)
}

fn simplify_messages(text: &str, assumptions: &[&str]) -> (Option<String>, Option<String>) {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    messages(op, assumptions)
}

#[test]
fn a_periodic_solve_inside_an_expression_keeps_its_warning() {
    let expr = || typed("solve(sin(x) = 1/2, x)");
    for op in [
        EngineOp::Simplify {
            expr: expr(),
            options: SimplifyOptions::default(),
        },
        EngineOp::Expand {
            expr: expr(),
            vars: vec![],
        },
        EngineOp::Factor {
            expr: expr(),
            amount: FactorAmount::Rational,
            vars: vec![],
        },
        EngineOp::Approximate {
            expr: expr(),
            digits: 10,
        },
    ] {
        let name = format!("{op:?}");
        assert_eq!(messages(op, &[]).0.as_deref(), Some(PERIODIC), "{name}");
    }
}

#[test]
fn two_periodic_solves_give_one_warning() {
    let text = "[solve(sin(x) = 1/2, x), solve(cos(x) = 1/2, x)]";
    assert_eq!(simplify_messages(text, &[]).0.as_deref(), Some(PERIODIC));
}

#[test]
fn a_solve_inside_an_expression_counts_what_its_declaration_leaves_out() {
    let (warning, _) = simplify_messages("solve(x^2 = 4, x)", &["x > 0"]);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside x > 0 left out")
    );
    let (_, note) = simplify_messages("solve(x^2 = 4, x)", &["x > 10"]);
    assert_eq!(
        note.as_deref(),
        Some("No solutions with x > 10 (2 left out)")
    );
}

#[test]
fn a_complete_solve_inside_an_expression_is_silent() {
    assert_eq!(simplify_messages("solve(x^2 = 4, x)", &[]), (None, None));
}

#[test]
fn two_solves_that_leave_the_same_out_give_one_note() {
    let text = "[solve(x^2 = 4, x), solve(x^2 = 9, x)]";
    let (_, note) = simplify_messages(text, &["x > 10"]);
    assert_eq!(
        note.as_deref(),
        Some("No solutions with x > 10 (2 left out)")
    );
}

/// Equations whose roots, solved as written, are bound by one of the solver's own symbols.
const HALF_ANGLE_EQUATIONS: [&str; 2] = [
    "4*cos(x)^4 - 4*cos(x)^2 + 2*sin(x)^2 + 2*cos(x)^2 + 1 = 0",
    "(cos(x) + sin(x))^2 + (-cos(x) + sin(x))^2 + (1 - 2*cos(x)^2)^2 = 0",
];

#[test]
fn a_trigonometric_quartic_gives_readable_solutions() {
    for text in HALF_ANGLE_EQUATIONS {
        let out = run_in(EvalSettings::default(), text, &["x"])
            .unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(out.results.len(), 8, "{text}: {out:?}");
        for result in &out.results {
            let printed = print_canonical(result);
            assert!(printed.contains("asin("), "{text}: {printed}");
        }
        let warning = out.warning.unwrap_or_default();
        assert!(warning.contains("periodic equation"), "{text}: {warning}");
    }
}

#[test]
fn an_equation_with_no_readable_roots_is_echoed() {
    let op = EngineOp::Solve {
        expr: typed("sin(x)^3 + cos(x) = 1/3"),
        vars: vec![Name::new("x")],
    };
    let out = run(op, EvalSettings::default()).expect("solve");
    let results: Vec<String> = out.results.iter().map(print_canonical).collect();
    assert_eq!(results, ["sin(x)^3 + cos(x) - 1/3 = 0"]);
    assert!(
        out.warning
            .unwrap_or_default()
            .starts_with("could not solve")
    );
}
