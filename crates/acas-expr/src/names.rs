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

/// Reserved constant names (input-syntax.md N5).
pub const CONSTANTS: &[&str] = &["pi", "e", "i", "inf"];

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

/// Whether `name` is a built-in function (F5).
pub fn is_builtin_function(name: &str) -> bool {
    BUILTIN_FUNCTIONS.contains(&name)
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
    pub fn new() -> Self {
        Self::default()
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

/// Splits one name token (a letter followed by letters, ASCII digits or `_`) into the byte ranges
/// of its parts in character mode (N2–N4):
///
/// - a name containing `_` is never split (N3): one part;
/// - otherwise, scanning left to right, the longest known name (see [`is_character_mode_name`])
///   starting at the current position is one part (N2);
/// - else a run of ASCII digits is one part, a number factor (N4: `x2` = `x·2`);
/// - else the single letter at the current position is one part (a one-letter variable).
pub fn split_character_mode(word: &str, user: &UserNames) -> Vec<Range<usize>> {
    let _ = (word, user);
    todo!("split_character_mode")
}
