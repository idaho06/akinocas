//! Check. Results are
//! compared as canonical text.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, Assumption, Capability, Engine, EngineError, EngineOp, EngineOutput, EngineResponse,
    EvalSettings, OpKind,
};
use acas_expr::{Expr, Name, print_canonical};
use acas_symplex::SymplexEngine;

fn settings(text: &str) -> EvalSettings {
    EvalSettings {
        assumptions: text
            .split(',')
            .map(str::trim)
            .filter(|s| *s != "-")
            .map(|s| Assumption::parse(s).unwrap_or_else(|e| panic!("{s}: {e:?}")))
            .collect(),
        ..EvalSettings::default()
    }
}

fn run(settings: EvalSettings, expr: Expr) -> EngineResponse {
    common::run(EngineOp::Check(expr), settings)
}

/// `result | note` as in the fixture, or the response's debug text.
fn check(assumptions: &str, text: &str) -> String {
    match run(settings(assumptions), typed(text)) {
        Ok(EngineOutput {
            results,
            note,
            warning,
        }) if results.len() == 1
            && warning
                .as_deref()
                .is_none_or(|warning| warning.starts_with("the real root is ")) =>
        {
            format!(
                "{} | {}",
                print_canonical(&results[0]),
                note.as_deref().unwrap_or("-")
            )
        }
        other => format!("{other:?}"),
    }
}

/// `(assumptions, relation, expected "result | note")`.
fn golden() -> Vec<(String, String, String)> {
    golden_lines(include_str!("fixtures/check.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (assumptions, input) = left.split_once('|').expect("`assumptions | relation`");
            (
                assumptions.trim().to_string(),
                input.trim().to_string(),
                expected,
            )
        })
        .collect()
}

#[test]
fn golden_verdicts() {
    let mut failures = Vec::new();
    for (assumptions, input, expected) in golden() {
        let got = check(&assumptions, &input);
        if got != expected {
            failures.push(format!(
                "{assumptions} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_holds_s6s_pairs() {
    assert!(golden().len() >= 37);
}

#[test]
fn true_and_false_are_symbols() {
    let verdict = |text: &str| match run(EvalSettings::default(), typed(text)) {
        Ok(EngineOutput { mut results, .. }) => results.remove(0),
        other => panic!("{other:?}"),
    };
    assert_eq!(verdict("1 + 1 = 2"), Expr::Sym(Name::new("true")));
    assert_eq!(verdict("1 + 1 = 3"), Expr::Sym(Name::new("false")));
}

#[test]
fn a_note_names_every_variable_in_order() {
    assert_eq!(check("-", "x + y = 1"), "x + y = 1 | depends on x, y");
}

#[test]
fn check_needs_a_relation() {
    assert!(matches!(
        run(EvalSettings::default(), typed("x + 1")),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn the_capabilities_list_check() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Check))
    );
}

#[test]
fn a_note_leaves_out_bound_variables() {
    // `t` is bound by the integral.
    assert_eq!(
        check("-", "y = x + int(t, t, 0, a)"),
        "y = x + int(t, t, 0, a) | depends on a, x, y"
    );
}

#[test]
fn a_bound_variable_does_not_stop_a_decision() {
    // `k` and `t` are bound by the sum and the integral: these relations hold only numbers.
    assert_eq!(check("-", "sum(k, k, 1, 3) < 7"), "true | -");
    assert_eq!(check("-", "sum(k, k, 1, 3) /= 6"), "false | -");
    assert_eq!(check("-", "int(t, t, 0, 1) < 1"), "true | -");
}

// ---- Multiple-angle identities the library's equality test leaves open ----

const MULTIPLE_ANGLE_IDENTITIES: [&str; 3] = [
    "sin(4*x) = (4*sin(x) - 8*sin(x)^3)*cos(x)",
    "sin(6*x) = (32*sin(x)^5 - 32*sin(x)^3 + 6*sin(x))*cos(x)",
    "sin(8*x) = (8*sin(x) - 80*sin(x)^3 + 192*sin(x)^5 - 128*sin(x)^7)*cos(x)",
];

#[test]
fn a_multiple_angle_identity_is_true() {
    for text in MULTIPLE_ANGLE_IDENTITIES {
        assert_eq!(check("-", text), "true | -", "{text}");
    }
}

#[test]
fn a_multiple_angle_identity_is_true_in_degrees() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let out = run(degrees, typed(MULTIPLE_ANGLE_IDENTITIES[0])).expect("answers");
    assert_eq!(out.results, [Expr::Sym(Name::new("true"))], "{out:?}");
}

#[test]
fn a_near_miss_of_an_identity_is_not_true() {
    for text in [
        "sin(4*x) = (4*sin(x) - 7*sin(x)^3)*cos(x)",
        "sin(4*x) = (4*sin(x) - 8*sin(x)^3)*cos(x) + 1/1000000000",
        "sin(6*x) = (32*sin(x)^5 - 32*sin(x)^3 + 5*sin(x))*cos(x)",
    ] {
        let got = check("-", text);
        assert!(!got.starts_with("true |"), "{text}: {got}");
    }
}

#[test]
fn a_large_multiple_angle_answers() {
    let got = check("-", "sin(100*x) = (2*sin(50*x) + sin(x))*cos(50*x)");
    assert!(!got.starts_with("true |"), "{got}");
}

#[test]
fn matrix_functions_and_integrals_are_evaluated_before_checking() {
    assert_eq!(
        check("-", "det([[a, b], [c, d]]) = det([[a, c], [b, d]])"),
        "true | -"
    );
    assert_eq!(check("-", "int(x, x, 0, 1) = 1/2"), "true | -");
}

#[test]
fn matrices_and_vectors_are_checked_cell_by_cell() {
    for (relation, expected) in [
        (
            "[[1, 0], [0, 1]] . [[2, 0], [0, 2]] = [[2, 0], [0, 2]]",
            "true | -",
        ),
        ("[(x + 1)^2, 2] = [x^2 + 2*x + 1, 2]", "true | -"),
        ("[[1, 2], [3, 4]] = [[1, 2], [3, 5]]", "false | -"),
        // One false cell decides, whatever the others are.
        ("[a, 1] = [b, 2]", "false | -"),
    ] {
        assert_eq!(check("-", relation), expected, "{relation}");
    }
}

#[test]
fn an_undecided_cell_echoes_the_matrix_relation() {
    let relation = "[[a, 1], [0, 1]] = [[b, 1], [0, 1]]";
    assert_eq!(
        check("-", relation),
        format!("{} | could not decide", print_canonical(&typed(relation)))
    );
}

// ---- Undefined sides ----

/// The "result | note" of an echo of `relation` with `note`.
fn echoed(relation: &str, note: &str) -> String {
    format!("{} | {note}", print_canonical(&typed(relation)))
}

#[test]
fn a_relation_with_an_undefined_side_is_undefined() {
    for relation in [
        "0/0 = 0/0",
        "0/0 /= 0/0",
        "0/0 = 1",
        "0/0 /= 1",
        "x + 0/0 = x + 0/0",
        "x + 0/0 /= 1",
        "inf - inf = inf - inf",
        "0/0 < 1",
        "[0/0, 1] = [0/0, 1]",
    ] {
        assert_eq!(
            check("-", relation),
            echoed(relation, "undefined"),
            "{relation}"
        );
    }
}

#[test]
fn two_infinities_are_not_compared() {
    for relation in [
        "inf = inf",
        "-inf = -inf",
        "1/0 = 1/0",
        "1/0 = -1/0",
        "inf = 1/0",
        "inf = inf + 1",
        "inf = 2*inf",
        "x + inf = y + inf",
        "ln(0) = 2*ln(0)",
        "tan(pi/2) = 1/0",
        "inf /= inf",
        "1/0 /= -1/0",
        "inf <= inf",
        "inf < inf + 1",
        "-inf >= -inf",
    ] {
        assert_eq!(
            check("-", relation),
            echoed(relation, "both sides are infinite"),
            "{relation}"
        );
    }
}

#[test]
fn a_cell_of_two_infinities_leaves_the_lists_undecided() {
    let relation = "[inf, 1] = [inf, 1]";
    assert_eq!(check("-", relation), echoed(relation, "could not decide"));
    assert_eq!(check("-", "[inf, 1] = [inf, 2]"), "false | -");
}

#[test]
fn an_infinity_differs_from_its_opposite_and_from_a_number() {
    for (relation, verdict) in [
        ("inf = -inf", "false"),
        ("-inf = inf", "false"),
        ("inf = 1", "false"),
        ("1/0 = 0", "false"),
        ("inf /= -inf", "true"),
        ("inf /= 1", "true"),
    ] {
        assert_eq!(check("-", relation), format!("{verdict} | -"), "{relation}");
    }
}

#[test]
fn a_false_cell_decides_next_to_an_undefined_one() {
    assert_eq!(check("-", "[0/0, 1] = [0/0, 2]"), "false | -");
}

#[test]
fn an_undefined_condition_chooses_no_piecewise_value() {
    for (input, start) in [
        ("piecewise(1, 0/0 = 0/0, 2)", "piecewise("),
        ("10 + piecewise(1, 0/0 = 0/0, 2)", "10 + piecewise("),
    ] {
        let out = common::run(
            EngineOp::Simplify {
                expr: typed(input),
                options: Default::default(),
            },
            EvalSettings::default(),
        );
        let text = common::canonical_one(out);
        assert!(text.starts_with(start), "{input}: {text}");
    }
}

// ---- Vectors and matrices of different or unknown shapes ----

#[test]
fn lists_of_different_shapes_are_not_equal() {
    for relation in [
        "[1, 2] = [1, 2, 3]",
        "[1, 2] = 3",
        "3 = [1, 2]",
        "[[1, 2], [3, 4]] = [[1], [2]]",
        "[] = [1]",
        // Lists of lists with rows of different lengths are compared entry by entry.
        "[[1, 2], [3]] = [[1], [2, 3]]",
    ] {
        assert_eq!(check("-", relation), "false | -", "{relation}");
    }
}

#[test]
fn not_equal_between_lists_is_the_opposite_of_equal() {
    for (relation, expected) in [
        ("[1, 2] /= [1, 3]", "true | -"),
        ("[1, 2] /= 3", "true | -"),
        ("[1, 2] /= [1, 2, 3]", "true | -"),
        ("[x, 2] /= [x, 3]", "true | -"),
        ("[1, 2] /= [1, 2]", "false | -"),
        ("[[1, 2], [3, 4]] /= [[1, 2], [3, 4]]", "false | -"),
    ] {
        assert_eq!(check("-", relation), expected, "{relation}");
    }
}

#[test]
fn a_list_of_unknown_shape_is_not_decided() {
    for relation in [
        "[[1]] = [1]",
        "x = [1, 2]",
        "[1, 2] + 1 = 3",
        "[[1, 2], [2, 4]]^(-1) = 1",
        "[[1, 2], [2, 4]]^(-1) /= 1",
        "[x] /= [y]",
    ] {
        assert_eq!(
            check("-", relation),
            echoed(relation, "could not decide"),
            "{relation}"
        );
    }
}

#[test]
fn vectors_and_matrices_have_no_order() {
    for relation in ["[1, 2] < [1, 3]", "[1, 2] >= 3", "x < [1, 2]"] {
        let response = run(EvalSettings::default(), typed(relation));
        let Err(EngineError::Unsupported(message)) = response else {
            panic!("{relation}: {response:?}");
        };
        assert_eq!(
            message, "Check cannot order vectors or matrices",
            "{relation}"
        );
    }
}

#[test]
fn a_condition_between_lists_of_different_shapes_is_false() {
    let out = common::run(
        EngineOp::Simplify {
            expr: typed("piecewise(1, [1, 2] = [1, 2, 3], 2)"),
            options: Default::default(),
        },
        EvalSettings::default(),
    );
    assert_eq!(common::canonical_one(out), "2");
}

#[test]
fn an_undefined_side_against_a_list_is_undefined() {
    for relation in [
        "[1, 2] = 0/0",
        "0/0 = [1, 2]",
        "[1, 2] /= 0/0",
        "[1, 2] = x + 0/0",
    ] {
        assert_eq!(
            check("-", relation),
            echoed(relation, "undefined"),
            "{relation}"
        );
    }
}

#[test]
fn an_undecided_check_echoes_the_relation_as_asked() {
    // The echo is the relation with its integer calls evaluated, in the session's angle unit.
    let degree = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    for (input, expected) in [
        ("sin(x) = 1/2", "sin(x) = 1/2"),
        ("sin(2*x + 30) = gcd(3, 2)", "sin(2*x + 30) = 1"),
        ("asin(x) = 30", "asin(x) = 30"),
        (
            "x = gcd(4, 6) + det([[1, 2], [3, 4]])",
            "x = 2 + det([[1, 2], [3, 4]])",
        ),
    ] {
        for settings in [EvalSettings::default(), degree.clone()] {
            let output = run(settings, typed(input)).expect("an undecided check answers");
            assert_eq!(output.results.len(), 1, "{input}");
            assert_eq!(print_canonical(&output.results[0]), expected, "{input}");
            assert!(output.note.is_some(), "{input}");
        }
    }
}

// ---- values for general parameters ----

#[test]
fn a_parameter_inside_a_generic_call_leaves_check_undecided() {
    for (relation, call) in [
        ("rank([[k, 1], [1, 1]]) = 2", "rank"),
        ("rank([[k, 1], [1, 1]]) /= 2", "rank"),
        ("rank([[k, 1], [1, 1]]) > 1", "rank"),
        (
            "element(row_reduce([[k, 1], [1, 1]]), 2, 2) = 0",
            "row_reduce",
        ),
        ("nullspace([[k, 1], [1, 1]]) = []", "nullspace"),
        (
            "element(element(element(eigenvectors([[k, 1], [0, 2]]), 2), 2), 2) = 1",
            "eigenvectors",
        ),
    ] {
        let expected = format!(
            "{} | could not decide: the value of {call} is the one for general k",
            print_canonical(&typed(relation))
        );
        assert_eq!(check("-", relation), expected, "{relation}");
    }
}

#[test]
fn a_generic_call_of_numbers_is_decided() {
    assert_eq!(check("-", "rank([[1, 2], [2, 4]]) = 1"), "true | -");
    assert_eq!(check("-", "rank([[1, 2], [2, 4]]) = pi"), "false | -");
}

#[test]
fn the_undecided_note_names_the_parameter() {
    let got = check("-", "rank([[m, 1], [1, 1]]) = 2");
    assert!(got.ends_with("the one for general m"), "{got}");
}

// ---- Sides that are equal once their fractions are combined ----

/// Identities whose two sides differ until the difference is put over one denominator.
const COMBINED_IDENTITIES: [&str; 6] = [
    "(x^2 - y^2)/(x - y) = x + y",
    "1/x + 1/y = (x + y)/(x*y)",
    "a/(a + b) + b/(a + b) = 1",
    "1/(sqrt(x) - sqrt(y)) = (sqrt(x) + sqrt(y))/(x - y)",
    "1/(1 + e^x) + 1/(1 + e^(-x)) = 1",
    "1/(x - y) - 1/(x + y) = 2*y/(x^2 - y^2)",
];

#[test]
fn an_identity_of_fractions_holds_for_every_relation() {
    for identity in COMBINED_IDENTITIES {
        let got = check("-", identity);
        assert!(got.starts_with("true | "), "{identity}: {got}");
        for (head, verdict) in [(">=", "true"), ("<=", "true"), ("/=", "false")] {
            // Only real values are ordered, and a square root is real only for some.
            if head != "/=" && identity.contains("sqrt") {
                continue;
            }
            let relation = identity.replacen(" = ", &format!(" {head} "), 1);
            let got = check("-", &relation);
            assert!(
                got.starts_with(&format!("{verdict} | ")),
                "{relation}: {got}"
            );
        }
    }
}

#[test]
fn a_near_miss_is_not_proven() {
    for relation in [
        "(x^2 - y^2)/(x - y) = x - y",
        "sqrt(x^2) = x",
        "ln(x*y) = ln(x) + ln(y)",
        "1/x + 1/y = 2/(x + y)",
        // The common denominator is zero for every value, so neither side is defined.
        "a/(sin(x)^2 + cos(x)^2 - 1) + b/(sin(x)^2 + cos(x)^2 - 1) = (a + b)/(sin(x)^2 + cos(x)^2 - 1)",
        "(a + b + c)^40 = (a + b + c)^39*(a + b + c) + 1",
    ] {
        let got = check("-", relation);
        assert!(!got.starts_with("true |"), "{relation}: {got}");
    }
}

#[test]
fn a_piecewise_condition_selects_its_branch_by_the_same_proof() {
    let relation = "piecewise(1, 1/x + 1/y = (x + y)/(x*y), 2) = 1";
    assert_eq!(
        check("-", relation),
        "true | holds only where x /= 0, y /= 0"
    );
}

#[test]
fn sides_without_variables_agree_for_every_relation() {
    let identity = "1/(1 + e) + 1/(1 + e^(-1)) = 1";
    assert_eq!(check("-", identity), "true | -");
    for (head, verdict) in [
        (">=", "true"),
        ("<=", "true"),
        (">", "false"),
        ("<", "false"),
        ("/=", "false"),
    ] {
        let relation = identity.replacen(" = ", &format!(" {head} "), 1);
        assert_eq!(
            check("-", &relation),
            format!("{verdict} | -"),
            "{relation}"
        );
    }
}

// ---- Conditions joined by `and` and `or`, and chains ----

#[test]
fn a_condition_is_decided_from_its_parts() {
    let mut failures = Vec::new();
    for (input, expected) in [
        ("2 > 1 and 3 > 1", "true"),
        ("2 > 1 and 1 > 3", "false"),
        ("1 > 2 or 3 > 1", "true"),
        ("0 < 1 < 3", "true"),
        // One part settles the condition although the other stays undecided.
        ("x > 0 and 1 > 2", "false"),
        ("x > 0 or 2 > 1", "true"),
        // Neither part alone settles these.
        ("x < 2 or x > 1", "true"),
        ("x < 1 and x > 2", "false"),
        ("x^2 >= 0 and x^2 + 1 > 0", "true"),
        ("0/0 = 0/0 and 1 > 2", "false"),
    ] {
        let got = check("-", input);
        if got != format!("{expected} | -") && !got.starts_with(&format!("{expected} | ")) {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_undecided_condition_is_echoed_with_a_note() {
    let input = "x > 0 and y > 0";
    let got = check("-", input);
    let (echo, note) = got.split_once(" | ").unwrap_or_else(|| panic!("{got}"));
    assert_eq!(echo, input);
    assert_ne!(note, "-", "{got}");
}

#[test]
fn a_part_outside_its_domain_does_not_hold() {
    // Neither relation holds where the root is not real.
    let got = check("-", "sqrt(x) >= 0 or sqrt(x) < 0");
    assert!(!got.starts_with("true |"), "{got}");
}
