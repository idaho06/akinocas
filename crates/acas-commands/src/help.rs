//! The help pane's model: which page the pane shows, how it scrolls, and the pages as
//! data the app draws. The key pages are built by `acas_keys::help::page` from the registry and
//! the effective key map, so a keymap rebind shows; the syntax page is static text,
//! [`syntax_page`], with a rule id per example. The `Keys in AUTHOR mode`
//! page appends [`author_sections`]: the reserved names and how to define and declare.

use acas_expr::names::{BUILTIN_FUNCTIONS, CONSTANTS, MATRIX_FUNCTIONS};

use crate::spec::Mode;
use crate::update::{enter_mode, leave_mode};

/// The page the help pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpKind {
    /// `F1`: the keys of the mode help was opened from.
    Context(Mode),
    /// `?`: every key, grouped by mode.
    Keys,
    /// Help ▸ Input syntax: the syntax reference.
    Syntax,
    /// Help ▸ Functions: the built-in functions.
    Functions,
}

/// A scroll step of the help pane ([`crate::Effect::ScrollHelp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpScroll {
    /// `↑`: one line up.
    LineUp,
    /// `↓`: one line down.
    LineDown,
    /// `PgUp`: one pane height up.
    PageUp,
    /// `PgDn`: one pane height down.
    PageDown,
}

/// One page of help: a title and its sections, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpPage {
    /// The page's title.
    pub title: String,
    /// The sections, in order.
    pub sections: Vec<HelpSection>,
}

/// A section of a help page: a heading and its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpSection {
    /// The section's heading.
    pub heading: String,
    /// The rows, in order.
    pub rows: Vec<HelpRow>,
}

/// One row of a help section. On a key page: the keys (`S`, `F9, +`), the command's name and
/// its description. On the syntax page: an input example, what it means, and its rule id,
/// or an empty string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    /// The keys, or the typed example.
    pub keys: String,
    /// The command's name, or the meaning of the example.
    pub label: String,
    /// The command's description, or the rule id.
    pub detail: String,
}

/// One row of the syntax table: `(example as typed, what it means, the rule id or an empty
/// string)`.
type SyntaxRow = (&'static str, &'static str, &'static str);

/// One section of the syntax table: `(heading, rows)`.
type SyntaxSection = (&'static str, &'static [SyntaxRow]);

/// The syntax reference page: each row is `(example as typed, what it means, the rule id)`,
/// the rule id empty when no rule names the example. Every example parses in the default
/// (character mode) context, a trailing `=` through `parse_input`.
pub fn syntax_page() -> HelpPage {
    #[rustfmt::skip]
    const SECTIONS: &[SyntaxSection] = &[
        ("Numbers and names", &[
            ("123", "An integer.", "L2"),
            ("1.5", "A decimal is exact: 3/2.", "L2a"),
            ("1.5e3", "Scientific notation: 1500.", "L2"),
            ("0ff", "With the input base 16 (Session ▸ Radix…): the number 255; a number starts with a digit, a name with a letter.", "L2c"),
            ("x_1", "One name with a subscript; a name with `_` is never split.", "N3"),
            ("2xy", "Character mode splits a run of letters: 2·x·y.", "N2"),
            ("x2", "Digits after a letter are a number factor: x·2.", "N4"),
            ("alpha", "A Greek letter name in character mode: α.", "N6"),
            ("α", "A typed Greek letter is the same name as its spelling.", "N6a"),
            ("pi", "A constant, with e, i and inf.", "N5"),
            ("zoo", "The undirected infinity ±∞, what 1/0 gives; uinf is accepted too.", "N5"),
            ("nan", "Undefined ?, what 0/0 gives; undef is accepted too.", "N5"),
            ("deg", "The angle unit degrees, also typed °: π/180 in radian mode, as in 30°.", "N5"),
            ("rad", "The angle unit radians: 1 in radian mode, 180/π in degree mode.", "N5"),
        ]),
        ("Multiplication", &[
            ("2x", "Implicit multiplication: 2·x.", "M1"),
            ("x y", "A space between operands multiplies: x·y.", "M1"),
            ("2(x+1)", "A factor before parentheses multiplies.", "M1"),
            ("2 3", "Two adjacent numbers multiply: 2·3.", "M3"),
            ("a*b", "`*`, `·` and juxtaposition are the same operation.", "M2"),
        ]),
        ("Functions", &[
            ("sin(x)", "A function application.", "F1"),
            ("sin x", "A built-in function takes one simple argument without parentheses.", "F2"),
            ("sqrt(x)", "The square root.", "F5"),
            ("ln(x)", "The natural logarithm; log(x) is the same.", "F5"),
            ("abs(x)", "The absolute value.", "F5"),
            ("step(x)", "The unit step, sign(x)/2 + 1/2; chi(a, x, b) is 1 between a and b and 0 outside.", "F5"),
            ("if(x > 0, x, 0)", "The conditional, a piecewise with the condition first; if(r) is 1 when r holds and 0 otherwise.", "F6b"),
            ("sech(x)", "Also csch, asec, acsc, acoth, asech and acsch; trace, dimension, element, identity_matrix, cross and perm.", "F5"),
            ("grad(f)", "A function AkinoCAS lacks (grad, charpoly, random, …) is an error that names it.", "F7"),
            ("f(x) := x^2", "Define a user function.", "S3"),
        ]),
        ("Operators", &[
            ("x^2", "A power.", ""),
            ("x²", "A superscript is the power, as if typed x^2.", "L3a"),
            ("2^3^2", "Powers associate to the right: 2^(3^2).", "P2"),
            ("-x^2", "Prefix minus binds looser than `^`: −(x^2).", "P1"),
            ("n!", "Factorial, postfix.", "L3"),
            ("a/b", "Division.", ""),
            ("A`", "The postfix transpose of a matrix.", ""),
            ("a≤b", "Unicode synonyms: ≤ ≥ ≠ ×, as <= >= /= *.", "L3"),
        ]),
        ("Entries and structures", &[
            ("#3", "A copy of entry 3's expression, taken at parse time.", "L5"),
            ("[1, 2, 3]", "A vector.", "S1"),
            ("[[1, 2], [3, 4]]", "A matrix, by rows.", "S1"),
        ]),
        ("Complex numbers", &[
            ("re(z)", "The real part of z; conj(z) is the complex conjugate, also typed conjugate(z).", "F5"),
            ("im(z)", "The imaginary part of z.", "F5"),
            ("conj(z)", "The complex conjugate of z; conjugate(z) is accepted too.", "F5"),
            ("phase(z)", "The argument of z, in radians; arg(z) is accepted too.", "F5"),
            ("(3+4i)/(1-2i)", "Simplify gives a complex quotient as re + im·i: -1 + 2i.", "F5"),
        ]),
        ("Lists", &[
            ("vector(k^2, k, 1, 5)", "The list of k^2 for k from 1 to 5.", "F6"),
            ("vector(k, k, 2, 10, 4)", "The same with a step: 2, 6, 10.", "F6"),
            ("vector(k, k, 5)", "The list 1 to 5.", "F6"),
            ("iterates(1 + 1/x, x, 1, 4)", "The start value and four applications of the function.", "F6"),
            ("diff([x, x^2], x)", "Differentiate, integrate, limit, taylor, sum and prod map over a list.", "F6"),
            ("iterate(5 - 6/x, x, 1.8, 6)", "The 6th term: the function applied six times to 1.8.", "F6a"),
            ("iterates(5 - 6/x, x, 2)", "The terms up to the first repeat: [2, 2].", "F6a"),
            ("solve(sin(x) = 1/2, x)", "The solutions as equations: [x = pi/6, x = 5*pi/6].", "F6a"),
            ("solve([x + y = 27, x - y = 5], [x, y])", "The system's solution vector: [x = 16, y = 11].", "F6a"),
            ("factor(x^2 - 1)", "The factored form: (x + 1)*(x - 1).", "F6a"),
            ("expand((x + 1)^3)", "The expanded form: x^3 + 3*x^2 + 3*x + 1.", "F6a"),
            ("[]", "The empty list.", "F6a"),
            ("piecewise(m, r = 1, f)", "The value of the first case whose condition holds; a final value without a condition is the else.", "F6b"),
            ("sum(r^n, n, 1, m)", "A case split on the ratio: the answer is a piecewise.", "F6b"),
        ]),
        ("Definitions and relations", &[
            ("a := 2", "Define the name a.", "S3"),
            ("x^2 = 4", "An equation.", "S2"),
            ("x < 1", "An inequality: Solve answers one entry per piece of its solution.", "S2"),
            ("-3 < x < 3", "A chained relation, what Solve answers for a bounded piece.", "R6"),
            ("38*42 = 1596", "A relation, to check with K (Check).", "S2"),
            ("38*42 =", "A trailing `=` stores expr = Simplify(expr).", "R1"),
        ]),
        ("Calculus", &[
            ("diff(x^2, x)", "Differentiate; stored unevaluated until a command runs it.", "F4"),
            ("int(x^2, x)", "The indefinite integral.", "F4"),
            ("int(x^2, x, 0, 1)", "The definite integral from 0 to 1.", "F4"),
            ("lim(sin(x)/x, x, 0)", "The limit at a point.", "F4"),
            ("sum(k, k, 1, n)", "The sum over k from 1 to n.", "F4"),
            ("taylor(sin(x), x, 0, 5)", "The Taylor polynomial at 0, degree 5.", "F4"),
        ]),
    ];

    HelpPage {
        title: "Input syntax".to_string(),
        sections: SECTIONS
            .iter()
            .map(|(heading, rows)| HelpSection {
                heading: heading.to_string(),
                rows: rows
                    .iter()
                    .map(|(keys, label, detail)| HelpRow {
                        keys: keys.to_string(),
                        label: label.to_string(),
                        detail: detail.to_string(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The functions page: every built-in function and constant with its signature, what it does
/// and an example.
pub fn functions_page() -> HelpPage {
    HelpPage {
        title: "Functions".to_string(),
        sections: Vec::new(),
    }
}

/// The extra sections of the `Keys in AUTHOR mode` page, after the mode's key rows: the reserved
/// names the author line refuses, and how to define and declare. The name lists come from
/// `acas_expr::names`, so they cannot drift from the parser. The rows are `(example as typed,
/// what it means, a plain-language explanation)` — unlike [`syntax_page`], no rule id shows.
pub fn author_sections() -> Vec<HelpSection> {
    let functions: Vec<&str> = BUILTIN_FUNCTIONS
        .iter()
        .chain(MATRIX_FUNCTIONS.iter())
        .copied()
        .collect();
    vec![
        HelpSection {
            heading: "Reserved names".to_string(),
            rows: vec![
                HelpRow {
                    keys: CONSTANTS.join(", "),
                    label: "Reserved constants: they cannot be defined, declared or used as \
                            parameters."
                        .to_string(),
                    detail: "`pi := 3` or `pi :∈ Real` give the error `this name is \
                             reserved`."
                        .to_string(),
                },
                HelpRow {
                    keys: functions.join(", "),
                    label: "Reserved built-in function words, refused the same way.".to_string(),
                    detail: "`sin := 3` or `f(sin) := 1` give the error `this name is \
                             reserved`."
                        .to_string(),
                },
            ],
        },
        HelpSection {
            heading: "Define and declare".to_string(),
            rows: vec![
                HelpRow {
                    keys: "a := 2".to_string(),
                    label: "Define a variable: a stands for 2.".to_string(),
                    detail: "The left side is one whole name: `ab := 2` defines `ab`, not a·b. \
                             The right side may be a relation: `eq := x^2 = 4`."
                        .to_string(),
                },
                HelpRow {
                    keys: "f(x) := x^2".to_string(),
                    label: "Define a function: f(3) is 9.".to_string(),
                    detail: "More parameters are comma-separated: `g(x, y) := x y`; the \
                             parameter names must be distinct and not reserved."
                        .to_string(),
                },
                HelpRow {
                    keys: "x :∈ Real".to_string(),
                    label: "Declare a variable's domain.".to_string(),
                    detail: "Real, Integer or Complex, with an optional interval: \
                             `x :∈ Real (0, inf)`; Complex takes no interval. Also typed \
                             `x :epsilon Real (0, inf)`."
                        .to_string(),
                },
            ],
        },
    ]
}

/// `help.context` / `help.keys` / `help.syntax`: enters Help mode (remembering the mode it was
/// opened from, as the palette does) showing `kind`.
pub(crate) fn open(state: &mut crate::AppState, kind: HelpKind) {
    enter_mode(state, Mode::Help);
    state.help = Some(kind);
}

/// `help.close` (`Esc`, `F1`): leaves Help mode, back to the mode it was opened from.
pub(crate) fn close(state: &mut crate::AppState) {
    state.help = None;
    leave_mode(state);
}
