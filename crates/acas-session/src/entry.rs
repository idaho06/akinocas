//! Entries: one line of the algebra window — an expression or a comment — with its kind
//! (document-model.md §1).

use acas_expr::{Expr, Head};

use crate::provenance::Provenance;

/// The stable id of an entry. Ids start at 1, increase by one per appended entry and are never
/// reused, so they survive insertions and deletions (unlike the positional `#n`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u64);

/// What an entry holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// A mathematical expression (canonical meaning; the input text is never re-parsed, C4).
    Expr(Expr),
    /// Free text, not an expression.
    Comment(String),
}

/// What an entry is, from the shape of its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A plain expression (a relation nested inside, e.g. in a vector, counts as one).
    Expression,
    /// A top-level relation (`=`, `≠`, `<`, `≤`, `>`, `≥`).
    Equation,
    /// A top-level definition (`:=`).
    Definition,
    /// A comment.
    Comment,
}

/// One line of the algebra window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Stable id.
    pub id: EntryId,
    /// What the entry holds.
    pub body: Body,
    /// The text the user typed, if the entry was typed.
    pub input: Option<String>,
    /// How the entry was produced.
    pub provenance: Provenance,
}

impl Entry {
    /// The entry's expression, if it has one (a comment has none).
    pub fn expr(&self) -> Option<&Expr> {
        match &self.body {
            Body::Expr(expr) => Some(expr),
            Body::Comment(_) => None,
        }
    }

    /// The entry's kind: a comment from its body, the rest from the expression's root head.
    pub fn kind(&self) -> EntryKind {
        match &self.body {
            Body::Comment(_) => EntryKind::Comment,
            Body::Expr(Expr::Node(head, _)) if head.is_relation() => EntryKind::Equation,
            Body::Expr(Expr::Node(Head::Define, _)) => EntryKind::Definition,
            Body::Expr(_) => EntryKind::Expression,
        }
    }
}
