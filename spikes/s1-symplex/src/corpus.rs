//! Round-trip corpus: normal-form ASTs as the parser would produce them.

use crate::ast::*;

pub struct Item {
    pub group: &'static str,
    pub text: &'static str,
    pub expr: Expr,
}

fn it(group: &'static str, text: &'static str, expr: Expr) -> Item {
    Item { group, text, expr }
}

pub fn corpus() -> Vec<Item> {
    let x = || sym("x");
    let y = || sym("y");
    let k = || sym("k");
    let n = || sym("n");
    vec![
        // polynomials
        it(
            "poly",
            "x^2 + 2*x + 1",
            add(vec![pow(x(), int(2)), mul(vec![int(2), x()]), int(1)]),
        ),
        it(
            "poly",
            "3*x*y - y^3",
            sub(mul(vec![int(3), x(), y()]), pow(y(), int(3))),
        ),
        it(
            "poly",
            "(x + 1)*(x - 1)",
            mul(vec![add(vec![x(), int(1)]), sub(x(), int(1))]),
        ),
        it("poly", "-x + 5", add(vec![neg(x()), int(5)])),
        it(
            "poly",
            "a*x^2 + b*x + c",
            add(vec![
                mul(vec![sym("a"), pow(x(), int(2))]),
                mul(vec![sym("b"), x()]),
                sym("c"),
            ]),
        ),
        // numbers
        it("number", "1/2*x", mul(vec![div(int(1), int(2)), x()])),
        it("number", "3/4 (rational literal)", rat(3, 4)),
        it("number", "-7", neg(int(7))),
        it(
            "number",
            "2^100 literal",
            big("1267650600228229401496703205376"),
        ),
        it("number", "1.5 (decimal)", dec("1.5")),
        it("number", "0.1 + 0.2", add(vec![dec("0.1"), dec("0.2")])),
        // rationals
        it("rational", "1/(x + 1)", div(int(1), add(vec![x(), int(1)]))),
        it(
            "rational",
            "(x^2 - 1)/(x - 1)",
            div(sub(pow(x(), int(2)), int(1)), sub(x(), int(1))),
        ),
        it("rational", "x/y/2", div(div(x(), y()), int(2))),
        // trig, exp/log, radicals
        it(
            "trig",
            "sin(x)^2 + cos(x)^2",
            add(vec![
                pow(f1("sin", x()), int(2)),
                pow(f1("cos", x()), int(2)),
            ]),
        ),
        it("trig", "tan(2*x)", f1("tan", mul(vec![int(2), x()]))),
        it("trig", "atan(1/x)", f1("atan", div(int(1), x()))),
        it(
            "explog",
            "exp(x)*ln(x)",
            mul(vec![f1("exp", x()), f1("ln", x())]),
        ),
        it("explog", "e^x", pow(sym("e"), x())),
        it("explog", "ln(e)", f1("ln", sym("e"))),
        it("radical", "sqrt(2)", f1("sqrt", int(2))),
        it(
            "radical",
            "sqrt(x^2 + 1)",
            f1("sqrt", add(vec![pow(x(), int(2)), int(1)])),
        ),
        it("radical", "x^(1/3)", pow(x(), div(int(1), int(3)))),
        it("misc", "abs(x - 3)", f1("abs", sub(x(), int(3)))),
        it("misc", "n!", node(Head::Factorial, vec![n()])),
        // constants
        it("const", "pi/2", div(sym("pi"), int(2))),
        it("const", "i^2", pow(sym("i"), int(2))),
        it("const", "inf", sym("inf")),
        // relations
        it(
            "relation",
            "x^2 = 4",
            node(Head::Eq, vec![pow(x(), int(2)), int(4)]),
        ),
        it("relation", "x < 3", node(Head::Lt, vec![x(), int(3)])),
        it("relation", "x <= y", node(Head::Le, vec![x(), y()])),
        it("relation", "x != 0", node(Head::Ne, vec![x(), int(0)])),
        it(
            "relation",
            "(x = 1) + 2  (relation inside expr)",
            add(vec![node(Head::Eq, vec![x(), int(1)]), int(2)]),
        ),
        // user functions
        it("call", "f(x)", call("f", vec![x()])),
        it(
            "call",
            "g(x, y) + f(2*x)",
            add(vec![
                call("g", vec![x(), y()]),
                call("f", vec![mul(vec![int(2), x()])]),
            ]),
        ),
        // unevaluated calculus
        it(
            "calculus",
            "diff(x^3, x, 1)",
            node(Head::Diff, vec![pow(x(), int(3)), x(), int(1)]),
        ),
        it(
            "calculus",
            "diff(sin(x), x, 2)",
            node(Head::Diff, vec![f1("sin", x()), x(), int(2)]),
        ),
        it(
            "calculus",
            "int(x*e^x, x)",
            node(
                Head::Integral,
                vec![mul(vec![x(), pow(sym("e"), x())]), x()],
            ),
        ),
        it(
            "calculus",
            "int(x^2, x, 0, 1)",
            node(Head::Integral, vec![pow(x(), int(2)), x(), int(0), int(1)]),
        ),
        it(
            "calculus",
            "lim(sin(x)/x, x, 0)",
            node(Head::Limit, vec![div(f1("sin", x()), x()), x(), int(0)]),
        ),
        it(
            "calculus",
            "lim(1/x, x, 0, right)",
            node(
                Head::Limit,
                vec![div(int(1), x()), x(), int(0), sym("right")],
            ),
        ),
        it(
            "calculus",
            "sum(1/k^2, k, 1, inf)",
            node(
                Head::Sum,
                vec![div(int(1), pow(k(), int(2))), k(), int(1), sym("inf")],
            ),
        ),
        it(
            "calculus",
            "product(k, k, 1, n)",
            node(Head::Product, vec![k(), k(), int(1), n()]),
        ),
        it(
            "calculus",
            "taylor(exp(x), x, 0, 5)",
            node(Head::Taylor, vec![f1("exp", x()), x(), int(0), int(5)]),
        ),
        // matrices
        it(
            "matrix",
            "[[1, 2], [3, 4]]",
            node(
                Head::Matrix,
                vec![
                    node(Head::Vector, vec![int(1), int(2)]),
                    node(Head::Vector, vec![int(3), int(4)]),
                ],
            ),
        ),
        it(
            "matrix",
            "[[a, b], [c, d]]",
            node(
                Head::Matrix,
                vec![
                    node(Head::Vector, vec![sym("a"), sym("b")]),
                    node(Head::Vector, vec![sym("c"), sym("d")]),
                ],
            ),
        ),
        it(
            "matrix",
            "[x, y, 1] (vector)",
            node(Head::Vector, vec![x(), y(), int(1)]),
        ),
        it(
            "matrix",
            "2*[[1, 0], [0, 1]] (scalar × matrix)",
            mul(vec![
                int(2),
                node(
                    Head::Matrix,
                    vec![
                        node(Head::Vector, vec![int(1), int(0)]),
                        node(Head::Vector, vec![int(0), int(1)]),
                    ],
                ),
            ]),
        ),
        // definition
        it(
            "define",
            "f(x) := x^2 + 1",
            node(
                Head::Define,
                vec![call("f", vec![x()]), add(vec![pow(x(), int(2)), int(1)])],
            ),
        ),
    ]
}
