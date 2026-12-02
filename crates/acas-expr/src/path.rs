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
        todo!("Path::root")
    }

    /// Whether this is the root path.
    pub fn is_root(&self) -> bool {
        todo!("Path::is_root")
    }

    /// The path of the parent node; `None` for the root.
    pub fn parent(&self) -> Option<Path> {
        todo!("Path::parent")
    }

    /// The path of child `i` of this node (not checked against any tree).
    pub fn child(&self, i: usize) -> Path {
        let _ = i;
        todo!("Path::child")
    }

    /// The path of the next sibling in `root`; `None` for the root, for the last child, or if
    /// this path is not in `root`.
    pub fn next_sibling(&self, root: &Expr) -> Option<Path> {
        let _ = root;
        todo!("Path::next_sibling")
    }

    /// The path of the previous sibling in `root`; `None` for the root, for the first child, or
    /// if this path is not in `root`.
    pub fn prev_sibling(&self, root: &Expr) -> Option<Path> {
        let _ = root;
        todo!("Path::prev_sibling")
    }

    /// The path of the first child in `root`; `None` if the node is an atom, has no children, or
    /// this path is not in `root`.
    pub fn first_child(&self, root: &Expr) -> Option<Path> {
        let _ = root;
        todo!("Path::first_child")
    }
}

impl Expr {
    /// The subexpression at `path`, if there is one.
    pub fn get(&self, path: &Path) -> Option<&Expr> {
        let _ = path;
        todo!("Expr::get")
    }

    /// A copy of this tree with the subexpression at `path` replaced by `new`. The result is not
    /// normalized (replacing a term of a sum by a sum nests the sums).
    pub fn replace_at(&self, path: &Path, new: Expr) -> Result<Expr, PathError> {
        let _ = (path, new);
        todo!("Expr::replace_at")
    }
}
