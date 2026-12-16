//! Trigonometry Expand: the expansion reaches sines and cosines of single symbols (sums,
//! differences, integer multiples, `tan` and `cot` included), keeps the function the input
//! was, and leaves what it cannot expand alone. The meaning is checked numerically at fixed
//! points, so the tests do not depend on the order of the printed terms.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, SimplifyOptions, TrigMode};
use acas_expr::print_canonical;

/// Two points at which the expansions are compared with their inputs, `(x, y, z)` as fractions.
const POINTS: [[&str; 3]; 2] = [["7/10", "13/10", "2/5"], ["-1/3", "5/4", "9/7"]];

/// The canonical text of the one result of Simplify on `text` with Trigonometry `trig`.
fn simplify(text: &str, trig: TrigMode) -> String {
    let response = run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions {
            trig,
            ..SimplifyOptions::default()
        },
    });
    canonical_one(response)
}

/// `text` with every identifier that is one of `x`, `y`, `z` replaced by its value in `point`.
fn at(text: &str, point: &[&str; 3]) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        match word.as_str() {
            "x" => out.push_str(&format!("({})", point[0])),
            "y" => out.push_str(&format!("({})", point[1])),
            "z" => out.push_str(&format!("({})", point[2])),
            other => out.push_str(other),
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphabetic() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A number printed as `0`, `1.5` or `1.5*10^(-12)` as an `f64`.
fn as_f64(text: &str) -> f64 {
    let (mantissa, exponent) = match text.split_once("*10^") {
        Some((m, e)) => (m, e.trim_matches(|c| c == '(' || c == ')')),
        None => (text, "0"),
    };
    let mantissa: f64 = mantissa
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"));
    let exponent: i32 = exponent
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"));
    mantissa * 10f64.powi(exponent)
}

/// `|a - b|` at `point`, approximated to 15 digits.
fn distance(a: &str, b: &str, point: &[&str; 3]) -> f64 {
    let text = format!("abs(({}) - ({}))", at(a, point), at(b, point));
    let response = run_default(EngineOp::Approximate {
        expr: typed(&text),
        digits: 15,
    });
    as_f64(&canonical_one(response))
}

/// Asserts that `a` and `b` agree at every point.
fn assert_equal_functions(a: &str, b: &str) {
    for point in &POINTS {
        let d = distance(a, b, point);
        assert!(d < 1e-9, "{a} and {b} differ by {d} at {point:?}");
    }
}

/// The arguments of every `sin`, `cos`, `tan` and `cot` call in `text`.
fn trig_arguments(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = ["sin(", "cos(", "tan(", "cot("]
        .iter()
        .filter_map(|name| rest.find(name).map(|i| i + name.len()))
        .min()
    {
        let tail = &rest[open..];
        let mut depth = 1;
        let end = tail
            .char_indices()
            .find(|&(_, c)| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                depth == 0
            })
            .map_or(tail.len(), |(i, _)| i);
        found.push(tail[..end].to_string());
        rest = tail;
    }
    found
}

#[test]
fn sums_differences_and_multiples_expand_to_sines_and_cosines_of_symbols() {
    for input in [
        "sin(x+y)",
        "sin(x-y)",
        "cos(x+y)",
        "cos(x-y)",
        "sin(x+y+z)",
        "sin(2*x)",
        "cos(2*x)",
        "sin(3*x)",
        "cos(3*x)",
        "sin(4*x)",
        "sin(6*x)",
        "sin(x+pi/6)",
        "cos(x+pi/3)",
        "sin(2*x+y)",
        "cos(x-2*y)",
    ] {
        let output = simplify(input, TrigMode::Expand);
        for argument in trig_arguments(&output) {
            assert!(
                ["x", "y", "z"].contains(&argument.as_str()),
                "{input} => {output}: the argument `{argument}` is not a symbol"
            );
        }
        assert_equal_functions(input, &output);
    }
}

#[test]
fn tan_and_cot_of_sums_and_multiples_expand_into_quotients() {
    for input in [
        "tan(x+y)", "tan(x-y)", "cot(x+y)", "tan(2*x)", "cot(2*x)", "tan(3*x)",
    ] {
        let output = simplify(input, TrigMode::Expand);
        assert!(
            !output.contains("tan(") && !output.contains("cot("),
            "{input} => {output}"
        );
        for argument in trig_arguments(&output) {
            assert!(
                ["x", "y"].contains(&argument.as_str()),
                "{input} => {output}: the argument `{argument}` is not a symbol"
            );
        }
        assert_equal_functions(input, &output);
    }
}

#[test]
fn parity_and_the_trig_functions_of_numbers_are_folded() {
    let output = simplify("sin(x-y)", TrigMode::Expand);
    assert!(
        !output.contains("(-"),
        "no negated argument is left: {output}"
    );
    let output = simplify("sin(x+pi/6)", TrigMode::Expand);
    assert!(
        !output.contains("pi"),
        "the sine and cosine of pi/6 are evaluated: {output}"
    );
    assert!(output.contains("sqrt(3)"), "{output}");
}

#[test]
fn what_is_not_an_integer_multiple_or_a_sum_stays() {
    for input in [
        "sin(x)", "cos(y)", "tan(x)", "sin(n*x)", "sin(x/2)", "cos(x*y)",
    ] {
        assert_eq!(
            simplify(input, TrigMode::Expand),
            print_canonical(&typed(input)),
            "{input}"
        );
    }
}

#[test]
fn a_product_of_expansions_cancels() {
    assert_eq!(simplify("sin(2*x)/sin(x)", TrigMode::Expand), "2*cos(x)");
}

#[test]
fn a_large_multiple_terminates_and_keeps_its_meaning() {
    let output = simplify("sin(40*x)", TrigMode::Expand);
    assert_equal_functions("sin(40*x)", &output);
}

#[test]
fn auto_and_collect_do_not_expand() {
    assert_eq!(simplify("sin(x+y)", TrigMode::Auto), "sin(x + y)");
    assert_eq!(simplify("tan(x+y)", TrigMode::Auto), "tan(x + y)");
    assert_eq!(
        simplify("sin(x)*cos(y) + cos(x)*sin(y)", TrigMode::Collect),
        "sin(x + y)"
    );
}

#[test]
fn a_list_and_a_relation_expand_part_by_part() {
    let list = simplify("[sin(x+y), cos(2*x)]", TrigMode::Expand);
    assert!(list.starts_with('[') && list.ends_with(']'), "{list}");
    assert!(
        trig_arguments(&list).iter().all(|a| a == "x" || a == "y"),
        "{list}"
    );
    let relation = simplify("sin(2*x) = cos(x+y)", TrigMode::Expand);
    assert!(relation.contains(" = "), "{relation}");
    assert!(
        trig_arguments(&relation)
            .iter()
            .all(|a| a == "x" || a == "y"),
        "{relation}"
    );
}

#[test]
fn the_result_is_one_result_without_a_note() {
    let response = run_default(EngineOp::Simplify {
        expr: typed("sin(x+y)"),
        options: SimplifyOptions {
            trig: TrigMode::Expand,
            ..SimplifyOptions::default()
        },
    });
    let Ok(EngineOutput {
        results,
        note,
        warning: None,
    }) = response
    else {
        panic!("{response:?}");
    };
    assert_eq!(results.len(), 1);
    assert_eq!(note, None);
}
