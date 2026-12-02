//! `acas-expr`: the AkinoCAS expression tree (AST), input lexer and parser, and printers.

pub mod ast;
pub mod normal;

pub use ast::{Decimal, Expr, Head, Name, Path, build};
pub use normal::is_normal_form;
