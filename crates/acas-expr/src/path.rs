//! Navigation and replacement of subexpressions by [`Path`].
//!
//! A path is a list of child indices from the root; the empty path is the whole expression.
//! These operations are purely structural: they never normalize the tree.

use crate::ast::{Expr, Path};

/// An error from a path operation.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// The path does not lead to a subexpression of the tree.
    #[error("no subexpression at path {0:?}")]
    NotFound(Path),
}

impl Path {
    /// The path of the whole expression (no indices).
    pub fn root() -> Self {
        Path(Vec::new())
    }

    /// Whether this is the root path.
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    /// The path of the parent node; `None` for the root.
    pub fn parent(&self) -> Option<Path> {
        self.0.split_last().map(|(_, rest)| Path(rest.to_vec()))
    }

    /// The path of child `i` of this node (not checked against any tree).
    pub fn child(&self, i: usize) -> Path {
        let mut indices = self.0.clone();
        indices.push(i);
        Path(indices)
    }

    /// The path of the next sibling in `root`; `None` for the root, for the last child, or if
    /// this path is not in `root`.
    pub fn next_sibling(&self, root: &Expr) -> Option<Path> {
        let mut indices = self.0.clone();
        let last = indices.last_mut()?;
        *last = last.checked_add(1)?;
        let next = Path(indices);
        // `next` differs from `self` only in the last index, so it is in `root` only if `self`
        // is: one lookup covers both.
        root.get(&next)?;
        Some(next)
    }

    /// The path of the previous sibling in `root`; `None` for the root, for the first child, or
    /// if this path is not in `root`.
    pub fn prev_sibling(&self, root: &Expr) -> Option<Path> {
        let mut indices = self.0.clone();
        let last = indices.last_mut()?;
        *last = last.checked_sub(1)?;
        root.get(self)?;
        Some(Path(indices))
    }

    /// The path of the first child in `root`; `None` if the node is an atom, has no children, or
    /// this path is not in `root`.
    pub fn first_child(&self, root: &Expr) -> Option<Path> {
        match root.get(self)? {
            Expr::Node(_, children) if !children.is_empty() => Some(self.child(0)),
            _ => None,
        }
    }

    /// The path of the last child in `root`; `None` if the node is an atom, has no children, or
    /// this path is not in `root`.
    pub fn last_child(&self, root: &Expr) -> Option<Path> {
        match root.get(self)? {
            Expr::Node(_, children) if !children.is_empty() => Some(self.child(children.len() - 1)),
            _ => None,
        }
    }

    /// The path of the first sibling in `root` (this path itself when it is the first child);
    /// `None` for the root or if this path is not in `root`.
    pub fn first_sibling(&self, root: &Expr) -> Option<Path> {
        root.get(self)?;
        self.parent()?.first_child(root)
    }

    /// The path of the last sibling in `root` (this path itself when it is the last child);
    /// `None` for the root or if this path is not in `root`.
    pub fn last_sibling(&self, root: &Expr) -> Option<Path> {
        root.get(self)?;
        self.parent()?.last_child(root)
    }
}

impl Expr {
    /// The subexpression at `path`, if there is one.
    pub fn get(&self, path: &Path) -> Option<&Expr> {
        let mut current = self;
        for &index in &path.0 {
            let Expr::Node(_, children) = current else {
                return None;
            };
            current = children.get(index)?;
        }
        Some(current)
    }

    /// A copy of this tree with the subexpression at `path` replaced by `new`. The result is not
    /// normalized (replacing a term of a sum by a sum nests the sums).
    pub fn replace_at(&self, path: &Path, new: Expr) -> Result<Expr, PathError> {
        replace_in(self, &path.0, path, new)
    }
}

/// Replaces the subexpression at `indices` in `expr` by `new`, reporting `path` on failure.
fn replace_in(expr: &Expr, indices: &[usize], path: &Path, new: Expr) -> Result<Expr, PathError> {
    let Some((&index, rest)) = indices.split_first() else {
        return Ok(new);
    };
    let Expr::Node(head, children) = expr else {
        return Err(PathError::NotFound(path.clone()));
    };
    let Some(child) = children.get(index) else {
        return Err(PathError::NotFound(path.clone()));
    };
    let mut replaced = Some(replace_in(child, rest, path, new)?);
    // Clone every child except the one being replaced.
    let new_children = children
        .iter()
        .enumerate()
        .map(|(i, c)| match replaced.take_if(|_| i == index) {
            Some(r) => r,
            None => c.clone(),
        })
        .collect();
    Ok(Expr::Node(head.clone(), new_children))
}
