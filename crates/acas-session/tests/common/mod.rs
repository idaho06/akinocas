//! Helpers shared by the session tests. Each test binary uses only some of them.

#![allow(dead_code)]

use std::collections::BTreeMap;

use acas_expr::build::sym;
use acas_expr::{Expr, Path};
use acas_session::{Body, EntryId, Provenance, Session, SessionSettings};

/// Appends `expr` as a typed entry with no input text.
pub fn typed(s: &mut Session, expr: Expr) -> EntryId {
    s.append(expr, None, Provenance::Authored)
}

/// `#1 = a`, `#2 = b`, `#3 = c`, typed.
pub fn abc() -> (Session, [EntryId; 3]) {
    let mut s = Session::new();
    let ids = [
        typed(&mut s, sym("a")),
        typed(&mut s, sym("b")),
        typed(&mut s, sym("c")),
    ];
    (s, ids)
}

/// The entries in display order: a name for a symbol, `?text` for a comment, the tree otherwise.
pub fn order(s: &Session) -> Vec<String> {
    s.entries()
        .iter()
        .map(|e| match &e.body {
            Body::Expr(Expr::Sym(name)) => name.as_str().to_string(),
            Body::Expr(other) => format!("{other:?}"),
            Body::Comment(text) => format!("?{text}"),
        })
        .collect()
}

/// A command's provenance with no options and the default settings.
pub fn command(command: &str, inputs: Vec<EntryId>, selection: Option<Path>) -> Provenance {
    Provenance::Command {
        command: command.into(),
        inputs,
        selection,
        args: BTreeMap::new(),
        settings: SessionSettings::default(),
    }
}

/// The display name the app gives a command id (the app takes it from the registry).
pub fn name(command: &str) -> String {
    match command {
        "algebra.simplify" => "Simplify",
        "calculus.diff" => "Differentiate",
        other => other,
    }
    .to_string()
}
