//! `acas-expr`: the AkinoCAS expression tree (AST), input lexer and parser, and printers.

pub mod ast;
mod diagnose;
pub mod error;
mod free;
pub mod lexer;
pub mod names;
pub mod normal;
pub mod parser;
pub mod path;
pub mod print;
pub mod radix;
pub mod relation;
#[cfg(feature = "serde")]
mod serde_impl;
mod substitute;
mod walk;

pub use ast::{Bound, ChainKind, Decimal, Expr, Head, Interval, Name, Path, build, exact_number};
pub use diagnose::{
    Diagnostic, DiagnosticKind, ProductCall, UnknownCall, diagnose, index_subscripts,
    product_calls, unknown_calls,
};
pub use error::{Hint, ParseError, ParseErrorKind};
pub use free::{free_variable_names, free_variables, has_free_variable};
pub use lexer::is_valid_name;
pub use normal::is_normal_form;
pub use path::PathError;
pub use print::canonical::{parse_canonical, print_canonical, print_canonical_in};
pub use print::latex::{print_latex, print_latex_in};
pub use print::mathml::{MathTheme, print_mathml, print_mathml_in};
pub use print::starmath::{print_starmath, print_starmath_in};
pub use radix::NumberStyle;
pub use substitute::{substitute, substitute_text};
