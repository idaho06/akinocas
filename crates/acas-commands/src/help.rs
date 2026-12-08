//! The help pane's model (implementation-plan P9.1a; ADR 0021 §9, ADR 0031 §4–§5;
//! derive-reference checks 49): which page the pane shows, how it scrolls, and the pages as
//! data the app draws. The key pages are built by `acas_keys::help::page` from the registry and
//! the effective key map, so a `keymap.toml` rebind shows; the syntax page is static text,
//! [`syntax_page`], whose rule ids are those of `input-syntax.md`.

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
/// its description. On the syntax page: an input example, what it means, and the
/// `input-syntax.md` rule id (`M1`), or an empty string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    /// The keys, or the typed example.
    pub keys: String,
    /// The command's name, or the meaning of the example.
    pub label: String,
    /// The command's description, or the rule id.
    pub detail: String,
}

/// One row of the syntax table: `(example as typed, what it means, the input-syntax.md rule id
/// or an empty string)`.
type SyntaxRow = (&'static str, &'static str, &'static str);

/// One section of the syntax table: `(heading, rows)`.
type SyntaxSection = (&'static str, &'static [SyntaxRow]);

/// The syntax reference page (Help ▸ Input syntax; ADR 0021 §9, ADR 0031 §5): the rows are
/// `(example as typed, what it means, the input-syntax.md rule id)` — the rule id `M1`, or an
/// empty string when no rule of the document names the example. Every example parses in the
/// default (character mode) context, a trailing `=` through `parse_input` (R1).
pub fn syntax_page() -> HelpPage {
    #[rustfmt::skip]
    const SECTIONS: &[SyntaxSection] = &[
        ("Numbers and names", &[
            ("123", "An integer.", "L2"),
            ("1.5", "A decimal is exact: 3/2.", "L2a"),
            ("1.5e3", "Scientific notation: 1500.", "L2"),
            ("x_1", "One name with a subscript; a name with `_` is never split.", "N3"),
            ("2xy", "Character mode splits a run of letters: 2·x·y.", "N2"),
            ("x2", "Digits after a letter are a number factor: x·2.", "N4"),
            ("alpha", "A Greek letter name in character mode: α.", "N6"),
            ("α", "A typed Greek letter is the same name as its spelling.", "N6a"),
            ("pi", "A constant, with e, i and inf.", "N5"),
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
        ("Definitions and relations", &[
            ("a := 2", "Define the name a.", "S3"),
            ("x^2 = 4", "An equation.", "S2"),
            ("x < 1", "An inequality.", "S2"),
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
