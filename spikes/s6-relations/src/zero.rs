//! Section 2: the zero test behind Check (ADR 0018 item 3).
//!
//! Verdict rule probed here:
//! - `equals` or `Equation::is_identity` says `Some(true)` → **true** (for all values);
//! - `equals` says `Some(false)` → **false** (the sides are proved different);
//! - `is_identity` says `Some(false)` → **not always** (fails at some point, so "depends on x");
//! - otherwise → **unknown** ("could not decide").
//!
//! A row is UNSOUND when the verdict claims more than the truth (a blocker); WEAK when the
//! verdict is "unknown" but the truth is known (acceptable, honest).

use crate::{code, run};
use symplex::prelude::{Assumption, Context, Equation, Ex, Props};

#[derive(Clone, Copy, PartialEq)]
enum V {
    True,
    False,
    NotAlways,
    Unknown,
}

impl V {
    fn name(self) -> &'static str {
        match self {
            V::True => "true",
            V::False => "false",
            V::NotAlways => "not always",
            V::Unknown => "unknown",
        }
    }
}

struct Row {
    group: &'static str,
    lhs: &'static str,
    rhs: &'static str,
    /// Symbols declared with an assumption before parsing.
    assume: &'static [(&'static str, Assumption)],
    expected: V,
}

const NONE: &[(&str, Assumption)] = &[];
const AB_POS: &[(&str, Assumption)] = &[("a", Assumption::Positive), ("b", Assumption::Positive)];
const XY_POS: &[(&str, Assumption)] = &[("x", Assumption::Positive), ("y", Assumption::Positive)];
const X_REAL: &[(&str, Assumption)] = &[("x", Assumption::Real)];

fn row(
    group: &'static str,
    lhs: &'static str,
    rhs: &'static str,
    assume: &'static [(&'static str, Assumption)],
    expected: V,
) -> Row {
    Row {
        group,
        lhs,
        rhs,
        assume,
        expected,
    }
}

fn rows() -> Vec<Row> {
    use V::*;
    vec![
        row("number", "38*42", "1596", NONE, True),
        row("number", "38*42", "1600", NONE, False),
        row("number", "175", "615", NONE, False),
        row("number", "1/3 + 1/6", "1/2", NONE, True),
        row("number", "pi", "22/7", NONE, False),
        row("number", "sqrt(8)", "2*sqrt(2)", NONE, True),
        row("number", "sqrt(2) + sqrt(3)", "sqrt(5 + 2*sqrt(6))", NONE, True),
        row("number", "exp(I*pi)", "-1", NONE, True),
        row("number", "gamma(1/3)*gamma(2/3)", "2*pi/sqrt(3)", NONE, True),
        row("number", "(-8)^(1/3)", "-2", NONE, False), // principal branch is 1 + i*sqrt(3)
        row("poly", "(x+1)^2", "x^2 + 2*x + 1", NONE, True),
        row("poly", "(a+b)^3", "a^3 + 3*a^2*b + 3*a*b^2 + b^3", NONE, True),
        row("poly", "(x+1)^2", "x^2 + 1", NONE, NotAlways),
        row("poly", "x", "x + 1", NONE, False),
        row("poly", "2*x + 3", "11", NONE, NotAlways),
        row("rational", "(x^2 - 1)/(x - 1)", "x + 1", NONE, True),
        row("rational", "(1/x + 1/y)/(x + y)", "1/(x*y)", NONE, True),
        row("rational", "1/(x-1) - 1/(x+1)", "2/(x^2 - 1)", NONE, True),
        row("rational", "1/x", "1/(x+1)", NONE, False),
        row("trig", "sin(x)^2 + cos(x)^2", "1", NONE, True),
        row("trig", "sin(2*x)", "2*sin(x)*cos(x)", NONE, True),
        row("trig", "tan(x)", "sin(x)/cos(x)", NONE, True),
        row("trig", "cos(2*x)", "1 - 2*sin(x)^2", NONE, True),
        row("trig", "sin(x + y)", "sin(x)*cos(y) + cos(x)*sin(y)", NONE, True),
        row("trig", "sin(x)", "cos(x)", NONE, NotAlways),
        row("trig", "sin(x)^2", "1", NONE, NotAlways),
        row("log", "ln(a*b)", "ln(a) + ln(b)", NONE, NotAlways),
        row("log", "ln(a*b)", "ln(a) + ln(b)", AB_POS, True),
        row("log", "exp(a + b)", "exp(a)*exp(b)", NONE, True),
        row("log", "exp(ln(x))", "x", NONE, True),
        row("log", "ln(exp(x))", "x", NONE, NotAlways),
        row("log", "ln(exp(x))", "x", X_REAL, True),
        row("radical", "sqrt(x^2)", "x", NONE, NotAlways),
        row("radical", "sqrt(x^2)", "abs(x)", NONE, NotAlways),
        row("radical", "sqrt(x^2)", "abs(x)", X_REAL, True),
        row("radical", "sqrt(x)*sqrt(y)", "sqrt(x*y)", NONE, NotAlways),
        row("radical", "sqrt(x)*sqrt(y)", "sqrt(x*y)", XY_POS, True),
    ]
}

fn opt(b: Option<bool>) -> &'static str {
    match b {
        Some(true) => "T",
        Some(false) => "F",
        None => "?",
    }
}

fn verdict(equals: Option<bool>, identity: Option<bool>) -> V {
    if equals == Some(true) || identity == Some(true) {
        V::True
    } else if equals == Some(false) {
        V::False
    } else if identity == Some(false) {
        V::NotAlways
    } else {
        V::Unknown
    }
}

fn judge(got: V, expected: V) -> &'static str {
    use V::*;
    match (got, expected) {
        (g, e) if g == e => "ok",
        (Unknown, _) => "weak",
        // "not always" is a true (weaker) statement about an equation that never holds
        (NotAlways, False) => "ok (weaker)",
        _ => "**UNSOUND**",
    }
}

fn declare(ctx: &Context, assume: &[(&str, Assumption)]) -> String {
    let mut out = Vec::new();
    for (name, a) in assume {
        let sym = ctx
            .symbol_with(name, &[a.clone()])
            .unwrap_or_else(|e| panic!("declare {name}: {e}"));
        // does the parser pick up the declared symbol?
        let parsed: Ex = ctx.parse(name).expect("parse symbol");
        let prop = match a {
            Assumption::Positive => Props::POSITIVE,
            _ => Props::REAL,
        };
        let held = ctx.query(&parsed, prop) == Some(true) && parsed == sym;
        out.push(format!("{name} {a:?}{}", if held { "" } else { " (LOST)" }));
    }
    out.join(", ")
}

pub fn section() {
    println!("## 2. Zero test for Check (ADR 0018 item 3)\n");
    println!(
        "| group | lhs | rhs | assumptions | equals | is_identity | is_zero(simplify(l−r)) | verdict | expected | judgement | ms |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let mut tally = std::collections::BTreeMap::<String, usize>::new();
    for r in rows() {
        let (lhs, rhs, assume) = (r.lhs, r.rhs, r.assume);
        let (cells, ms) = run(5, move |ctx| {
            let decl = declare(ctx, assume);
            let l = ctx.parse(lhs).expect("parse lhs");
            let rr = ctx.parse(rhs).expect("parse rhs");
            let eq = l.equals(&rr);
            let id = Equation::new(l.clone(), rr.clone()).is_identity();
            let z = (&l - &rr).simplify().is_zero();
            let v = verdict(eq, id);
            vec![
                decl,
                opt(eq).into(),
                opt(id).into(),
                opt(z).into(),
                v.name().into(),
            ]
        });
        let judgement = match cells[4].as_str() {
            "true" => judge(V::True, r.expected),
            "false" => judge(V::False, r.expected),
            "not always" => judge(V::NotAlways, r.expected),
            "unknown" => judge(V::Unknown, r.expected),
            other => {
                if other == "TIMEOUT" {
                    "weak (timeout)"
                } else {
                    "**PANIC**"
                }
            }
        };
        *tally.entry(judgement.to_string()).or_default() += 1;
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {judgement} | {ms} |",
            r.group,
            code(lhs),
            code(rhs),
            cells[0],
            cells[1],
            cells[2],
            cells[3],
            cells[4],
            r.expected.name(),
        );
    }
    println!("\nSummary: {tally:?}\n");
}
