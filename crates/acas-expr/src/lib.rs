//! `acas-expr`: the AkinoCAS expression tree (AST), input lexer and parser, and printers.

pub mod ast;
pub mod lexer;
pub mod normal;
pub mod path;

pub use ast::{Decimal, Expr, Head, Name, Path, build};
pub use normal::is_normal_form;
pub use path::PathError;
