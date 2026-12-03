//! Section 3: which command options symplex can back (ADR 0019).

use crate::{code, run};
use symplex::prelude::{Assumption, Context, Ex};

type Probe = fn(&Context) -> String;

fn p(ctx: &Context, s: &str) -> Ex {
    ctx.parse(s).unwrap_or_else(|e| panic!("parse {s}: {e}"))
}

fn x(ctx: &Context) -> Ex {
    ctx.symbol("x")
}

fn res<T: std::fmt::Display, E: std::fmt::Display>(r: Result<T, E>) -> String {
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("Err: {e}"),
    }
}

fn list(v: &[Ex]) -> String {
    let items: Vec<String> = v.iter().map(|e| e.to_string()).collect();
    format!("[{}]", items.join(", "))
}

fn rows() -> Vec<(&'static str, &'static str, &'static str, Probe)> {
    vec![
        // Factor levels: rational / radical / complex
        ("factor", "x^2 - 2", "factor(x)", |c| p(c, "x^2 - 2").factor(&x(c)).to_string()),
        ("factor", "x^2 - 2", "factor_extension(x, [])", |c| {
            p(c, "x^2 - 2").factor_extension(&x(c), &[]).to_string()
        }),
        ("factor", "x^2 - 2", "factor_extension(x, [sqrt 2])", |c| {
            p(c, "x^2 - 2").factor_extension(&x(c), &[p(c, "sqrt(2)")]).to_string()
        }),
        ("factor", "x^2 + 2", "factor(x)", |c| p(c, "x^2 + 2").factor(&x(c)).to_string()),
        ("factor", "x^2 + 2", "factor_extension(x, [I])", |c| {
            p(c, "x^2 + 2").factor_extension(&x(c), &[p(c, "I")]).to_string()
        }),
        ("factor", "x^2 + 2", "factor_extension(x, [I*sqrt 2])", |c| {
            p(c, "x^2 + 2").factor_extension(&x(c), &[p(c, "I*sqrt(2)")]).to_string()
        }),
        ("factor", "x^2 + 1", "factor_extension(x, [I])", |c| {
            p(c, "x^2 + 1").factor_extension(&x(c), &[p(c, "I")]).to_string()
        }),
        ("factor", "x^4 - 4", "factor(x)", |c| p(c, "x^4 - 4").factor(&x(c)).to_string()),
        ("factor", "x^4 - 4", "factor_extension(x, [sqrt 2])", |c| {
            p(c, "x^4 - 4").factor_extension(&x(c), &[p(c, "sqrt(2)")]).to_string()
        }),
        ("factor", "x^4 - 4", "factor_extension(x, [sqrt 2, I])", |c| {
            p(c, "x^4 - 4")
                .factor_extension(&x(c), &[p(c, "sqrt(2)"), p(c, "I")])
                .to_string()
        }),
        ("factor", "x^2*y - y", "factor_all()", |c| p(c, "x^2*y - y").factor_all().to_string()),
        // Derive's lower amounts: Trivial (common factors) and Squarefree
        ("factor", "7*x + 21*z - 35*y", "factor_terms() (trivial)", |c| {
            let (g, rest) = p(c, "7*x + 21*z - 35*y").factor_terms();
            format!("{g} · ({rest})")
        }),
        ("factor", "6*x^3 + 9*x^2", "factor_terms() (trivial)", |c| {
            let (g, rest) = p(c, "6*x^3 + 9*x^2").factor_terms();
            format!("{g} · ({rest})")
        }),
        ("factor", "6*x^3 + 9*x^2", "content_primitive(x)", |c| {
            let (g, rest) = p(c, "6*x^3 + 9*x^2").content_primitive(&x(c));
            format!("{g} · ({rest})")
        }),
        ("factor", "expand((x^2-1)^2*(x^2-4))", "sqf_list(x) (squarefree)", |c| {
            let e = p(c, "(x^2-1)^2*(x^2-4)").expand();
            match e.sqf_list(&x(c)) {
                Some((k, parts)) => {
                    let ps: Vec<String> =
                        parts.iter().map(|(f, m)| format!("({f})^{m}")).collect();
                    format!("{e} → {k} · {}", ps.join(" · "))
                }
                None => format!("{e} → None"),
            }
        }),
        ("factor", "expand((x^2-1)^2*(x^2-4))", "factor(x) (rational)", |c| {
            p(c, "(x^2-1)^2*(x^2-4)").expand().factor(&x(c)).to_string()
        }),
        // Trig direction: auto / expand / collect
        ("trig", "sin(2*x)", "simplify()", |c| p(c, "sin(2*x)").simplify().to_string()),
        ("trig", "sin(2*x)", "expand_trig()", |c| p(c, "sin(2*x)").expand_trig().to_string()),
        ("trig", "sin(x + y)", "expand_trig()", |c| p(c, "sin(x + y)").expand_trig().to_string()),
        ("trig", "2*sin(x)*cos(x)", "simplify()", |c| {
            p(c, "2*sin(x)*cos(x)").simplify().to_string()
        }),
        ("trig", "2*sin(x)*cos(x)", "trig_combine()", |c| {
            p(c, "2*sin(x)*cos(x)").trig_combine().to_string()
        }),
        ("trig", "sin(x)*cos(y) + cos(x)*sin(y)", "trig_combine()", |c| {
            p(c, "sin(x)*cos(y) + cos(x)*sin(y)").trig_combine().to_string()
        }),
        ("trig", "cos(x)^2 - sin(x)^2", "trig_combine()", |c| {
            p(c, "cos(x)^2 - sin(x)^2").trig_combine().to_string()
        }),
        ("trig", "sin(x)^2", "simplify_trig()", |c| p(c, "sin(x)^2").simplify_trig().to_string()),
        // Branch: principal / real
        ("branch", "(-8)^(1/3)", "parse (principal)", |c| p(c, "(-8)^(1/3)").to_string()),
        ("branch", "(-8)^(1/3)", "eval_decimal(15)", |c| {
            res(p(c, "(-8)^(1/3)").eval_decimal(15))
        }),
        // Derive shows the principal value exactly: 1 + sqrt(3)*i
        ("branch", "(-8)^(1/3)", "simplify()", |c| p(c, "(-8)^(1/3)").simplify().to_string()),
        ("branch", "(-8)^(1/3)", "expand_complex()", |c| {
            p(c, "(-8)^(1/3)").expand_complex().to_string()
        }),
        ("branch", "(-8)^(1/3)", "expand_complex().simplify()", |c| {
            p(c, "(-8)^(1/3)").expand_complex().simplify().to_string()
        }),
        ("branch", "(-1)^(1/2)", "simplify()", |c| p(c, "(-1)^(1/2)").simplify().to_string()),
        ("branch", "-8", "real_root(3)", |c| res(p(c, "-8").real_root(3))),
        ("branch", "-8", "cbrt()", |c| p(c, "-8").cbrt().to_string()),
        ("branch", "x^3 + 8", "solve(x)", |c| res(p(c, "x^3 + 8").solve(&x(c)).map(|v| list(&v)))),
        ("branch", "x^3 + 8", "real_roots(x)", |c| {
            p(c, "x^3 + 8")
                .real_roots(&x(c))
                .map_or("None".into(), |v| list(&v))
        }),
        ("branch", "x^3 + 8 (x real)", "solve(x)", |c| {
            let x = c.symbol_with("x", &[Assumption::Real]).unwrap();
            res(p(c, "x^3 + 8").solve(&x).map(|v| list(&v)))
        }),
        // Expand: what to expand
        ("expand", "(x+1)^3", "expand()", |c| p(c, "(x+1)^3").expand().to_string()),
        ("expand", "ln(a*b)", "expand_log()", |c| p(c, "ln(a*b)").expand_log().to_string()),
        ("expand", "ln(a*b) (a,b > 0)", "expand_log()", |c| {
            for n in ["a", "b"] {
                c.symbol_with(n, &[Assumption::Positive]).unwrap();
            }
            p(c, "ln(a*b)").expand_log().to_string()
        }),
        ("expand", "ln(a*b)", "expand_log_with(force)", |c| {
            p(c, "ln(a*b)").expand_log_with(true).to_string()
        }),
        ("expand", "exp(a + b)", "expand()", |c| p(c, "exp(a + b)").expand().to_string()),
        // Partial fractions
        ("apart", "1/(x^2 - 1)", "partial_fractions(x)", |c| {
            p(c, "1/(x^2 - 1)").partial_fractions(&x(c)).to_string()
        }),
        ("apart", "(x+1)/(x^2*(x-2))", "partial_fractions(x)", |c| {
            p(c, "(x+1)/(x^2*(x-2))").partial_fractions(&x(c)).to_string()
        }),
        ("apart", "1/(x^2 + 1)", "partial_fractions(x)", |c| {
            p(c, "1/(x^2 + 1)").partial_fractions(&x(c)).to_string()
        }),
        // Inequalities
        ("ineq", "abs(3*x + 2) > 5", "solve_for(x)", |c| {
            res(res_bool(c, "abs(3*x + 2) > 5").and_then(|b| b.solve_for(&x(c)).map_err(|e| e.to_string())))
        }),
        ("ineq", "x^2 - 4 < 0", "solve_for(x)", |c| {
            res(res_bool(c, "x^2 - 4 < 0").and_then(|b| b.solve_for(&x(c)).map_err(|e| e.to_string())))
        }),
        ("ineq", "k*x < 12 (k free)", "solve_for(x)", |c| {
            res(res_bool(c, "k*x < 12").and_then(|b| b.solve_for(&x(c)).map_err(|e| e.to_string())))
        }),
        ("ineq", "k*x < 12 (k > 0)", "solve_for(x)", |c| {
            c.symbol_with("k", &[Assumption::Positive]).unwrap();
            res(res_bool(c, "k*x < 12").and_then(|b| b.solve_for(&x(c)).map_err(|e| e.to_string())))
        }),
        ("ineq", "38*42 < 1600", "parse_bool + simplify", |c| {
            res(res_bool(c, "38*42 < 1600").map(|b| b.simplify()))
        }),
    ]
}

fn res_bool(c: &Context, s: &str) -> Result<symplex::prelude::BoolEx, String> {
    c.parse_bool(s).map_err(|e| e.to_string())
}

pub fn section() {
    println!("## 3. Option probes (ADR 0019)\n");
    println!("| option | input | call | result | ms |");
    println!("|---|---|---|---|---|");
    for (group, input, call, probe) in rows() {
        let (cells, ms) = run(1, move |ctx| vec![probe(ctx)]);
        println!(
            "| {group} | {} | {} | {} | {ms} |",
            code(input),
            code(call),
            code(&cells[0])
        );
    }
    println!();
}
