//! The parse context of a session: the settings, the definitions' names and the entries, all
//! borrowed from the session.

use acas_expr::ParseErrorKind;
use acas_expr::build::*;
use acas_expr::parser::{ImplicitMul, InputMode, parse};
use acas_session::{Session, SessionSettings};

mod common;
use common::typed;

#[test]
fn a_new_session_parses_in_the_default_context() {
    let s = Session::new();
    let ctx = s.parse_context();
    assert_eq!(ctx.input_mode, InputMode::Character);
    assert_eq!(ctx.implicit_mul, ImplicitMul::Normal);
    assert_eq!(
        parse("2xy", &ctx),
        Ok(mul(vec![int(2), sym("x"), sym("y")]))
    );
    let e = parse("#1", &ctx).expect_err("no entries");
    assert_eq!(e.kind, ParseErrorKind::UnknownEntry(1));
}

#[test]
fn the_settings_choose_the_modes() {
    let mut s = Session::new();
    s.set_settings(SessionSettings {
        input_mode: InputMode::Word,
        implicit_mul: ImplicitMul::Tight,
        ..Default::default()
    });
    let ctx = s.parse_context();
    assert_eq!(ctx.input_mode, InputMode::Word);
    assert_eq!(ctx.implicit_mul, ImplicitMul::Tight);
    // word mode: `xy` is one name; tight: `1/2xy` is 1/(2·xy)
    assert_eq!(
        parse("1/2xy", &ctx),
        Ok(div(int(1), mul(vec![int(2), sym("xy")])))
    );
}

#[test]
fn the_definitions_name_user_names() {
    let mut s = Session::new();
    typed(&mut s, define(sym("ab"), int(5)));
    typed(&mut s, define(call("f", vec![sym("x")]), sym("x")));
    let ctx = s.parse_context();
    assert_eq!(parse("2ab", &ctx), Ok(mul(vec![int(2), sym("ab")])));
    assert_eq!(
        parse("f(t+1)", &ctx),
        Ok(call("f", vec![add(vec![sym("t"), int(1)])]))
    );
}

#[test]
fn a_declaration_names_its_variable_for_the_parser() {
    let mut s = Session::new();
    typed(&mut s, declare("myvar", "integer", "positive"));
    let ctx = s.parse_context();
    // In the default (character) mode, the declared multi-letter name parses as one name.
    assert_eq!(parse("2myvar", &ctx), Ok(mul(vec![int(2), sym("myvar")])));
}

#[test]
fn hash_n_reads_the_entries() {
    let mut s = Session::new();
    typed(&mut s, add(vec![sym("a"), sym("b")]));
    typed(&mut s, sym("c"));
    assert_eq!(
        parse("#1*#2", &s.parse_context()),
        Ok(mul(vec![add(vec![sym("a"), sym("b")]), sym("c")]))
    );
}

#[test]
fn the_context_borrows_without_copying() {
    // the entry the parser sees is the session's own expression, not a copy
    let mut s = Session::new();
    typed(&mut s, sym("x"));
    let ctx = s.parse_context();
    let seen = ctx.entries.entry(1).expect("#1");
    let own = s.entries()[0].expr().expect("an expression");
    assert!(std::ptr::eq(seen, own));
    assert!(std::ptr::eq(ctx.user_names, s.definitions().user_names()));
}

#[test]
fn the_input_radix_is_part_of_the_context() {
    let mut s = Session::new();
    assert_eq!(s.parse_context().radix_in, 10);
    s.set_settings(SessionSettings {
        radix_in: 16,
        ..Default::default()
    });
    let ctx = s.parse_context();
    assert_eq!(ctx.radix_in, 16);
    assert_eq!(parse("0ff", &ctx), Ok(int(255)));
    assert_eq!(parse("10", &ctx), Ok(int(16)));
}

#[test]
fn the_output_radix_does_not_change_what_is_read() {
    let mut s = Session::new();
    s.set_settings(SessionSettings {
        radix_out: 2,
        ..Default::default()
    });
    assert_eq!(parse("101", &s.parse_context()), Ok(int(101)));
}
