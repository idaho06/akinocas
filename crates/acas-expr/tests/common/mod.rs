//! Helpers shared by the tests. Each test binary uses only some of them.

#![allow(dead_code)]

pub mod generate;

use acas_expr::build::sym;
use acas_expr::names::{UserName, UserNames};
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{Expr, ParseError, is_normal_form};

/// Parses `input` in `ctx`, panicking on an error, and checks the result is in normal form.
pub fn parse_ok(input: &str, ctx: &ParseContext) -> Expr {
    let e = parse(input, ctx).unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

/// The error of parsing `input` in `ctx`, panicking if it parses.
pub fn parse_err(input: &str, ctx: &ParseContext) -> ParseError {
    match parse(input, ctx) {
        Ok(e) => panic!("parse({input:?}) should fail, got {e:?}"),
        Err(e) => e,
    }
}

/// The default context in word mode.
pub fn word_ctx() -> ParseContext {
    ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    }
}

/// A session with the user-defined `names`.
pub fn user_names(names: &[(&str, UserName)]) -> UserNames {
    let mut user = UserNames::new();
    for (name, kind) in names {
        user.define(*name, *kind);
    }
    user
}

pub fn x() -> Expr {
    sym("x")
}
pub fn y() -> Expr {
    sym("y")
}
pub fn a() -> Expr {
    sym("a")
}
pub fn b() -> Expr {
    sym("b")
}
pub fn c() -> Expr {
    sym("c")
}
