//! The shared walkers over the expression tree: [`Expr::any`] searches it, and
//! [`Expr::map_bottom_up`] and [`Expr::try_map_bottom_up`] rebuild it bottom-up.

use crate::Expr;

impl Expr {
    /// Whether this node or any node below it satisfies `pred`. The test runs pre-order — the
    /// node itself first, then its children left to right — and stops at the first match.
    pub fn any(&self, pred: impl Fn(&Expr) -> bool) -> bool {
        // `pred` as a trait object, so the recursion does not add a `&` layer to the generic
        // parameter at every level.
        fn go(expr: &Expr, pred: &dyn Fn(&Expr) -> bool) -> bool {
            pred(expr)
                || match expr {
                    Expr::Node(_, children) => children.iter().any(|child| go(child, pred)),
                    _ => false,
                }
        }
        go(self, &pred)
    }

    /// The tree rebuilt bottom-up: every child is mapped first, left to right, and then `f`
    /// receives each node — leaves included — with its children already mapped, and returns
    /// the node's replacement.
    pub fn map_bottom_up(&self, mut f: impl FnMut(Expr) -> Expr) -> Expr {
        // `f` as a trait object, so the recursion does not add a `&mut` layer to the generic
        // parameter at every level.
        fn go(expr: &Expr, f: &mut dyn FnMut(Expr) -> Expr) -> Expr {
            let mapped = match expr {
                Expr::Node(head, children) => Expr::Node(
                    head.clone(),
                    children.iter().map(|child| go(child, f)).collect(),
                ),
                leaf => leaf.clone(),
            };
            f(mapped)
        }
        go(self, &mut f)
    }

    /// Like [`Expr::map_bottom_up`], but `f` returns a `Result`: the walk stops at the first
    /// error and returns it, so no node after the failing one is visited.
    pub fn try_map_bottom_up<E>(
        &self,
        mut f: impl FnMut(Expr) -> Result<Expr, E>,
    ) -> Result<Expr, E> {
        // `f` as a trait object, so the recursion does not add a `&mut` layer to the generic
        // parameter at every level.
        fn go<E>(expr: &Expr, f: &mut dyn FnMut(Expr) -> Result<Expr, E>) -> Result<Expr, E> {
            let mapped = match expr {
                Expr::Node(head, children) => {
                    let children = children
                        .iter()
                        .map(|child| go(child, f))
                        .collect::<Result<Vec<_>, _>>()?;
                    Expr::Node(head.clone(), children)
                }
                leaf => leaf.clone(),
            };
            f(mapped)
        }
        go(self, &mut f)
    }
}
