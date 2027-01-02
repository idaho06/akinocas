//! Scenarios of the algebra, calculus, matrix, complex, plot and solver commands driven through the
//! headless MCP server with the real engine, each asserting the exact answer.

mod mcp_server;
use mcp_server::Server;

use serde_json::{Value, json};

/// A server session: tool calls with their own request ids.
struct Chat {
    server: Server,
    next_id: i64,
}

/// The reply of one tool call.
struct Reply {
    error: bool,
    text: String,
    /// The second text block, the SVG picture of a `plot` reply (the helper asks `plot` for
    /// `format: "text"`, which includes it).
    svg: String,
}

impl Chat {
    fn new() -> Self {
        Self::start(Server::spawn(&[]))
    }

    /// A session whose server saves into and opens from `dir`.
    fn in_dir(dir: &std::path::Path) -> Self {
        Self::start(Server::spawn_in(dir, &[]))
    }

    fn start(mut server: Server) -> Self {
        server.handshake();
        Self { server, next_id: 2 }
    }

    /// Calls the tool `name` with `arguments`.
    fn tool(&mut self, name: &str, mut arguments: Value) -> Reply {
        if name == "plot" && arguments.get("format").is_none() {
            arguments["format"] = json!("text");
        }
        let id = self.next_id;
        self.next_id += 1;
        let res = self.server.request(
            id,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        );
        let block = |index: usize| {
            res["result"]["content"]
                .as_array()
                .and_then(|blocks| blocks.get(index))
                .and_then(|block| block["text"].as_str())
                .unwrap_or_default()
                .to_owned()
        };
        let error = res["result"]["isError"] == json!(true) || res.get("error").is_some();
        Reply {
            error,
            text: block(0),
            svg: block(1),
        }
    }

    /// The text of a successful call.
    fn ok(&mut self, name: &str, arguments: Value) -> String {
        let reply = self.tool(name, arguments.clone());
        assert!(!reply.error, "{name} {arguments} failed: {}", reply.text);
        reply.text
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        let (code, _) = self.server.finish();
        assert_eq!(code, Some(0));
    }
}

#[test]
fn algebra_commands_give_the_expected_answers() {
    let mut chat = Chat::new();
    let text = chat.ok(
        "factor",
        json!({"expr": "x^2-12x+35", "amount": "rational"}),
    );
    assert!(text.contains("(x - 5)*(x - 7)"), "{text}");
    let text = chat.ok("factor", json!({"expr": "123454321"}));
    assert!(text.contains("41^2*271^2"), "{text}");
    let text = chat.ok("solve", json!({"expr": "x^2-23x+132=0"}));
    assert!(text.contains("x = 11") && text.contains("x = 12"), "{text}");
    let text = chat.ok("expand", json!({"expr": "(y-13)(y+5)"}));
    assert!(text.contains("y^2 - 8*y - 65"), "{text}");
    let text = chat.ok("solve", json!({"expr": "x^6-1=0"}));
    assert!(
        text.contains("x = -1") && text.contains("sqrt(3)*i/2"),
        "{text}"
    );
    let text = chat.ok("solve", json!({"expr": "3x+5=21"}));
    assert!(text.contains("x = 16/3"), "{text}");
    let text = chat.ok("factor", json!({"expr": "x^4+1", "amount": "radical"}));
    assert!(text.contains("sqrt(2)*x"), "{text}");
    let text = chat.ok("expand", json!({"expr": "(1+i)^13"}));
    assert!(text.contains("-64 - 64*i"), "{text}");
    let text = chat.ok(
        "limit",
        json!({"expr": "(sin(x+h)-sin x)/(x+h-x)", "var": "h", "at": "0", "side": "right"}),
    );
    assert!(text.contains("cos(x)"), "{text}");
}

#[test]
fn decimals_and_matrices_give_the_expected_answers() {
    let mut chat = Chat::new();
    let text = chat.ok("approximate", json!({"expr": "1/7", "digits": 40}));
    assert!(
        text.contains("0.1428571428571428571428571428571428571429"),
        "{text}"
    );
    let text = chat.ok("approximate", json!({"expr": "37/99", "digits": 12}));
    assert!(text.contains("0.373737373737"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "sum(37/100*(1/100)^k,k,0,inf)"}));
    assert!(text.contains("37/99"), "{text}");
    chat.ok(
        "declare_matrix",
        json!({"name": "m", "rows": [["1", "2"], ["3", "4"]]}),
    );
    let text = chat.ok("simplify", json!({"expr": "m*m"}));
    assert!(text.contains("[[7, 10], [15, 22]]"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "m^-1"}));
    assert!(text.contains("[[-2, 1], [3/2, -1/2]]"), "{text}");
}

#[test]
fn a_trailing_equals_stores_the_expression_equal_to_its_simplification() {
    let mut chat = Chat::new();
    let text = chat.ok("append", json!({"expr": "38*42 ="}));
    assert!(
        text.contains("#1") && text.contains("38*42 = 1596"),
        "{text}"
    );
}

#[test]
fn one_over_a_matrix_is_its_inverse_and_the_dot_is_the_product() {
    let mut chat = Chat::new();
    chat.ok(
        "declare_matrix",
        json!({"name": "p", "rows": [["1", "2"], ["3", "4"]]}),
    );
    let text = chat.ok("simplify", json!({"expr": "1/p"}));
    assert!(text.contains("[[-2, 1], [3/2, -1/2]]"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "p.p"}));
    assert!(text.contains("[[7, 10], [15, 22]]"), "{text}");
}

#[test]
fn simplify_reduces_a_complex_power_and_a_nested_fraction() {
    let mut chat = Chat::new();
    let text = chat.ok("simplify", json!({"expr": "(1+i)^13"}));
    assert!(text.contains("-64 - 64*i"), "{text}");
    chat.ok(
        "declare_function",
        json!({"name": "phi", "params": ["x"], "body": "1+1/x"}),
    );
    let text = chat.ok("simplify", json!({"expr": "phi(phi(x))"}));
    assert!(text.contains("2 - 1/(x + 1)"), "{text}");
}

#[test]
fn list_generators_and_commands_over_lists_give_the_expected_answers() {
    let mut chat = Chat::new();
    let text = chat.ok("simplify", json!({"expr": "vector(k^2, k, 1, 5)"}));
    assert!(text.contains("[1, 4, 9, 16, 25]"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "vector(2^n, n, 1, 12)"}));
    assert!(
        text.contains("[2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096]"),
        "{text}"
    );
    // A range that never reaches its bound is the empty list, not an error.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "vector(k, k, 5, 1)"})),
        "[]"
    );
    let text = chat.ok("simplify", json!({"expr": "iterates(1+1/x, x, 1, 4)"}));
    assert!(text.contains("[1, 2, 3/2, 5/3, 8/5]"), "{text}");
    let text = chat.ok(
        "approximate",
        json!({"expr": "iterates(cos x, x, 0.3, 4)", "digits": 10}),
    );
    assert!(
        text.contains("0.9553364891") && text.contains("0.5773340445"),
        "{text}"
    );
    let text = chat.ok("expand", json!({"expr": "vector((a+b)^n, n, 5)"}));
    assert!(text.contains("a^5 + 5*a^4*b"), "{text}");
    let text = chat.ok(
        "derivative",
        json!({"expr": "vector(x^n, n, 4)", "var": "x"}),
    );
    assert!(text.contains("[1, 2*x, 3*x^2, 4*x^3]"), "{text}");
    let text = chat.ok(
        "integrate",
        json!({"expr": "vector(x^n, n, 3)", "var": "x"}),
    );
    assert!(text.contains("[x^2/2, x^3/3, x^4/4]"), "{text}");
    let text = chat.ok(
        "approximate",
        json!({"expr": "vector([n, 1/n], n, 23, 25)", "digits": 33}),
    );
    assert!(
        text.contains("0.043478260869565217391304347826087"),
        "{text}"
    );
}

#[test]
fn newtons_method_with_iterates_gives_the_expected_numbers() {
    let mut chat = Chat::new();
    let text = chat.ok(
        "simplify",
        json!({"expr": "iterates(x - (x^3 - 3x)/diff(x^3 - 3x, x), x, 2, 3)"}),
    );
    assert!(
        text.contains("[2, 16/9, 8192/4725, 1099511627776/634802412825]"),
        "{text}"
    );
    let text = chat.ok(
        "simplify",
        json!({"expr": "vector(x + diff(x^2, x), x, 3)"}),
    );
    assert!(text.contains("[3, 6, 9]"), "{text}");
}

#[test]
fn solve_iterate_factor_and_expand_are_expressions_as_they_are_typed() {
    let mut chat = Chat::new();
    // Solving sin x = 1/2 symbolically, then approximating the solutions.
    let text = chat.ok("simplify", json!({"expr": "solve(sin x = 1/2, x)"}));
    assert_eq!(
        text,
        "[x = pi/6, x = 5*pi/6]\nwarning: periodic equation: only its principal solutions are \
         listed; try General solve"
    );
    let text = chat.ok(
        "approximate",
        json!({"expr": "solve(sin x = 1/2, x)", "digits": 10}),
    );
    assert_eq!(
        text,
        "[x = 0.5235987756, x = 2.617993878]\nwarning: periodic equation: only its principal \
         solutions are listed; try General solve"
    );
    // The entry composes: `append` stores the call, a later command refers to it by `#n`.
    let appended = chat.ok("append", json!({"expr": "solve(x^2 = 4, x)"}));
    assert!(appended.contains("solve(x^2 = 4, x)"), "{appended}");
    let n = appended
        .split_whitespace()
        .find(|word| word.starts_with('#'))
        .expect("the entry number")
        .trim_end_matches(':');
    let text = chat.ok("simplify", json!({"expr": n}));
    assert_eq!(text, "[x = 2, x = -2]");
    // No solution is the empty list, and a system is its solution vector.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "solve(x = x + 1, x)"})),
        "[]"
    );
    assert_eq!(
        chat.ok(
            "simplify",
            json!({"expr": "solve([x+y=27, x-y=5], [x, y])"})
        ),
        "[x = 16, y = 11]"
    );
    // The nth iterate and the iterates up to a repeated value.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "iterate(5-6/x, x, 1.8, 6)"})),
        "473/115"
    );
    assert_eq!(
        chat.ok("simplify", json!({"expr": "iterates(5-6/x, x, 2)"})),
        "[2, 2]"
    );
    let text = chat.ok(
        "approximate",
        json!({"expr": "iterates(5-6/x, x, 1.8)", "digits": 10}),
    );
    assert!(text.starts_with("[1.8, 1.666666667, 1.4,"), "{text}");
    assert!(text.ends_with(", 3, 3]"), "{text}");
    // `factor` and `expand` inside an expression keep their value under Simplify.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "factor(x^2 - 1)"})),
        "(x + 1)*(x - 1)"
    );
    assert_eq!(
        chat.ok("simplify", json!({"expr": "expand((x + 1)^3)"})),
        "x^3 + 3*x^2 + 3*x + 1"
    );
    // A command tool name that is not an expression function keeps its pointer, and a solve
    // without its unknown is an arity error.
    let reply = chat.tool("simplify", json!({"expr": "simplify(x^2)"}));
    assert!(
        reply.error && reply.text.contains("`simplify` tool"),
        "{}",
        reply.text
    );
    assert!(
        chat.tool("simplify", json!({"expr": "solve(x^2 - 1 = 0)"}))
            .error
    );
    // The command forms are not plotted.
    assert!(
        chat.tool("plot", json!({"exprs": ["solve(sin(x) = 1/2, x)"]}))
            .error
    );
}

#[test]
fn a_function_argument_replaces_the_parameter_inside_a_binder() {
    let mut chat = Chat::new();
    chat.ok(
        "declare_function",
        json!({"name": "g", "params": ["x"], "body": "diff(x^3, x)"}),
    );
    chat.ok(
        "declare_function",
        json!({"name": "h", "params": ["k"], "body": "sum(k^2, k, 1, 3)"}),
    );
    // A name as the argument gives the derivative or the sum. A number cannot be a binder's
    // variable: the derivative is evaluated at it, and the index stays.
    let text = chat.ok("simplify", json!({"expr": "g(y)"}));
    assert!(text.contains("3*y^2"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "g(2)"}));
    assert!(text.contains("12"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "h(y)"}));
    assert!(text.contains("14"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "h(5)"}));
    assert!(text.contains("14"), "{text}");
    // The imaginary unit is a value like any other: the derivative is evaluated at it.
    let text = chat.ok("simplify", json!({"expr": "g(i)"}));
    assert!(text.starts_with("-3"), "{text}");
}

#[test]
fn a_root_of_keeps_its_variable_under_a_definition_or_declaration_of_that_name() {
    let mut chat = Chat::new();
    chat.ok("solve", json!({"expr": "x^5 + 3x - 5 = 0"}));
    chat.ok(
        "declare",
        json!({"name": "x", "domain": "real", "interval": "(0, 1)"}),
    );
    let text = chat.ok("simplify", json!({"expr": "#5"}));
    assert_eq!(text.trim(), "x = RootOf(x^5 + 3*x - 5, 4)");
    chat.ok("define", json!({"lhs": "x", "rhs": "3"}));
    let text = chat.ok("simplify", json!({"expr": "#5"}));
    assert_eq!(text.trim(), "3 = RootOf(x^5 + 3*x - 5, 4)");
}

#[test]
fn a_derivative_in_a_function_body_is_evaluated_at_the_argument() {
    let mut chat = Chat::new();
    for (name, params, body) in [
        ("c", vec!["x"], "x^3"),
        ("g", vec!["x"], "diff(c(x), x)"),
        ("slope", vec!["u", "t"], "diff(u, t)"),
        ("d", vec!["x"], "slope(x^2, x)"),
        ("n", vec!["x", "y"], "diff(diff(x^2 y^2, x), y)"),
        ("a", vec!["x"], "int(x^2, x)"),
        ("t", vec!["x"], "taylor(e^x, x, 0, 2)"),
        ("u", vec!["x"], "int(x^x, x)"),
    ] {
        chat.ok(
            "declare_function",
            json!({"name": name, "params": params, "body": body}),
        );
    }
    for (expr, expected) in [
        ("g(2)", "12"),
        ("g(2s)", "12*s^2"),
        ("d(3)", "6"),
        ("n(3, 4)", "48"),
        ("a(3)", "9"),
        ("t(2)", "5"),
        ("vector(g(k), k, 3)", "[3, 12, 27]"),
        ("sum(g(k), k, 1, 3)", "42"),
        ("u(3)", "iterate(int(x^x, x), x, 3, 1)"),
    ] {
        let text = chat.ok("simplify", json!({"expr": expr}));
        assert!(text.starts_with(expected), "{expr}: {text}");
    }
    let text = chat.ok("solve", json!({"expr": "g(s) = 12", "vars": ["s"]}));
    assert!(text.contains("s = 2") && text.contains("s = -2"), "{text}");
    let text = chat.ok("check", json!({"expr": "g(2) = 12"}));
    assert!(text.contains("true"), "{text}");
}

#[test]
fn a_reserved_name_as_an_index_is_an_error_and_another_name_works() {
    let mut chat = Chat::new();
    // `i` is the imaginary unit and cannot be the index of a sum or product.
    for (tool, arguments) in [
        ("simplify", json!({"expr": "sum(i^2, i, 1, 4)"})),
        (
            "sum",
            json!({"expr": "i^2", "var": "i", "lower": "1", "upper": "4"}),
        ),
        (
            "prod",
            json!({"expr": "i", "var": "i", "lower": "1", "upper": "4"}),
        ),
        (
            "limit",
            json!({"expr": "sum(i, i, 1, n)/n^2", "var": "n", "at": "inf"}),
        ),
    ] {
        let reply = chat.tool(tool, arguments.clone());
        assert!(reply.error, "{tool} {arguments}: {}", reply.text);
    }
    let text = chat.ok(
        "sum",
        json!({"expr": "k^2", "var": "k", "lower": "1", "upper": "4"}),
    );
    assert!(text.contains("30"), "{text}");
    let text = chat.ok(
        "prod",
        json!({"expr": "k", "var": "k", "lower": "1", "upper": "4"}),
    );
    assert!(text.contains("24"), "{text}");
}

#[test]
fn complex_numbers_give_the_expected_answers() {
    let mut chat = Chat::new();
    // Powers of i and of 1 + i.
    let text = chat.ok("simplify", json!({"expr": "i^3"}));
    assert!(text.contains("-i"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "(1+i)^3"}));
    assert!(text.contains("2*i - 2"), "{text}");
    // The real and imaginary parts of i^n, as a table.
    let text = chat.ok(
        "simplify",
        json!({"expr": "vector([re(i^n), im(i^n)], n, 0, 3)"}),
    );
    assert!(
        text.contains("[[1, 0], [0, 1], [-1, 0], [0, -1]]"),
        "{text}"
    );
    let text = chat.ok("simplify", json!({"expr": "[re(i^n), im(i^n)]"}));
    assert!(
        text.contains("cos(pi*n/2)") && text.contains("sin(pi*n/2)"),
        "{text}"
    );
    // Division of complex numbers, the modulus, the conjugate and the argument.
    let text = chat.ok("simplify", json!({"expr": "(3+4i)/(1-2i)"}));
    assert!(text.contains("2*i") && text.contains("- 1"), "{text}");
    assert!(!text.contains('/'), "{text}");
    let text = chat.ok("simplify", json!({"expr": "abs(3+4i)"}));
    assert!(text.contains('5'), "{text}");
    let text = chat.ok("simplify", json!({"expr": "conjugate(3+4i)"}));
    assert!(text.contains("4*i") && text.contains('3'), "{text}");
    let text = chat.ok("simplify", json!({"expr": "arg(1+i)"}));
    assert!(text.contains("pi/4"), "{text}");
    // A symbolic numerator comes out in rectangular form.
    let text = chat.ok("simplify", json!({"expr": "(x+i)/(1-2i)"}));
    assert!(!text.contains("1 - 2*i"), "{text}");
}

#[test]
fn infinite_and_undefined_results_are_zoo_and_nan() {
    let mut chat = Chat::new();
    for (tool, expr, expected) in [
        ("simplify", "1/0", "zoo"),
        ("simplify", "tan(pi/2)", "zoo"),
        ("simplify", "cot(0)", "zoo"),
        ("simplify", "0/0", "nan"),
        ("simplify", "inf-inf", "nan"),
        ("simplify", "uinf + 1", "zoo"),
        ("simplify", "undef", "nan"),
        ("approximate", "1/0", "zoo"),
        ("approximate", "0/0", "nan"),
    ] {
        let text = chat.ok(tool, json!({"expr": expr}));
        assert_eq!(text.lines().next(), Some(expected), "{tool} {expr}: {text}");
    }
}

#[test]
fn a_trigonometric_table_has_its_poles() {
    let mut chat = Chat::new();
    chat.ok(
        "set_setting",
        json!({"name": "angle_unit", "value": "degree"}),
    );
    let text = chat.ok(
        "simplify",
        json!({"expr": "vector([sin(n*30),cos(n*30),tan(n*30),cot(n*30)],n,0,6)"}),
    );
    // `cot(0)`, `tan(90)` and `cot(180)` are poles; the other cells are finite.
    assert_eq!(
        text.lines().next().unwrap().matches("zoo").count(),
        3,
        "{text}"
    );
    assert!(text.contains("sqrt(3)/2"), "{text}");
    assert!(
        !text.contains("uinf") && !text.contains("ComplexInfinity"),
        "{text}"
    );
}

#[test]
fn degree_mode_gives_the_same_answers_in_either_evaluation_order() {
    let mut chat = Chat::new();
    chat.ok(
        "set_setting",
        json!({"name": "angle_unit", "value": "degree"}),
    );
    for (expr, expected) in [
        ("lim(sin(x)/x, x, 0)", "pi/180"),
        ("taylor(sin(x), x, 0, 3)", "pi*x/180 - pi^3*x^3/34992000"),
        ("sin(30)", "1/2"),
    ] {
        for order in ["whole", "innermost_first"] {
            let text = chat.ok(
                "simplify",
                json!({"expr": expr, "evaluation_order": order, "transient": true}),
            );
            assert_eq!(text, expected, "{expr} with {order}");
        }
    }
}

#[test]
fn degrees_and_radians_are_units_in_both_angle_modes() {
    let mut chat = Chat::new();
    for (expr, expected) in [
        ("sin(30deg)", "1/2"),
        ("sin(30°)", "1/2"),
        ("30°", "pi/6"),
        ("xdeg", "pi*x/180"),
        ("cos(180 deg)", "-1"),
        ("3rad", "3"),
    ] {
        let text = chat.ok("simplify", json!({"expr": expr}));
        assert_eq!(text.lines().next(), Some(expected), "{expr}: {text}");
    }
    chat.ok(
        "set_setting",
        json!({"name": "angle_unit", "value": "degree"}),
    );
    for (expr, expected) in [
        ("sin(30deg)", "1/2"),
        ("30°", "30"),
        ("1rad", "180/pi"),
        ("sin(pi/6 rad)", "1/2"),
    ] {
        let text = chat.ok("simplify", json!({"expr": expr}));
        assert_eq!(text.lines().next(), Some(expected), "{expr}: {text}");
    }
}

#[test]
fn a_trigonometric_table_typed_with_implicit_functions() {
    let mut chat = Chat::new();
    let text = chat.ok(
        "simplify",
        json!({"expr": "vector([sin(n*30deg),cos(n*30deg),tan(n*30deg),cot(n*30deg)],n,0,6)"}),
    );
    // Seven rows of four cells; `cot(0)`, `tan(90°)` and `cot(180°)` are the three poles.
    let first = text.lines().next().unwrap();
    assert_eq!(first.matches("zoo").count(), 3, "{text}");
    assert!(
        first.starts_with("[[0, 1, 0, zoo], [1/2, sqrt(3)/2,"),
        "{text}"
    );
    assert!(!first.contains("deg"), "{text}");
}

#[test]
fn complex_trig_and_solution_plots_draw() {
    let mut chat = Chat::new();
    let plot = |chat: &mut Chat, args: Value| {
        let reply = chat.tool("plot", args.clone());
        assert!(!reply.error, "plot {args} failed: {}", reply.text);
        reply
    };
    // The circle of i^n and the spiral of (1+i)^n, simplified to cos and sin first.
    let text = chat.ok("simplify", json!({"expr": "[re(i^n), im(i^n)]"}));
    assert!(text.contains("cos") && text.contains("sin"), "{text}");
    let reply = plot(
        &mut chat,
        json!({"exprs": ["[cos(pi*n/2), sin(pi*n/2)]"], "t_min": "0", "t_max": "4"}),
    );
    assert_eq!(
        reply.svg.matches("<path class=\"curve\"").count(),
        1,
        "{}",
        reply.svg
    );
    plot(
        &mut chat,
        json!({"exprs": ["[2^(n/2) cos(pi*n/4), 2^(n/2) sin(pi*n/4)]"], "t_min": "0", "t_max": "8"}),
    );
    // The unit circle as thirteen dots, a ruler of eleven, and the radian circle.
    let reply = plot(
        &mut chat,
        json!({"exprs": ["[cos(x deg), sin(x deg)]"], "t_min": "0", "t_max": "360", "points": 13}),
    );
    assert_eq!(
        reply.svg.matches("class=\"dot\"").count(),
        13,
        "{}",
        reply.svg
    );
    let reply = plot(
        &mut chat,
        json!({"exprs": ["[cos(90 deg), x sin(90 deg)]"], "t_min": "0", "t_max": "1", "points": 11}),
    );
    assert_eq!(
        reply.svg.matches("class=\"dot\"").count(),
        11,
        "{}",
        reply.svg
    );
    plot(
        &mut chat,
        json!({"exprs": ["[cos(x), sin(x)]"], "t_min": "0", "t_max": "2pi"}),
    );
    // sin x between -1.57 and 1.57 drawn parametrically, with the line y = 1/2.
    plot(
        &mut chat,
        json!({"exprs": ["[x, sin(x)]", "[x, 1/2]"], "t_min": "-1.57", "t_max": "1.57"}),
    );
    // A family of parabolas and a table of points.
    let reply = plot(
        &mut chat,
        json!({"exprs": ["vector(x^2 - b*x + 1, b, -3, 3, 0.5)"]}),
    );
    assert_eq!(
        reply.svg.matches("<path class=\"curve\"").count(),
        13,
        "{}",
        reply.svg
    );
    let reply = plot(&mut chat, json!({"exprs": ["[[2, 3], [-1, 1]]"]}));
    assert_eq!(
        reply.svg.matches("class=\"dot\"").count(),
        2,
        "{}",
        reply.svg
    );
}

#[test]
fn linear_systems_give_the_expected_answers() {
    let mut chat = Chat::new();
    // Numbers, then the general solution with symbols (`h` instead of `e`, which is Euler's number).
    let text = chat.ok("solve", json!({"expr": "[x+y=27,x-y=5]"}));
    assert!(text.contains("[x = 16, y = 11]"), "{text}");
    let text = chat.ok(
        "solve",
        json!({"expr": "[a x+b y=c, d x+h y=f]", "vars": ["x", "y"]}),
    );
    assert!(
        text.contains("x = (c*h - b*f)/(a*h - b*d)")
            && text.contains("y = (a*f - c*d)/(a*h - b*d)"),
        "{text}"
    );
    // One symbol among the numbers.
    let text = chat.ok(
        "solve",
        json!({"expr": "[2x+y=k, x-y=1]", "vars": ["x", "y"]}),
    );
    assert!(
        text.contains("x = (k + 1)/3") && text.contains("y = (k - 2)/3"),
        "{text}"
    );
}

#[test]
fn the_general_solution_is_checked_by_substitution() {
    let mut chat = Chat::new();
    chat.ok("append", json!({"expr": "[a x+b y=c, d x+h y=f]"}));
    let text = chat.ok(
        "substitute",
        json!({"expr": "#1", "pairs": [["x", "(c h-b f)/(a h-b d)"], ["y", "(a f-c d)/(a h-b d)"]]}),
    );
    assert!(text.contains("#2"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "#2"}));
    assert!(text.contains("[c = c, f = f]"), "{text}");
}

#[test]
fn dependent_and_inconsistent_systems_use_arbitrary_constants_or_have_no_solution() {
    let mut chat = Chat::new();
    let text = chat.ok(
        "solve",
        json!({"expr": "[x+y=27, 2x+2y=54]", "vars": ["x", "y"]}),
    );
    assert!(text.contains("[x = @1, y = 27 - @1]"), "{text}");
    let text = chat.ok("solve", json!({"expr": "3x+1=3x+1"}));
    assert!(text.contains("x = @1"), "{text}");
    let text = chat.ok("solve", json!({"expr": "[x+y=27, x+y=28]"}));
    assert!(text.contains("No solutions found"), "{text}");
    // A system with more names than equations needs its unknowns named.
    let reply = chat.tool("solve", json!({"expr": "[a x+b y=c, d x+h y=f]"}));
    assert!(reply.error, "{}", reply.text);
    assert!(reply.text.contains("vars"), "{}", reply.text);
    // The constant can be typed back and used.
    let text = chat.ok("simplify", json!({"expr": "27 - @1 + @1"}));
    assert!(text.contains("27"), "{text}");
}

#[test]
fn quotients_cancel_over_all_their_variables() {
    let mut chat = Chat::new();
    let text = chat.ok("simplify", json!({"expr": "(a c g-b c d)/(a g-b d)"}));
    assert_eq!(text.lines().next(), Some("c"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "(x^2-y^2)/(x-y)"}));
    assert_eq!(text.lines().next(), Some("x + y"), "{text}");
    let text = chat.ok("factor", json!({"expr": "c*(a g-b d)/(a g-b d)"}));
    assert_eq!(text.lines().next(), Some("c"), "{text}");
    // Fractions with different denominators are not combined.
    let text = chat.ok("simplify", json!({"expr": "1/x+1/y"}));
    assert_eq!(text.lines().next(), Some("1/x + 1/y"), "{text}");
    // The iterates of `1 + 1/x`, factored, are in lowest terms.
    let text = chat.ok("factor", json!({"expr": "iterates(1+1/x,x,1+1/x,5)"}));
    assert!(text.contains("(3*x + 2)/(2*x + 1)"), "{text}");
    assert!(!text.contains("4*(3*x + 2)"), "{text}");
}

/// The arguments of every `sin`, `cos`, `tan` and `cot` call in `text` are single symbols.
fn only_symbols_in_trig_calls(text: &str) -> bool {
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let before = &rest[..open];
        let close = rest[open..].find(')').map_or(rest.len(), |i| open + i);
        let is_trig = ["sin", "cos", "tan", "cot"]
            .iter()
            .any(|name| before.ends_with(name));
        let argument = &rest[open + 1..close];
        if is_trig && !argument.chars().all(|c| c.is_ascii_lowercase()) {
            return false;
        }
        rest = &rest[open + 1..];
    }
    true
}

#[test]
fn trigonometry_expand_gives_the_identities() {
    let mut chat = Chat::new();
    let expand =
        |chat: &mut Chat, expr: &str| chat.ok("simplify", json!({"expr": expr, "trig": "expand"}));

    // The addition formulas, with trigonometry expand.
    let text = expand(&mut chat, "sin(x+y)");
    assert!(
        text.contains("sin(x)*cos(y)") && text.contains("sin(y)*cos(x)"),
        "{text}"
    );
    let text = expand(&mut chat, "cos(x+y)");
    assert!(
        text.contains("cos(x)*cos(y)") && text.contains("sin(x)*sin(y)"),
        "{text}"
    );
    let text = expand(&mut chat, "sin(x-y)");
    assert!(!text.contains("(-"), "{text}");

    // Multiples of an angle reach sines and cosines of x alone.
    for expr in [
        "sin(2x)", "cos(2x)", "sin(3x)", "cos(3x)", "sin(4x)", "sin(6x)",
    ] {
        let text = expand(&mut chat, expr);
        assert!(only_symbols_in_trig_calls(&text), "{expr} => {text}");
        assert!(
            !text.contains(expr.replace('x', "*x").as_str()),
            "{expr} => {text}"
        );
    }
    assert_eq!(
        expand(&mut chat, "sin(2x)")
            .lines()
            .next()
            .unwrap()
            .trim_start_matches("#1: "),
        "2*sin(x)*cos(x)"
    );

    // A list of multiples: every element expands.
    let text = expand(&mut chat, "vector(sin(n*x), n, 4)");
    assert!(only_symbols_in_trig_calls(&text), "{text}");
    assert!(
        !text.contains("sin(2*x)") && !text.contains("sin(4*x)"),
        "{text}"
    );

    // tan and cot become quotients of sines and cosines.
    let text = expand(&mut chat, "tan(x+y)");
    assert!(
        !text.contains("tan(") && only_symbols_in_trig_calls(&text),
        "{text}"
    );

    // Without the option nothing expands.
    let text = chat.ok("simplify", json!({"expr": "sin(x+y)"}));
    assert!(text.contains("sin(x + y)"), "{text}");
}

#[test]
fn a_half_turn_in_a_trig_argument_reduces_without_any_option() {
    let mut chat = Chat::new();
    for (expr, expected) in [
        ("sin(x+180deg)", "-sin(x)"),
        ("cos(x+pi)", "-cos(x)"),
        ("sin(x-pi)", "-sin(x)"),
    ] {
        let text = chat.ok("simplify", json!({"expr": expr}));
        assert!(text.contains(expected), "{expr} => {text}");
    }
}

#[test]
fn an_integral_with_symbolic_bounds_answers_with_a_warning_until_the_symbols_are_declared() {
    let mut chat = Chat::new();
    let bounds = json!({"expr": "x^n", "var": "x", "lower": "a", "upper": "b"});
    let text = chat.ok("integrate", bounds.clone());
    let (answer, warning) = text.split_once("\nwarning: ").expect("a warning line");
    assert_eq!(
        answer,
        "piecewise(b^(n + 1)/(n + 1) - a^(n + 1)/(n + 1), n /= -1, ln(abs(b)) - ln(abs(a)))"
    );
    assert!(warning.contains("F(b) - F(a)"), "{warning}");
    assert!(warning.contains("declare"), "{warning}");
    // The numeric bounds and the engine's own answers carry no warning.
    let text = chat.ok(
        "integrate",
        json!({"expr": "x^2", "var": "x", "lower": "a", "upper": "b"}),
    );
    assert_eq!(text, "b^3/3 - a^3/3");
    // Declaring the symbols positive gives the engine's own answer, with no warning.
    for name in ["a", "b", "n"] {
        chat.ok("declare", json!({"name": name, "domain": "positive"}));
    }
    let text = chat.ok("integrate", bounds);
    assert_eq!(text, "(b^(n + 1) - a^(n + 1))/(n + 1)");
}

#[test]
fn a_sum_or_integral_with_a_special_case_answers_a_piecewise() {
    let mut chat = Chat::new();
    // The geometric sum and the power integral.
    let text = chat.ok(
        "sum",
        json!({"expr": "r^n", "var": "n", "lower": "1", "upper": "m"}),
    );
    assert!(text.starts_with("piecewise(m, r = 1, "), "{text}");
    let text = chat.ok("integrate", json!({"expr": "x^n", "var": "x"}));
    assert!(text.starts_with("piecewise("), "{text}");
    assert!(text.contains("n /= -1"), "{text}");
    assert!(text.ends_with("ln(abs(x)))"), "{text}");
    // The entry composes: a reference substitutes the special value and simplifies to its case.
    chat.ok(
        "sum",
        json!({"expr": "r^n", "var": "n", "lower": "1", "upper": "m"}),
    );
    let entries = chat.ok("entries", json!({}));
    let last = entries
        .lines()
        .rev()
        .find_map(|line| {
            line.split_whitespace()
                .next()
                .filter(|w| w.starts_with('#'))
        })
        .expect("an entry number")
        .trim_end_matches(':')
        .to_owned();
    let text = chat.ok("substitute", json!({"expr": last, "pairs": [["r", "1"]]}));
    assert!(text.contains("piecewise(m, 1 = 1, "), "{text}");
    let text = chat.ok(
        "simplify",
        json!({"expr": format!("#{}", entries.lines().count() + 1)}),
    );
    assert_eq!(text, "m");
    // The answer plots case by case once its parameter is defined, and is refused while a
    // second symbol is free; the parametric integrals answer too.
    let unplottable = chat.tool("plot", json!({"exprs": ["piecewise(q, r = 1, 0)"]}));
    assert!(unplottable.error, "{}", unplottable.text);
    chat.ok("define", json!({"lhs": "m", "rhs": "4"}));
    let plotted = chat.tool(
        "plot",
        json!({
            "exprs": ["piecewise(m, r = 1, (r - r^(m + 1))/(1 - r), r /= 1)"],
            "transient": true
        }),
    );
    assert!(!plotted.error, "{}", plotted.text);
    assert!(plotted.svg.contains("<svg"), "{}", plotted.svg);
    for (expr, var) in [("e^(a*x)", "x"), ("sin(a*x)", "x"), ("1/(a*x + b)", "x")] {
        let text = chat.ok("integrate", json!({"expr": expr, "var": var}));
        assert!(text.starts_with("piecewise("), "{expr}: {text}");
    }
}

#[test]
fn a_less_than_condition_keeps_its_direction_through_simplify() {
    let mut chat = Chat::new();
    // The engine has only `>` and `>=`; a constant bound still reads with the symbol first.
    let text = chat.ok("simplify", json!({"expr": "piecewise(1, x < 0, 2)"}));
    assert_eq!(text, "piecewise(1, x < 0, 2)");
    // The answer is a fixed point of Simplify.
    let again = chat.ok("simplify", json!({"expr": text}));
    assert_eq!(again, "piecewise(1, x < 0, 2)");
    let text = chat.ok("simplify", json!({"expr": "piecewise(x, x <= 3, 2*x)"}));
    assert_eq!(text, "piecewise(x, x <= 3, 2*x)");
}

#[test]
fn a_divergent_improper_integral_answers_inf_and_an_undecided_one_echoes() {
    let mut chat = Chat::new();
    let text = chat.ok(
        "integrate",
        json!({"expr": "1/x", "var": "x", "lower": "1", "upper": "inf"}),
    );
    assert_eq!(text, "inf");
    let text = chat.ok(
        "integrate",
        json!({"expr": "1/x", "var": "x", "lower": "-inf", "upper": "-1"}),
    );
    assert_eq!(text, "-inf");
    let text = chat.ok(
        "integrate",
        json!({"expr": "1/x", "var": "x", "lower": "-1", "upper": "1"}),
    );
    assert_eq!(
        text,
        "int(1/x, x, -1, 1)\nwarning: the integral diverges at x = 0 (inf - inf)"
    );
    chat.ok("declare", json!({"name": "t", "domain": "positive"}));
    let text = chat.ok(
        "integrate",
        json!({"expr": "1/x^(t+1)", "var": "x", "lower": "1", "upper": "inf"}),
    );
    assert_eq!(text, "1/t");
}

#[test]
fn solve_inequalities_give_the_expected_answers() {
    let mut chat = Chat::new();
    let pieces = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
    // A linear inequality is a half line, and dividing by a negative number flips it.
    assert_eq!(chat.ok("solve", json!({"expr": "2x<12"})), "x < 6");
    assert_eq!(chat.ok("solve", json!({"expr": "-2x<12"})), "x > -6");
    // A bounded piece is one chained entry; two pieces are two entries.
    assert_eq!(chat.ok("solve", json!({"expr": "abs(x)<3"})), "-3 < x < 3");
    let text = chat.ok("solve", json!({"expr": "x^2>4"}));
    assert_eq!(pieces(&text), ["x < -2", "x > 2"], "{text}");
    let text = chat.ok("solve", json!({"expr": "x^3-x<0"}));
    assert_eq!(pieces(&text), ["x < -1", "0 < x < 1"], "{text}");
    // No value, every value, and a single point.
    let text = chat.ok("solve", json!({"expr": "x^2<0"}));
    assert!(text.contains("No solutions found"), "{text}");
    assert_eq!(chat.ok("solve", json!({"expr": "x^2+1>0"})), "x = @1");
    assert_eq!(chat.ok("solve", json!({"expr": "x^2<=0"})), "x = 0");
    // The expression form lists the pieces, so a stored entry composes.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "solve(x^2>4, x)"})),
        "[x < -2, x > 2]"
    );
    assert_eq!(
        chat.ok("simplify", json!({"expr": "solve(x^2<0, x)"})),
        "[]"
    );
    // A chain is an expression of its own: typed, stored and simplified part by part.
    let text = chat.ok("simplify", json!({"expr": "1+1 <= x < 2*3"}));
    assert_eq!(text, "2 <= x < 6");
    // An inequality the engine cannot solve comes back as typed, with a warning.
    let text = chat.ok("solve", json!({"expr": "sin(x)>1/2"}));
    assert!(
        text.starts_with("sin(x) > 1/2\nwarning: could not solve"),
        "{text}"
    );
    // `≠` and systems stay refused.
    assert!(chat.tool("solve", json!({"expr": "x /= 3"})).error);
}

#[test]
fn a_symbolic_coefficient_in_an_inequality_gives_sign_and_abs() {
    let mut chat = Chat::new();
    // `k x < 12`, whose direction depends on the sign of k.
    assert_eq!(
        chat.ok("solve", json!({"expr": "k x<12", "vars": ["x"]})),
        "x*sign(k) < 12/abs(k)"
    );
    chat.ok("declare", json!({"name": "k", "domain": "positive"}));
    assert_eq!(
        chat.ok("solve", json!({"expr": "k x<12", "vars": ["x"]})),
        "x < 12/k"
    );
}

#[test]
fn branch_real_gives_the_real_cube_root_and_integral() {
    let mut chat = Chat::new();
    // The principal cube root of -8, then the real branch.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "(-8)^(1/3)"})),
        "1 + sqrt(3)*i\nwarning: the real root is -2: use Simplify with Branch Real"
    );
    for branch in ["real", "any"] {
        assert_eq!(
            chat.ok("simplify", json!({"expr": "(-8)^(1/3)", "branch": branch})),
            "-2",
            "{branch}"
        );
    }
    // The integral across the blow-up at x = 1 is complex under the principal
    // branch and real under the real branch.
    let integral = json!({"expr": "1/(x-1)^(2/3)", "var": "x", "lower": "0", "upper": "3"});
    assert_eq!(
        chat.ok("integrate", integral.clone()),
        "3*2^(1/3) - 3/2 - 3*sqrt(3)*i/2\nwarning: the integrand is not real on part of the interval"
    );
    let mut real = integral;
    real["branch"] = json!("real");
    assert_eq!(chat.ok("integrate", real), "3*2^(1/3) + 3");
    // The branch reaches the other calculus tools too: ∫ of the real cube root over [-8, 0].
    let cube_root = json!({"expr": "x^(1/3)", "var": "x", "lower": "-8", "upper": "0"});
    assert_eq!(
        chat.ok("integrate", cube_root.clone()),
        "6 + 6*sqrt(3)*i\nwarning: the integrand is not real on part of the interval"
    );
    let mut real = cube_root;
    real["branch"] = json!("real");
    assert_eq!(chat.ok("integrate", real), "-12");
}

#[test]
fn branch_real_holds_in_the_innermost_first_order_and_a_declared_domain_still_applies() {
    let mut chat = Chat::new();
    assert_eq!(
        chat.ok(
            "simplify",
            json!({
                "expr": "2*(-8)^(1/3) + x",
                "branch": "real",
                "evaluation_order": "innermost_first"
            })
        ),
        "x - 4"
    );
    // An even root has no real value: the principal value stays under the real branch.
    assert_eq!(
        chat.ok("simplify", json!({"expr": "(-4)^(1/2)", "branch": "real"})),
        "2*i"
    );
}

#[test]
fn log_expand_splits_a_product_only_for_the_declared_positive_symbols() {
    let mut chat = Chat::new();
    assert_eq!(
        chat.ok("simplify", json!({"expr": "ln(a*b)", "log": "expand"})),
        "ln(a*b)"
    );
    chat.ok("declare", json!({"name": "a", "domain": "positive"}));
    chat.ok("declare", json!({"name": "b", "domain": "positive"}));
    let text = chat.ok("simplify", json!({"expr": "ln(a*b)", "log": "expand"}));
    assert!(
        text.contains("ln(a)") && text.contains("ln(b)") && !text.contains("ln(a*b)"),
        "{text}"
    );
    assert_eq!(
        chat.ok(
            "simplify",
            json!({"expr": "ln(a) + ln(b)", "log": "collect"})
        ),
        "ln(a*b)"
    );
}

#[test]
fn general_solve_gives_families_that_check_by_substitution() {
    let mut chat = Chat::new();
    let text = chat.ok("solve_general", json!({"expr": "sin(x) = 1/2"}));
    assert_eq!(text, "x = 2*pi*@n1 + pi/6\nx = 2*pi*@n1 + 5*pi/6");
    chat.ok("append", json!({"expr": "sin(x)"}));
    chat.ok(
        "substitute",
        json!({"expr": "#3", "pairs": [["x", "2*pi*@n1 + pi/6"]]}),
    );
    assert_eq!(chat.ok("simplify", json!({"expr": "#4"})), "1/2");
}

#[test]
fn general_solve_lists_an_interval_and_solve_warns_of_the_rest() {
    let mut chat = Chat::new();
    let text = chat.ok(
        "solve_general",
        json!({"expr": "sin(x) = 1/2", "var": "x", "lower": 0, "upper": "2*pi"}),
    );
    assert_eq!(text, "x = pi/6\nx = 5*pi/6");
    let text = chat.ok("solve", json!({"expr": "sin(x) = 1/2"}));
    assert!(text.starts_with("x = pi/6\nx = 5*pi/6"), "{text}");
    assert!(
        text.contains(
            "warning: periodic equation: only its principal solutions are listed; \
             try General solve"
        ),
        "{text}"
    );
}

#[test]
fn general_solve_takes_an_entry_as_a_limit() {
    let mut chat = Chat::new();
    chat.ok("append", json!({"expr": "2*pi"}));
    let text = chat.ok(
        "solve_general",
        json!({"expr": "sin(x) = 0", "lower": 0, "upper": "#1"}),
    );
    assert_eq!(text, "x = 0\nx = pi\nx = 2*pi");
}

#[test]
fn a_library_topic_is_loaded_used_and_undone() {
    let mut chat = Chat::new();
    let loaded = chat.ok("library", json!({"topic": "regression"}));
    assert!(loaded.contains("fit_line"), "{loaded}");
    let text = chat.ok(
        "simplify",
        json!({"expr": "fit_line([1, 2, 3], [2, 4, 7], x)"}),
    );
    assert_eq!(text, "5*x/2 - 2/3");
    // The result, then the whole topic.
    chat.ok("undo", json!({}));
    let entries = chat.ok("undo", json!({}));
    assert_eq!(entries, chat.ok("entries", json!({})));
    assert!(!entries.contains("fit_line"), "{entries}");
}

#[test]
fn mixed_and_ragged_lists_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut chat = Chat::in_dir(dir.path());
    let substitute = |expr: &str, value: &str| json!({"expr": expr, "pairs": [["y", value]]});
    let define = |lhs: &str, rhs: &str| ("define", json!({"lhs": lhs, "rhs": rhs}));
    // Each case is the calls to run in a new session and a part of the last reply.
    let cases = [
        (
            vec![("simplify", json!({"expr": "[1, vector(k, k, 3)]"}))],
            "[1, [1, 2, 3]]",
        ),
        (
            vec![(
                "simplify",
                json!({"expr": "[1, vector(k, k, 3)]", "evaluation_order": "whole"}),
            )],
            "[1, [1, 2, 3]]",
        ),
        (
            vec![("expand", json!({"expr": "[1, vector(k, k, 3)]"}))],
            "[1, [1, 2, 3]]",
        ),
        (
            vec![("factor", json!({"expr": "[1, vector(k, k, 3)]"}))],
            "[1, [1, 2, 3]]",
        ),
        (
            vec![("approximate", json!({"expr": "[1, vector(k, k, 3)]"}))],
            "[1, [1, 2, 3]]",
        ),
        (
            vec![("simplify", json!({"expr": "vector(vector(k, k, n), n, 3)"}))],
            "[[1], [1, 2], [1, 2, 3]]",
        ),
        (
            vec![(
                "simplify",
                json!({"expr": "[solve(x^2 = 1, x), solve(x^2 = 4, x)]"}),
            )],
            "[[x = 1, x = -1], [x = 2, x = -2]]",
        ),
        (
            vec![("substitute", substitute("[y, 1]", "[1, 2]"))],
            "[[1, 2], 1]",
        ),
        (
            vec![("substitute", substitute("[[y, 0], [0, 1]]", "[1, 2]"))],
            "[[[1, 2], 0], [0, 1]]",
        ),
        (
            vec![("substitute", substitute("[y, y]", "[x = 1]"))],
            "[[x = 1], [x = 1]]",
        ),
        (
            vec![(
                "declare_vector",
                json!({"name": "v", "values": ["1", "[1, 2]"]}),
            )],
            "v := [1, [1, 2]]",
        ),
        (
            vec![
                define("w", "[1, 2]"),
                ("simplify", json!({"expr": "[w, 1]"})),
            ],
            "[[1, 2], 1]",
        ),
        (
            vec![
                define("f(x)", "[1, x]"),
                ("simplify", json!({"expr": "f([1, 2])"})),
            ],
            "[1, [1, 2]]",
        ),
    ];
    for (calls, expected) in cases {
        chat.ok("reset", json!({}));
        let mut reply = String::new();
        for (name, arguments) in &calls {
            reply = chat.ok(name, arguments.clone());
        }
        assert!(reply.contains(expected), "{calls:?}: {reply}");
        assert!(!reply.contains("partial result"), "{calls:?}: {reply}");
        let entries = chat.ok("entries", json!({}));
        chat.ok("save", json!({"path": "lists.acas"}));
        chat.ok("reset", json!({}));
        chat.ok("open", json!({"path": "lists.acas"}));
        assert_eq!(chat.ok("entries", json!({})), entries, "{calls:?}");
    }
}

#[test]
fn a_greek_letter_names_the_unknown() {
    let mut chat = Chat::new();
    let text = chat.ok("solve", json!({"expr": "α^2 = 4", "vars": ["α"]}));
    assert!(
        text.contains("alpha = 2") && text.contains("alpha = -2"),
        "{text}"
    );
    let text = chat.ok("solve_general", json!({"expr": "α^2 = 4", "var": "α"}));
    assert!(
        text.contains("alpha = 2") && text.contains("alpha = -2"),
        "{text}"
    );
}

#[test]
fn a_session_with_a_characteristic_polynomial_opens() {
    let dir = tempfile::tempdir().expect("a directory");
    let mut chat = Chat::in_dir(dir.path());
    chat.ok("append", json!({"expr": "charpoly([[1, 2], [3, 4]])"}));
    let entries = chat.ok("entries", json!({}));
    chat.ok("save", json!({"path": "charpoly.acas"}));
    chat.ok("reset", json!({}));
    chat.ok("open", json!({"path": "charpoly.acas"}));
    assert_eq!(chat.ok("entries", json!({})), entries);
}

#[test]
fn the_last_declaration_of_a_name_is_the_one_used() {
    let mut chat = Chat::new();
    chat.ok("append", json!({"expr": "abs(x) + a"}));
    chat.ok("declare", json!({"name": "x", "domain": "positive"}));
    chat.ok("define", json!({"lhs": "a", "rhs": "1"}));
    chat.ok(
        "declare_function",
        json!({"name": "f", "params": ["t"], "body": "t^2"}),
    );
    chat.ok(
        "declare_matrix",
        json!({"name": "m", "rows": [["1", "2"], ["3", "4"]]}),
    );
    let answer =
        |chat: &mut Chat, expr: &str| chat.ok("simplify", json!({"expr": expr, "transient": true}));
    assert_eq!(answer(&mut chat, "#1"), "x + 1");
    assert_eq!(answer(&mut chat, "f(3)"), "9");
    assert_eq!(answer(&mut chat, "det(m)"), "-2");
    chat.ok("declare", json!({"name": "x", "domain": "negative"}));
    chat.ok("define", json!({"lhs": "a", "rhs": "2"}));
    chat.ok(
        "declare_function",
        json!({"name": "f", "params": ["t"], "body": "t^3"}),
    );
    chat.ok(
        "declare_matrix",
        json!({"name": "m", "rows": [["1", "0"], ["0", "5"]]}),
    );
    // Entry 1 is above every declaration, and the last ones still count.
    assert_eq!(answer(&mut chat, "#1"), "2 - x");
    assert_eq!(answer(&mut chat, "abs(x)"), "-x");
    assert_eq!(answer(&mut chat, "f(3)"), "27");
    assert_eq!(answer(&mut chat, "det(m)"), "5");
}

#[test]
fn a_plot_is_cut_by_the_last_declared_range() {
    let mut chat = Chat::new();
    let plot = |chat: &mut Chat| {
        chat.tool(
            "plot",
            json!({"exprs": ["x + 100"], "ymin": 0, "ymax": 200, "transient": true}),
        )
        .svg
    };
    let points = |svg: &str| -> usize {
        let path = svg.split("class=\"curve\" d=\"").nth(1).expect("a curve");
        let path = path.split('"').next().expect("the path");
        let xs: Vec<f64> = path
            .split(['M', 'L'])
            .filter_map(|point| point.split_whitespace().next()?.parse().ok())
            .collect();
        let width = xs.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b))
            - xs.iter().fold(f64::INFINITY, |a, &b| a.min(b));
        width.round() as usize
    };
    let whole = points(&plot(&mut chat));
    chat.ok("declare", json!({"name": "x", "domain": "positive"}));
    chat.ok(
        "declare",
        json!({"name": "x", "domain": "real", "interval": "(-10, -5)"}),
    );
    let cut = points(&plot(&mut chat));
    assert!((cut * 4).abs_diff(whole) <= 8, "{cut} of {whole}");
}

#[test]
fn a_matrix_function_takes_a_reused_entry() {
    let mut chat = Chat::new();
    chat.ok("append", json!({"expr": "[[0,1],[0,0]]"}));
    let text = chat.ok("simplify", json!({"expr": "exp(#1)"}));
    assert!(text.contains("[[1, 1], [0, 1]]"), "{text}");
    let text = chat.ok("approximate", json!({"expr": "2*exp(#1)"}));
    assert!(text.contains("[[2, 2], [0, 2]]"), "{text}");
    let text = chat.ok("simplify", json!({"expr": "ln(#2)"}));
    assert!(text.contains("[[0, 1], [0, 0]]"), "{text}");
}
