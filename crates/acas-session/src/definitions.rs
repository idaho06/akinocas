//! The definitions environment (document-model.md §2.2): every `definition` entry in the
//! session, the later entry (higher position) winning for a name defined twice. It also gives
//! the parser the names the definitions introduce (input-syntax N2).

use std::collections::BTreeMap;

use acas_expr::names::{UserName, UserNames};
use acas_expr::{Expr, Head};

use crate::entry::{Entry, EntryId};

/// One definition: the entry `target := value` that currently defines a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// The defining entry.
    pub id: EntryId,
    /// The left side: a name (`a`) or a function head with its parameters (`f(x, y)`).
    pub target: Expr,
    /// The right side.
    pub value: Expr,
}

/// The session's definitions by name, and the parser's view of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Definitions {
    by_name: BTreeMap<String, Definition>,
    user_names: UserNames,
}

impl Definitions {
    /// The definitions made by `entries`, in display order: a later definition of a name
    /// replaces an earlier one.
    pub fn from_entries<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Self {
        let mut defs = Self::default();
        for entry in entries {
            defs.record(entry);
        }
        defs
    }

    /// Records `entry` if it is a definition, replacing any earlier definition of its name.
    pub(crate) fn record(&mut self, entry: &Entry) {
        let Some(Expr::Node(Head::Define, sides)) = entry.expr() else {
            return;
        };
        let [target, value] = sides.as_slice() else {
            return;
        };
        let Some((name, kind)) = defined_name(target) else {
            return;
        };
        self.user_names.define(name, kind);
        let def = Definition {
            id: entry.id,
            target: target.clone(),
            value: value.clone(),
        };
        self.by_name.insert(name.to_string(), def);
    }

    /// The definition of `name`, if any.
    pub fn get(&self, name: &str) -> Option<&Definition> {
        self.by_name.get(name)
    }

    /// The number of defined names.
    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    /// Whether no name is defined.
    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    /// The definitions in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Definition)> {
        self.by_name.iter().map(|(name, def)| (name.as_str(), def))
    }

    /// The names the definitions introduce, for the parser (N2).
    pub fn user_names(&self) -> &UserNames {
        &self.user_names
    }
}

/// The name a definition's left side defines and what it stands for: `a` is a variable,
/// `f(x, y)` a function of arity 2. Any other left side defines nothing.
fn defined_name(target: &Expr) -> Option<(&str, UserName)> {
    match target {
        Expr::Sym(name) => Some((name.as_str(), UserName::Variable)),
        Expr::Node(Head::Call(name), params) => Some((
            name.as_str(),
            UserName::Function {
                arity: params.len(),
            },
        )),
        _ => None,
    }
}
