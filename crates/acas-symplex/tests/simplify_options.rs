//! Simplify options: Trigonometry, Logarithm and Branch (implementation-plan P4.10; ADR 0019,
//! 0024; S6 §4; derive-reference §2b check 4, §5; research/phase4-probes.md). Results are
//! compared as canonical text.

use acas_engine::{
    Assumption, Branch, CancelToken, Capability, Domain, Engine, EngineOp, EngineOutput,
    EngineRequest, EngineResponse, EvalSettings, LogMode, SimplifyOptions, TrigMode,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(options: SimplifyOptions, settings: EvalSettings, text: &str) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr: typed(text),
            options,
        },
        env: Default::default(),
        settings,
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

/// The canonical text of the one result.
fn simplify(options: SimplifyOptions, settings: EvalSettings, text: &str) -> String {
    match run(options, settings, text) {
        Ok(EngineOutput { results, .. }) if results.len() == 1 => print_canonical(&results[0]),
        other => panic!("{text} with {options:?}: {other:?}"),
    }
}

/// Reads `trig=expand,log=collect` (or `-`) into options.
fn options(text: &str) -> SimplifyOptions {
    let mut options = SimplifyOptions::default();
    for item in text.split(',').map(str::trim).filter(|s| *s != "-") {
        let (key, value) = item.split_once('=').expect("`key=value`");
        match (key, value) {
            ("trig", "auto") => options.trig = TrigMode::Auto,
            ("trig", "expand") => options.trig = TrigMode::Expand,
            ("trig", "collect") => options.trig = TrigMode::Collect,
            ("log", "auto") => options.log = LogMode::Auto,
            ("log", "expand") => options.log = LogMode::Expand,
            ("log", "collect") => options.log = LogMode::Collect,
            ("branch", "principal") => options.branch = Branch::Principal,
            ("branch", "real") => options.branch = Branch::Real,
            ("branch", "any") => options.branch = Branch::Any,
            _ => panic!("unknown option {item}"),
        }
    }
    options
}

/// Reads `a > 0, b > 0` (or `-`) into real-domain settings with those assumptions.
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

/// `(options, assumptions, input, expected canonical text)` from
/// tests/fixtures/simplify_options.txt.
fn golden() -> Vec<(String, String, String, String)> {
    include_str!("fixtures/simplify_options.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (left, expected) = l.split_once("==>").expect("`… ==> expected`");
            let parts: Vec<&str> = left.split('|').map(str::trim).collect();
            let [opts, assumptions, input] = parts.as_slice() else {
                panic!("`options | assumptions | input`: {l}")
            };
            (
                opts.to_string(),
                assumptions.to_string(),
                input.to_string(),
                expected.trim().to_string(),
            )
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (opts, assumptions, input, expected) in golden() {
        let got = match run(options(&opts), settings(&assumptions), &input) {
            Ok(EngineOutput { results, .. }) if results.len() == 1 => print_canonical(&results[0]),
            other => format!("{other:?}"),
        };
        if got != expected {
            failures.push(format!(
                "{opts} | {assumptions} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_covers_every_mode() {
    let rows = golden();
    for mode in [
        "trig=expand",
        "trig=collect",
        "log=expand",
        "log=collect",
        "branch=principal",
        "branch=real",
        "branch=any",
    ] {
        assert!(rows.iter().any(|(o, ..)| o.contains(mode)), "{mode}");
    }
}

#[test]
fn principal_is_the_default_branch() {
    assert_eq!(
        simplify(
            SimplifyOptions::default(),
            EvalSettings::default(),
            "(-8)^(1/3)"
        ),
        "1 + sqrt(3)*i"
    );
}

#[test]
fn principal_does_not_split_variables_in_the_complex_domain() {
    // Only numeric roots of negative numbers are made explicit; a complex variable stays whole
    // (symplex's expand_complex on the whole expression would give Re(x) + Im(x)*i).
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    let got = simplify(SimplifyOptions::default(), complex, "x + (-8)^(1/3)");
    assert!(!got.contains("Re(") && !got.contains("Im("), "{got}");
    assert_eq!(
        got,
        simplify(
            SimplifyOptions::default(),
            EvalSettings::default(),
            "x + (-8)^(1/3)"
        )
    );
}

#[test]
fn options_combine() {
    // Each option acts on its own part; the default Simplify would collect `2*sin(a)*cos(a)`
    // back into `sin(2*a)`, so the parts are checked one by one.
    let both = SimplifyOptions {
        trig: TrigMode::Expand,
        log: LogMode::Expand,
        branch: Branch::Real,
    };
    let got = simplify(
        both,
        settings("a > 0, b > 0"),
        "sin(2*a) + ln(a*b) + (-8)^(1/3)",
    );
    for part in ["sin(a)*cos(a)", "ln(a)", "ln(b)"] {
        assert!(got.contains(part), "{part} in {got}");
    }
    // The real cube root of -8; where the constant goes in a non-polynomial sum is the
    // presentation pass's business.
    assert!(got.starts_with("-2 + ") || got.ends_with(" - 2"), "{got}");
    assert!(
        !got.contains("sin(2*a)") && !got.contains("ln(a*b)"),
        "{got}"
    );
}

#[test]
fn the_capabilities_list_the_modes_that_pass() {
    let caps = SymplexEngine::new().capabilities();
    for cap in [
        Capability::Trig(TrigMode::Auto),
        Capability::Trig(TrigMode::Expand),
        Capability::Trig(TrigMode::Collect),
        Capability::Log(LogMode::Auto),
        Capability::Log(LogMode::Expand),
        Capability::Log(LogMode::Collect),
        Capability::Branch(Branch::Principal),
        Capability::Branch(Branch::Real),
        Capability::Branch(Branch::Any),
    ] {
        assert!(caps.supports(&cap), "{cap:?}");
    }
}

#[test]
fn branch_any_respects_assumptions() {
    // With x < 0 declared, Any must not turn sqrt(x^2) into x (it is -x).
    let any = SimplifyOptions {
        branch: Branch::Any,
        ..SimplifyOptions::default()
    };
    assert_eq!(simplify(any, settings("x < 0"), "sqrt(x^2)"), "-x");
}
