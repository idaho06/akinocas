//! Known names: built-in functions, constants, Greek letter names, user-defined names
//! (input-syntax.md N2–N6, F5), and character-mode splitting of a name into factors (N2–N4).

use std::collections::BTreeMap;
use std::ops::Range;

/// Built-in function names in v1 (input-syntax.md F5).
#[rustfmt::skip]
pub const BUILTIN_FUNCTIONS: &[&str] = &[
    // elementary
    "sqrt", "exp", "ln", "log", "abs", "sign", "floor", "ceil",
    // trigonometric
    "sin", "cos", "tan", "cot", "sec", "csc", "asin", "acos", "atan", "acot",
    // hyperbolic
    "sinh", "cosh", "tanh", "coth", "asinh", "acosh", "atanh",
    // special
    "erf", "gamma", "comb", "max", "min", "mod", "gcd", "lcm",
    // calculus (F4)
    "diff", "int", "lim", "sum", "prod", "taylor",
];

/// The name of the transpose function (F5): Derive's postfix backquote ``A` ``, also accepted
/// typed as a one-argument `transpose(A)`. Both parse to [`Head::Transpose`](crate::Head), not
/// to an `Fn` of this name; the engine carries the node as an application of this name (see
/// acas-symplex's `to_tree`/`from_tree`).
pub const TRANSPOSE_FUNCTION: &str = "transpose";

/// The matrix function names (F5; derive-reference §2b check 3): Derive's `det`, `row_reduce`,
/// `eigenvalues` and `transpose`. They are built-in functions like the ones in
/// [`BUILTIN_FUNCTIONS`] — known names in every mode, so in character mode `det` is the
/// function, not `d·e·t`, and `row_reduce` (with its `_`) lexes as one name and is never split
/// (N3).
#[rustfmt::skip]
pub const MATRIX_FUNCTIONS: &[&str] = &[
    // matrix
    "det", "row_reduce", "eigenvalues", TRANSPOSE_FUNCTION,
];

/// Reserved constant names (input-syntax.md N5).
pub const CONSTANTS: &[&str] = &["pi", "e", "i", "inf"];

/// The declaration domains as stored in child 1 of a `Declare` node, lowercase
/// (implementation-plan P9.8b; derive-reference checks 44–48): `real`, `integer`, `complex`.
pub const DECLARATION_DOMAINS: &[&str] = &["real", "integer", "complex"];

/// The declaration intervals as stored in child 2 of a `Declare` node, lowercase
/// (implementation-plan P9.8b; derive-reference checks 44–48): `all`, `positive`, `negative`,
/// `nonnegative`, `nonpositive`.
pub const DECLARATION_INTERVALS: &[&str] =
    &["all", "positive", "negative", "nonnegative", "nonpositive"];

/// `word` with its first char uppercased — the displayed label of a declaration domain or
/// interval word (P9.8b): `real` → `Real`, `nonpositive` → `Nonpositive`. The printers use it
/// for the domain, and the Declare form's choices are these labels.
pub fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The six trigonometric functions whose single argument is an angle, so the angle unit
/// (radians or degrees) scales it: `sin`, `cos`, `tan`, `cot`, `sec`, `csc`.
pub const ANGLE_FUNCTIONS: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];

/// All lowercase Greek letter names; every one is recognised in word mode (N6).
pub const GREEK_NAMES: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega",
];

/// The Greek names that are known names in character mode: Derive's 12 (N6).
pub const CHARACTER_MODE_GREEK: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "theta", "mu", "pi", "sigma", "tau", "phi",
    "omega",
];

/// Whether `name` is a built-in function (F5): one of [`BUILTIN_FUNCTIONS`] or the matrix
/// functions [`MATRIX_FUNCTIONS`].
pub fn is_builtin_function(name: &str) -> bool {
    BUILTIN_FUNCTIONS.contains(&name) || MATRIX_FUNCTIONS.contains(&name)
}

/// Whether the built-in function `name` is a function only when `(` follows it, because it is
/// also a Greek letter name: `gamma` alone is the variable γ, `gamma(x)` the function (F1, F5).
pub(crate) fn needs_parentheses(name: &str) -> bool {
    is_builtin_function(name) && GREEK_NAMES.contains(&name)
}

/// Whether the built-in function `name` accepts `n` arguments (F4, F5). `false` for names that
/// are not built-in functions. `lim` takes 3, or 4 for a one-sided limit with a direction:
/// `lim(f, x, p, left|right)` (F4a).
pub fn builtin_accepts(name: &str, n: usize) -> bool {
    match name {
        "log" => (1..=2).contains(&n),
        "comb" | "mod" => n == 2,
        "max" | "min" | "gcd" | "lcm" => n >= 2,
        "diff" => (2..=3).contains(&n),
        "int" => n == 2 || n == 4,
        "lim" => n == 3 || n == 4,
        "sum" | "prod" | "taylor" => n == 4,
        _ => is_builtin_function(name) && n == 1,
    }
}

/// The lowercase Greek letters and their names (N6a: `α` is stored as `alpha`).
#[rustfmt::skip]
pub const GREEK_LETTERS: &[(char, &str)] = &[
    ('α', "alpha"), ('β', "beta"), ('γ', "gamma"), ('δ', "delta"), ('ε', "epsilon"),
    ('ζ', "zeta"), ('η', "eta"), ('θ', "theta"), ('ι', "iota"), ('κ', "kappa"),
    ('λ', "lambda"), ('μ', "mu"), ('ν', "nu"), ('ξ', "xi"), ('ο', "omicron"), ('π', "pi"),
    ('ρ', "rho"), ('σ', "sigma"), ('τ', "tau"), ('υ', "upsilon"), ('φ', "phi"), ('χ', "chi"),
    ('ψ', "psi"), ('ω', "omega"),
];

/// The name of `word` if it is exactly one lowercase Greek letter (N6a): `"π"` → `"pi"`.
pub fn greek_letter_name(word: &str) -> Option<&'static str> {
    let mut chars = word.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    GREEK_LETTERS
        .iter()
        .find(|(letter, _)| *letter == c)
        .map(|(_, name)| *name)
}

/// What a user-defined name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserName {
    /// A variable with a value: `a := 3`.
    Variable,
    /// A function: `f(x, y) := …` has arity 2.
    Function {
        /// Number of parameters.
        arity: usize,
    },
}

/// The names the session's definitions introduce.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserNames(BTreeMap<String, UserName>);

impl UserNames {
    /// No user-defined names.
    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Records a definition of `name`; a later definition replaces an earlier one.
    pub fn define(&mut self, name: impl Into<String>, kind: UserName) {
        self.0.insert(name.into(), kind);
    }

    /// What `name` stands for, if the user defined it.
    pub fn get(&self, name: &str) -> Option<UserName> {
        self.0.get(name).copied()
    }
}

/// Whether `name` is a known name in character mode (N2): a built-in function, a constant, one
/// of the 12 character-mode Greek names, or a user-defined name.
pub fn is_character_mode_name(name: &str, user: &UserNames) -> bool {
    is_builtin_function(name)
        || CONSTANTS.contains(&name)
        || CHARACTER_MODE_GREEK.contains(&name)
        || user.get(name).is_some()
}

/// The directions of a one-sided limit, `lim(f, x, p, left)` (F4a); in character mode these
/// whole words are not split.
pub const LIMIT_DIRECTIONS: [&str; 2] = ["left", "right"];

/// Splits one name token (a letter followed by letters, ASCII digits or `_`) into the byte ranges
/// of its parts in character mode (N2–N4):
///
/// - a name containing `_`, or exactly `left` or `right` (F4a), is never split (N3): one part;
/// - otherwise, scanning left to right, the longest known name (see [`is_character_mode_name`])
///   starting at the current position is one part (N2);
/// - else a run of ASCII digits is one part, a number factor (N4: `x2` = `x·2`);
/// - else the single letter at the current position is one part (a one-letter variable).
pub fn split_character_mode(word: &str, user: &UserNames) -> Vec<Range<usize>> {
    // N3: a name containing `_` is never split; F4a: nor are the limit directions.
    if word.contains('_') || LIMIT_DIRECTIONS.contains(&word) {
        return std::iter::once(0..word.len()).collect();
    }
    // No known name is longer than this, so longer prefixes can never match (N2).
    let max_len = longest_known_name_len(user);
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut p = 0;
    while p < word.len() {
        // N2: the longest known name starting at `p` is one part.
        if let Some(range) = longest_known_name(word, p, user, max_len) {
            p = range.end;
            parts.push(range);
            continue;
        }
        let rest = &word[p..];
        match rest.chars().next() {
            // N4: the maximal run of ASCII digits starting at `p` is one part.
            Some(c) if c.is_ascii_digit() => {
                let len = rest
                    .find(|ch: char| !ch.is_ascii_digit())
                    .unwrap_or(rest.len());
                parts.push(p..p + len);
                p += len;
            }
            // The single char at `p` (may be multi-byte) is one part.
            Some(c) => {
                let end = p + c.len_utf8();
                parts.push(p..end);
                p = end;
            }
            // `p < word.len()` guarantees a char here.
            None => break,
        }
    }
    parts
}

/// The byte length of the longest known name in character mode (N2): the longest built-in
/// function (the matrix functions included), constant, character-mode Greek name, or
/// user-defined name.
fn longest_known_name_len(user: &UserNames) -> usize {
    BUILTIN_FUNCTIONS
        .iter()
        .chain(MATRIX_FUNCTIONS.iter())
        .chain(CONSTANTS.iter())
        .chain(CHARACTER_MODE_GREEK.iter())
        .map(|name| name.len())
        .chain(user.0.keys().map(String::len))
        .max()
        .unwrap_or(0)
}

/// The longest prefix of `word[p..]` that ends on a char boundary and is a known name in
/// character mode, as the range `p..end`; `None` if there is no such prefix (N2). Only ends up
/// to `max_len` (the longest known name, see [`longest_known_name_len`]) can match, so the walk
/// stops there. Prefixes may contain digits (a user name like `x2`).
fn longest_known_name(
    word: &str,
    p: usize,
    user: &UserNames,
    max_len: usize,
) -> Option<Range<usize>> {
    let rest = &word[p..];
    // Candidate ends relative to `p`, ascending: every char boundary of `rest` up to `max_len`,
    // plus `rest.len()` itself when within `max_len` (the empty prefix is never a known name).
    // The largest matching end is the longest known-name prefix.
    let mut best = None;
    for end in rest
        .char_indices()
        .map(|(i, _)| i)
        .take_while(|&i| i <= max_len)
        .chain((rest.len() <= max_len).then_some(rest.len()))
    {
        if end != 0 && is_character_mode_name(&rest[..end], user) {
            best = Some(end);
        }
    }
    best.map(|end| p..p + end)
}
