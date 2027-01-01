//! Expression tree types.
//!
//! The parser produces trees in **normal form**:
//!
//! 1. No negative literals: `Int` and `Decimal` mantissas are ≥ 0; a negative value is `Neg(x)`.
//! 2. `Add` and `Mul` have ≥ 2 children, and no child has the same head as its parent (flat).
//! 3. Subtraction is a negated term: `a - b + c` = `Add[a, Neg b, c]`.
//! 4. `Div`, `Pow`, the relations and `Define` are binary; `Neg`, `Factorial`,
//!    `DoubleFactorial` and `Transpose` are unary; `And` and `Or` are n-ary (≥ 2) and flat;
//!    `Vector` has any number of children (`[]` is the empty list); `Matrix` has ≥ 1 child,
//!    all `Vector` rows of equal length (a row is never empty and holds no relation);
//!    `Declare` is `[Sym, Sym, Sym]` or the five-child range shape (see [`Head::Declare`]).
//! 5. Calculus nodes: `Diff [f, x, n]`, `Integral [f, x]` or `[f, x, a, b]`, `Limit [f, x, p]` or
//!    `[f, x, p, dir]`, `Sum`/`Product [f, k, a, b]`, `Taylor [f, x, p, n]`.
//! 6. No `Rational` and no `Opaque` (these come only from the engine).

use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use crate::free::free_variable_names;
use crate::names::{
    DECLARATION_DOMAINS, DECLARATION_RANGE, ROOT_OF, is_binder_function, is_solve_function,
};

/// One end of a declared interval: an exact number, or an infinite end.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Bound {
    /// The exact value, `None` for an infinite end (`-inf` on the left, `inf` on the right).
    pub value: Option<BigRational>,
    /// Whether the end belongs to the interval; an infinite end never does.
    pub closed: bool,
}

/// The interval of a declaration such as `b :∈ Real (1, inf)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Interval {
    /// The left end.
    pub lower: Bound,
    /// The right end.
    pub upper: Bound,
}

/// A mathematical expression.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Expr {
    /// An integer; ≥ 0 in normal form.
    Int(BigInt),
    /// A rational number (> 0, denominator > 1); produced by the engine, never by the parser.
    Rational(BigRational),
    /// An exact decimal: as typed (`1.5`, `2e3`) or an approximation result.
    Decimal(Decimal),
    /// A variable or constant name (`x`, `pi`, `e`, `i`, `inf`, `zoo`, `nan`, `deg`, `rad`).
    Sym(Name),
    /// A node: a head applied to children.
    Node(Head, Vec<Expr>),
}

/// An exact decimal number `mantissa · 10^exp10`, kept as typed (`1.50` = `{150, -2}`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Decimal {
    /// The digits as an integer; ≥ 0 in normal form.
    pub mantissa: BigInt,
    /// The power of ten the mantissa is scaled by.
    pub exp10: i32,
}

impl Decimal {
    /// The largest `|exp10|` the lexer accepts. Past it a decimal costs too much
    /// to print or to make exact, so [`Decimal::value`] gives `None`.
    pub const MAX_EXP10: i32 = 100_000;

    /// The exact value `mantissa · 10^exp10`, in lowest terms; `None` when `|exp10|` is above
    /// [`Decimal::MAX_EXP10`].
    pub fn value(&self) -> Option<BigRational> {
        let exp = self.exp10.unsigned_abs();
        if exp > Decimal::MAX_EXP10.unsigned_abs() {
            return None;
        }
        let scale = BigInt::from(10).pow(exp);
        if self.exp10 >= 0 {
            Some(BigRational::from_integer(self.mantissa.clone() * scale))
        } else {
            Some(BigRational::new(self.mantissa.clone(), scale))
        }
    }

    /// The nearest `f64` to the value: `±inf` past `f64`'s range, `0` below it. The decimal
    /// exponent is estimated from the digit count first, so a huge `exp10` never builds a
    /// huge string.
    pub fn to_f64(&self) -> f64 {
        let sign = self.mantissa.sign();
        if sign == Sign::NoSign {
            return 0.0;
        }
        // Digits of |mantissa|; exp10 + digits is roughly the value's decimal exponent.
        let digits = self.mantissa.magnitude().to_string().len() as i64;
        let scale = i64::from(self.exp10).saturating_add(digits);
        if scale > 400 {
            return if sign == Sign::Plus {
                f64::INFINITY
            } else {
                f64::NEG_INFINITY
            };
        }
        if scale < -400 {
            return 0.0;
        }
        format!("{}e{}", self.mantissa, self.exp10)
            .parse::<f64>()
            .unwrap_or(f64::NAN)
    }
}

/// A variable, constant or function name. Never empty in trees built by the parser.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name(String);

impl Name {
    /// Creates a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The two relations of a chained relation `a < x < b` (see [`Head::Chain`]): each is `<` or `≤`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChainKind {
    /// `a < x < b`.
    LtLt,
    /// `a ≤ x < b`.
    LeLt,
    /// `a < x ≤ b`.
    LtLe,
    /// `a ≤ x ≤ b`.
    LeLe,
}

impl ChainKind {
    /// The kind whose lower and upper relations are `≤` where the flags say so.
    pub fn new(lower_closed: bool, upper_closed: bool) -> Self {
        match (lower_closed, upper_closed) {
            (false, false) => Self::LtLt,
            (true, false) => Self::LeLt,
            (false, true) => Self::LtLe,
            (true, true) => Self::LeLe,
        }
    }

    /// Whether the lower relation `a ? x` is `≤`.
    pub fn lower_closed(self) -> bool {
        matches!(self, Self::LeLt | Self::LeLe)
    }

    /// Whether the upper relation `x ? b` is `≤`.
    pub fn upper_closed(self) -> bool {
        matches!(self, Self::LtLe | Self::LeLe)
    }
}

/// The operation of a [`Expr::Node`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Head {
    /// Sum, n-ary (≥ 2), flat. Subtraction is an `Add` with a `Neg` child.
    Add,
    /// Negation, unary.
    Neg,
    /// Product, n-ary (≥ 2), flat.
    Mul,
    /// Quotient, binary.
    Div,
    /// Power, binary.
    Pow,
    /// Factorial `n!`, unary.
    Factorial,
    /// Double factorial `n!!`, unary: two adjacent marks form one operator, unlike `(n!)!`.
    DoubleFactorial,
    /// Transpose ``A` ``, unary: the postfix backquote; a typed one-argument
    /// `transpose(A)` parses to the same node.
    Transpose,
    /// Equation `a = b`.
    Eq,
    /// `a ≠ b`.
    Ne,
    /// `a < b`.
    Lt,
    /// `a ≤ b`.
    Le,
    /// `a > b`.
    Gt,
    /// `a ≥ b`.
    Ge,
    /// A chained relation `a < x < b`, `a ≤ x < b`, `a < x ≤ b` or `a ≤ x ≤ b`: three children
    /// `[a, x, b]`, the kind saying which of the two relations are `≤`. Only an ascending chain
    /// exists. It is not a relation for [`Head::is_relation`].
    Chain(ChainKind),
    /// Conjunction `c1 and c2 and …`, n-ary (≥ 2), flat: no child has the same head. Every
    /// child is a relation, a [`Head::Chain`] or an `And`/`Or`. It is not a relation for
    /// [`Head::is_relation`].
    And,
    /// Disjunction `c1 or c2 or …`, n-ary (≥ 2), flat: no child has the same head. Every child
    /// is a relation, a [`Head::Chain`] or an `And`/`Or`. It is not a relation for
    /// [`Head::is_relation`].
    Or,
    /// Definition `a := b` or `f(x) := b`.
    Define,
    /// Declaration `x :∈ Real (0, ∞)`:
    /// `[Sym(name), Sym(domain), Sym(interval)]`, the domain
    /// `real`, `integer` or `complex` and the interval `all`, `positive`, `negative`,
    /// `nonnegative` or `nonpositive` — or, for an interval of other exact bounds such as
    /// `(1, inf)`, the five-child shape `[Sym(name), Sym(domain), Sym(range), lower, upper]`
    /// with each end `open(v)` / `closed(v)` over the bound `v` as the parser reads it. Only at
    /// the top level.
    Declare,
    /// A built-in or engine function (`sin`, `erf`, `RootOf`, …), any arity. The binder
    /// functions ([`is_binder_function`]: the list generators
    /// [`LIST_GENERATORS`](crate::names::LIST_GENERATORS) — `vector`, `iterates`, `iterate`,
    /// `solve` — plus `diff`, `int`, `lim`, `sum`, `prod`, `taylor`) are `Fn` nodes too, and
    /// they bind child 1 in child 0 like the calculus heads (see [`Expr::binder_role`]);
    /// `solve`'s child 1 may also be a vector of unknowns, all bound (see
    /// [`Expr::bound_variables`]).
    Fn(Name),
    /// A user-defined function application `f(x)`.
    Call(Name),
    /// A vector `[a, b, c]`; `[]` is the empty vector (no children).
    Vector,
    /// A matrix: ≥ 1 child, all `Vector` rows of equal length holding no relation.
    Matrix,
    /// Derivative `[f, x, n]`.
    Diff,
    /// Integral `[f, x]` or definite `[f, x, a, b]`.
    Integral,
    /// Limit `[f, x, p]` or one-sided `[f, x, p, dir]`, `dir` = `Sym("left" | "right")`.
    Limit,
    /// Sum `[f, k, a, b]`.
    Sum,
    /// Product `[f, k, a, b]`.
    Product,
    /// Taylor polynomial `[f, x, p, n]` of degree n.
    Taylor,
    /// An engine node we cannot classify; printed, never evaluated by us; children kept.
    Opaque(String),
}

impl Head {
    /// Whether this is one of the six relation heads: `=`, `≠`, `<`, `≤`, `>`, `≥`.
    pub fn is_relation(&self) -> bool {
        matches!(
            self,
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge
        )
    }

    /// Whether a node with this head is a [`ROOT_OF`]: a call as read from canonical text, a
    /// function as the engine builds it.
    pub fn is_root_of(&self) -> bool {
        matches!(self, Head::Fn(name) | Head::Call(name) if name.as_str() == ROOT_OF)
    }

    /// Whether this head binds child 1 as a variable in child 0: `Diff`, `Integral`, `Limit`,
    /// `Sum`, `Product`, `Taylor`.
    ///
    /// ```
    /// use acas_expr::Head;
    ///
    /// assert!(Head::Sum.is_binder());
    /// assert!(!Head::Add.is_binder());
    /// ```
    pub fn is_binder(&self) -> bool {
        matches!(
            self,
            Head::Diff | Head::Integral | Head::Limit | Head::Sum | Head::Product | Head::Taylor
        )
    }
}

/// The role a child of a binder node plays — a calculus binder ([`Head::is_binder`]), a
/// binder function application ([`is_binder_function`]) or a [`ROOT_OF`]: child 0 is the body
/// the variable is bound in, child 1 is that variable (except in the two-argument `RootOf`,
/// which does not name it), a `Limit`'s child 3 is the direction, and every other child
/// (bounds, point, order, step, root index) is outside the binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinderRole {
    /// Child 0: the body, in which the bound variable is bound.
    Body,
    /// Child 1: the bound variable itself.
    BoundVariable,
    /// Child 3 of a `Limit`: the direction (`left`/`right`).
    Direction,
    /// Any other child: outside the binding.
    Outside,
}

/// Whether a node with this head binds child 1 as a variable in its body (child 0): one of the
/// calculus binders ([`Head::is_binder`]) or a binder function application
/// ([`is_binder_function`]), whose first argument is a body and whose second is the variable
/// bound in it.
fn binds_variable(head: &Head) -> bool {
    head.is_binder() || matches!(head, Head::Fn(name) if is_binder_function(name.as_str()))
}

impl Expr {
    /// The number of levels in the tree: 1 for a leaf, 1 + the deepest child for a node
    /// Computed with an explicit stack, so any depth is safe to measure.
    pub fn depth(&self) -> usize {
        let mut deepest = 0;
        let mut stack = vec![(self, 1)];
        while let Some((expr, level)) = stack.pop() {
            deepest = deepest.max(level);
            if let Expr::Node(_, children) = expr {
                stack.extend(children.iter().map(|child| (child, level + 1)));
            }
        }
        deepest
    }

    /// The variable this node binds, if it is a binder — a calculus head ([`Head::is_binder`])
    /// or a binder function application ([`is_binder_function`]) — with a `Sym` in child 1: in
    /// `Diff [f, x, n]` that is `x`, in `Sum [f, k, a, b]` and in `vector(f, k, a, b)` that is
    /// `k`, and the body (child 0) treats it as bound. When child 1 is a vector of unknowns
    /// (`solve(eq, [x, y])`) there is no single bound variable; see
    /// [`Expr::bound_variables`].
    ///
    /// A [`ROOT_OF`] binds the variable of its polynomial: child 1 of `RootOf(p, x, k)`, and
    /// in `RootOf(p, k)` the only variable of `p`, if it has just one.
    pub fn bound_variable(&self) -> Option<&Name> {
        match self {
            Expr::Node(head, children) if head.is_root_of() => match children.as_slice() {
                [_, Expr::Sym(name), _] => Some(name),
                [polynomial, _] => {
                    let variables = free_variable_names(polynomial);
                    variables.first().copied().filter(|_| variables.len() == 1)
                }
                _ => None,
            },
            Expr::Node(head, children) if binds_variable(head) => match children.get(1) {
                Some(Expr::Sym(name)) => Some(name),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether this node is an open binder — `diff`, `taylor` or an indefinite `int` — whose
    /// value is again a function of its variable. Every other binder keeps its variable to
    /// itself.
    pub fn is_open_binder(&self) -> bool {
        let Expr::Node(head, children) = self else {
            return false;
        };
        match head {
            Head::Diff | Head::Taylor => true,
            Head::Integral => children.len() == 2,
            Head::Fn(name) => match name.as_str() {
                "diff" | "taylor" => true,
                "int" => children.len() == 2,
                _ => false,
            },
            _ => false,
        }
    }

    /// Every variable this node binds, when it is a binder — a calculus head
    /// ([`Head::is_binder`]) or a binder function application ([`is_binder_function`]): the one
    /// `Sym` in child 1 or, only for `solve` ([`is_solve_function`]), when child 1 is a
    /// `Vector` whose items are all `Sym`s (the unknowns of `solve(eq, [x, y])`), every one of
    /// them. Empty when it is not a binder or child 1 is neither a `Sym` nor such a vector. A
    /// `RootOf` binds the variable [`Expr::bound_variable`] gives.
    ///
    /// ```
    /// use acas_expr::{Expr, Head, Name, build};
    ///
    /// let solve = build::func(
    ///     "solve",
    ///     vec![
    ///         build::eq(build::add(vec![build::sym("x"), build::sym("y")]), build::sym("a")),
    ///         build::vector(vec![build::sym("x"), build::sym("y")]),
    ///     ],
    /// );
    /// let bound: Vec<&str> = solve.bound_variables().iter().map(|n| n.as_str()).collect();
    /// assert_eq!(bound, ["x", "y"]);
    /// // A vector in child 1 is not one single bound variable.
    /// assert_eq!(solve.bound_variable(), None);
    /// let iterates = build::func(
    ///     "iterates",
    ///     vec![build::sym("x"), build::sym("x"), build::int(1)],
    /// );
    /// assert_eq!(iterates.bound_variables(), vec![&Name::new("x")]);
    /// // Only `solve` binds a vector of unknowns; another binder binds nothing in one.
    /// let sum = build::node(
    ///     Head::Sum,
    ///     vec![
    ///         build::sym("k"),
    ///         build::vector(vec![build::sym("k")]),
    ///         build::int(1),
    ///         build::int(3),
    ///     ],
    /// );
    /// assert!(sum.bound_variables().is_empty());
    /// assert!(Expr::Sym(Name::new("x")).bound_variables().is_empty());
    /// ```
    pub fn bound_variables(&self) -> Vec<&Name> {
        // The single bound variable case is `Expr::bound_variable`'s.
        if let Some(var) = self.bound_variable() {
            return vec![var];
        }
        let Expr::Node(head, children) = self else {
            return Vec::new();
        };
        // Only `solve` takes a vector of unknowns in child 1; for any other binder a vector
        // there binds nothing.
        if !matches!(head, Head::Fn(name) if is_solve_function(name.as_str())) {
            return Vec::new();
        }
        match children.get(1) {
            Some(Expr::Node(Head::Vector, items)) => items
                .iter()
                .map(|item| match item {
                    Expr::Sym(name) => Some(name),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The role of child `child` of this node, when it is a binder — a calculus head
    /// ([`Head::is_binder`]) or a binder function application ([`is_binder_function`]);
    /// `None` when it is not a binder. Child 0 is [`BinderRole::Body`], child 1
    /// [`BinderRole::BoundVariable`], child 3 of a `Limit` [`BinderRole::Direction`], and any
    /// other child [`BinderRole::Outside`].
    ///
    /// ```
    /// use acas_expr::ast::BinderRole;
    /// use acas_expr::{Expr, Head, build};
    ///
    /// let limit = build::node(Head::Limit, vec![build::sym("x"), build::sym("x"), build::int(0), build::sym("left")]);
    /// assert_eq!(limit.binder_role(0), Some(BinderRole::Body));
    /// assert_eq!(limit.binder_role(1), Some(BinderRole::BoundVariable));
    /// assert_eq!(limit.binder_role(2), Some(BinderRole::Outside));
    /// assert_eq!(limit.binder_role(3), Some(BinderRole::Direction));
    /// let vector = build::func("vector", vec![build::sym("k"), build::sym("k"), build::int(1), build::int(5)]);
    /// assert_eq!(vector.binder_role(0), Some(BinderRole::Body));
    /// assert_eq!(vector.binder_role(1), Some(BinderRole::BoundVariable));
    /// assert_eq!(vector.binder_role(3), Some(BinderRole::Outside));
    /// assert_eq!(Expr::Sym(acas_expr::Name::new("x")).binder_role(0), None);
    /// ```
    pub fn binder_role(&self, child: usize) -> Option<BinderRole> {
        match self {
            Expr::Node(head, children) if head.is_root_of() => {
                self.bound_variable()?;
                Some(match child {
                    0 => BinderRole::Body,
                    1 if children.len() == 3 => BinderRole::BoundVariable,
                    _ => BinderRole::Outside,
                })
            }
            Expr::Node(head, _) if binds_variable(head) => Some(match child {
                0 => BinderRole::Body,
                1 => BinderRole::BoundVariable,
                3 if matches!(head, Head::Limit) => BinderRole::Direction,
                _ => BinderRole::Outside,
            }),
            _ => None,
        }
    }

    /// The declaration this expression is, if it is one: a `Declare` node's
    /// `[Sym(name), Sym(domain), Sym(interval)]` children as `(name, domain, interval)`, the
    /// domain and interval as stored, lowercase — `range` for the five-child shape, whose
    /// interval has other exact bounds. Any other expression — or a `Declare` node of
    /// another shape — is not a declaration.
    ///
    /// ```
    /// use acas_expr::{Expr, build};
    ///
    /// let decl = build::declare("x", "real", "positive");
    /// let (name, domain, interval) = decl.declaration().expect("a declaration");
    /// assert_eq!(name.as_str(), "x");
    /// assert_eq!((domain, interval), ("real", "positive"));
    /// assert_eq!(Expr::Sym(acas_expr::Name::new("x")).declaration(), None);
    /// ```
    pub fn declaration(&self) -> Option<(&Name, &str, &str)> {
        let Expr::Node(Head::Declare, children) = self else {
            return None;
        };
        declare_parts(children).map(|(_, name, domain, interval)| (name, domain, interval))
    }

    /// The interval of the declaration this expression is, `None` for `all`, for a malformed
    /// declaration and for any other expression. The four zero-bounded words read as their
    /// bounds (`positive` is `(0, inf)`, `nonnegative` `[0, inf)`, `negative` `(-inf, 0)`,
    /// `nonpositive` `(-inf, 0]`); a range reads its two ends exactly, an infinite end as
    /// `value: None, closed: false`.
    pub fn declaration_interval(&self) -> Option<Interval> {
        let Expr::Node(Head::Declare, children) = self else {
            return None;
        };
        let (_, _, domain, interval) = declare_parts(children)?;
        if !DECLARATION_DOMAINS.contains(&domain) || (domain == "complex" && interval != "all") {
            return None;
        }
        let zero = || Bound {
            value: Some(BigRational::from_integer(BigInt::from(0))),
            closed: false,
        };
        let infinite = || Bound {
            value: None,
            closed: false,
        };
        match interval {
            "all" => None,
            "positive" => Some(Interval {
                lower: zero(),
                upper: infinite(),
            }),
            "nonnegative" => Some(Interval {
                lower: Bound {
                    closed: true,
                    ..zero()
                },
                upper: infinite(),
            }),
            "negative" => Some(Interval {
                lower: infinite(),
                upper: zero(),
            }),
            "nonpositive" => Some(Interval {
                lower: infinite(),
                upper: Bound {
                    closed: true,
                    ..zero()
                },
            }),
            DECLARATION_RANGE => range_interval(children),
            _ => None,
        }
    }
}

/// What a declaration bound reads as: an exact finite value, or an infinite end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BoundValue {
    /// A finite exact value.
    Finite(BigRational),
    /// `inf`, the infinite right end.
    PosInf,
    /// `-inf`, the infinite left end.
    NegInf,
}

impl BoundValue {
    /// Whether `self` is strictly below `other`: a finite value is below `inf` and above
    /// `-inf`, which are above and below every finite value.
    pub(crate) fn below(&self, other: &BoundValue) -> bool {
        match (self, other) {
            (BoundValue::NegInf, BoundValue::NegInf) | (BoundValue::PosInf, BoundValue::PosInf) => {
                false
            }
            (BoundValue::Finite(a), BoundValue::Finite(b)) => a < b,
            (BoundValue::Finite(_), BoundValue::PosInf) | (BoundValue::NegInf, _) => true,
            (BoundValue::PosInf, _) | (_, BoundValue::NegInf) => false,
        }
    }
}

/// A plain integer, optionally negated by a `Neg`: `n` or `-n`, as a `BigInt`; `None` for
/// anything else.
fn plain_int(expr: &Expr) -> Option<BigInt> {
    match expr {
        Expr::Int(n) => Some(n.clone()),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [Expr::Int(n)] => Some(-n.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The bound a declaration's end expression reads as: a finite exact value, or an infinite
/// end (`inf` / `-inf`). The plain bound forms only — an integer, a decimal, a fraction
/// `p/q` of two integers with an optional minus on `p`, any of those negated by a `Neg` —
/// so anything else (a name other than `inf`, a sum, a power, a call, a quotient with a zero
/// or negated denominator) gives `None`.
pub(crate) fn bound_value(expr: &Expr) -> Option<BoundValue> {
    match expr {
        Expr::Decimal(d) => Some(BoundValue::Finite(d.value()?)),
        Expr::Sym(name) if name.as_str() == "inf" => Some(BoundValue::PosInf),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [Expr::Decimal(d)] => Some(BoundValue::Finite(-d.value()?)),
            [Expr::Sym(name)] if name.as_str() == "inf" => Some(BoundValue::NegInf),
            [inner] => plain_int(inner).map(|n| BoundValue::Finite(BigRational::from_integer(-n))),
            _ => None,
        },
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [numer, Expr::Int(denom)] if denom.sign() != Sign::NoSign => Some(BoundValue::Finite(
                BigRational::new(plain_int(numer)?, denom.clone()),
            )),
            _ => None,
        },
        _ => plain_int(expr).map(|n| BoundValue::Finite(BigRational::from_integer(n))),
    }
}

/// The exact value of a plain number expression — an integer, a decimal, a fraction `p/q` of
/// two integers with an optional minus, any of those negated — and `None` for anything else,
/// the infinite ends `inf` and `-inf` included.
pub fn exact_number(expr: &Expr) -> Option<BigRational> {
    match bound_value(expr)? {
        BoundValue::Finite(value) => Some(value),
        BoundValue::PosInf | BoundValue::NegInf => None,
    }
}

/// The interval of a declaration's five-child range shape — children 3 and 4, the two end
/// expressions — read as an [`Interval`], when they are well formed (see
/// [`interval_of_ends`]); `None` for any other shape.
pub(crate) fn range_interval(children: &[Expr]) -> Option<Interval> {
    let (lower_end, upper_end) = declare_range_ends(children)?;
    interval_of_ends(lower_end, upper_end)
}

/// The interval of two range ends — `open(v)` / `closed(v)` nodes — read as an [`Interval`]
/// when they are well formed: each end over a plain bound (see [`bound_value`]), an
/// infinite end open, `inf` only on the right, `-inf` only on the left, and the lower value
/// below the upper one (see [`bounds_well_formed`]). `None` otherwise.
pub(crate) fn interval_of_ends(lower_end: &Expr, upper_end: &Expr) -> Option<Interval> {
    let (lower_closed, lower_bound) = range_end_parts(lower_end)?;
    let (upper_closed, upper_bound) = range_end_parts(upper_end)?;
    let lower_value = bound_value(lower_bound)?;
    let upper_value = bound_value(upper_bound)?;
    if !bounds_well_formed(&lower_value, &upper_value, lower_closed, upper_closed) {
        return None;
    }
    let end = |closed: bool, value: &BoundValue| Bound {
        value: match value {
            BoundValue::Finite(v) => Some(v.clone()),
            BoundValue::PosInf | BoundValue::NegInf => None,
        },
        closed,
    };
    Some(Interval {
        lower: end(lower_closed, &lower_value),
        upper: end(upper_closed, &upper_value),
    })
}

/// Whether two bound values with their closed flags form a well-formed interval: an
/// infinite end is open, `inf` ends only on the right, `-inf` only on the left, and the
/// lower value is strictly below the upper one.
pub(crate) fn bounds_well_formed(
    lower: &BoundValue,
    upper: &BoundValue,
    lower_closed: bool,
    upper_closed: bool,
) -> bool {
    !(lower_closed && matches!(lower, BoundValue::NegInf))
        && !(upper_closed && matches!(upper, BoundValue::PosInf))
        && !matches!(lower, BoundValue::PosInf)
        && !matches!(upper, BoundValue::NegInf)
        && lower.below(upper)
}

/// One end of a range declaration as stored — `open(v)` or `closed(v)` over the bound `v` —
/// read as whether the end is closed and its bound expression; `None` for any other shape.
pub(crate) fn range_end_parts(end: &Expr) -> Option<(bool, &Expr)> {
    let Expr::Node(head, children) = end else {
        return None;
    };
    let [bound] = children.as_slice() else {
        return None;
    };
    let name = match head {
        Head::Fn(name) | Head::Call(name) => name.as_str(),
        _ => return None,
    };
    match name {
        "open" => Some((false, bound)),
        "closed" => Some((true, bound)),
        _ => None,
    }
}

/// One end of a range declaration: `open(v)` / `closed(v)` over the bound `v`.
pub(crate) fn range_end(closed: bool, bound: Expr) -> Expr {
    build::call(if closed { "closed" } else { "open" }, vec![bound])
}

/// A `Declare` node's children in a declared shape — `[Sym(name), Sym(domain), Sym(interval)]`
/// or, for an interval of other exact bounds, `[Sym(name), Sym(domain), Sym(range), lower,
/// upper]` — as `(name expression, name, domain, interval)`, the domain and interval as stored,
/// lowercase (`range` for the five-child shape); `None` for any other shape.
pub(crate) fn declare_parts(children: &[Expr]) -> Option<(&Expr, &Name, &str, &str)> {
    match children {
        [
            name @ Expr::Sym(sym),
            Expr::Sym(domain),
            Expr::Sym(interval),
        ] => Some((name, sym, domain.as_str(), interval.as_str())),
        [
            name @ Expr::Sym(sym),
            Expr::Sym(domain),
            Expr::Sym(interval),
            _,
            _,
        ] if interval.as_str() == DECLARATION_RANGE => {
            Some((name, sym, domain.as_str(), interval.as_str()))
        }
        _ => None,
    }
}

/// The two end expressions of a `Declare` node in the five-child range shape — children 3
/// and 4, each `open(v)` / `closed(v)`; `None` for any other shape.
pub(crate) fn declare_range_ends(children: &[Expr]) -> Option<(&Expr, &Expr)> {
    match children {
        [_, _, Expr::Sym(word), lower, upper] if word.as_str() == DECLARATION_RANGE => {
            Some((lower, upper))
        }
        _ => None,
    }
}

/// Child indices from the root to a subexpression; empty = the whole expression.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Path(pub Vec<usize>);

/// Small constructors, mainly for tests and the parser.
pub mod build {
    use super::{Decimal, Expr, Head, Name};
    use crate::names::DECLARATION_RANGE;
    use crate::normal::are_matrix_rows;
    use num_bigint::BigInt;

    /// `Int(n)`.
    pub fn int(n: u64) -> Expr {
        Expr::Int(BigInt::from(n))
    }

    /// `Decimal { mantissa, exp10 }`.
    pub fn dec(mantissa: u64, exp10: i32) -> Expr {
        Expr::Decimal(Decimal {
            mantissa: BigInt::from(mantissa),
            exp10,
        })
    }

    /// `Sym(name)`.
    pub fn sym(name: &str) -> Expr {
        Expr::Sym(Name::new(name))
    }

    /// `Node(head, children)`.
    pub fn node(head: Head, children: Vec<Expr>) -> Expr {
        Expr::Node(head, children)
    }

    /// `Add[terms…]`.
    pub fn add(terms: Vec<Expr>) -> Expr {
        node(Head::Add, terms)
    }

    /// `Mul[factors…]`.
    pub fn mul(factors: Vec<Expr>) -> Expr {
        node(Head::Mul, factors)
    }

    /// `Neg(a)`.
    pub fn neg(a: Expr) -> Expr {
        node(Head::Neg, vec![a])
    }

    /// `Div(a, b)`.
    pub fn div(a: Expr, b: Expr) -> Expr {
        node(Head::Div, vec![a, b])
    }

    /// `Pow(a, b)`.
    pub fn pow(a: Expr, b: Expr) -> Expr {
        node(Head::Pow, vec![a, b])
    }

    /// `Factorial(a)`.
    pub fn fact(a: Expr) -> Expr {
        node(Head::Factorial, vec![a])
    }

    /// `Transpose(a)`: ``a` ``.
    pub fn transpose(a: Expr) -> Expr {
        node(Head::Transpose, vec![a])
    }

    /// `Eq(a, b)`.
    pub fn eq(a: Expr, b: Expr) -> Expr {
        node(Head::Eq, vec![a, b])
    }

    /// `Declare[Sym(name), Sym(domain), Sym(interval)]`: `declare("x", "real", "positive")` is
    /// `x :∈ Real (0, ∞)`.
    pub fn declare(name: &str, domain: &str, interval: &str) -> Expr {
        node(
            Head::Declare,
            vec![
                Expr::Sym(Name::new(name)),
                Expr::Sym(Name::new(domain)),
                Expr::Sym(Name::new(interval)),
            ],
        )
    }

    /// `Declare[Sym(name), Sym(domain), Sym(range), lower, upper]`: a declaration over an
    /// interval of other exact bounds, each end `open(v)` / `closed(v)` over the bound `v` —
    /// `declare_range("b", "real", call("open", vec![int(1)]), call("open", vec![sym("inf")]))`
    /// is `b :∈ Real (1, inf)`.
    pub fn declare_range(name: &str, domain: &str, lower: Expr, upper: Expr) -> Expr {
        node(
            Head::Declare,
            vec![
                Expr::Sym(Name::new(name)),
                Expr::Sym(Name::new(domain)),
                Expr::Sym(Name::new(DECLARATION_RANGE)),
                lower,
                upper,
            ],
        )
    }

    /// `Define(a, b)`.
    pub fn define(a: Expr, b: Expr) -> Expr {
        node(Head::Define, vec![a, b])
    }

    /// `Fn(name)[args…]`: a built-in function application.
    pub fn func(name: &str, args: Vec<Expr>) -> Expr {
        node(Head::Fn(Name::new(name)), args)
    }

    /// `Call(name)[args…]`: a user-defined function application.
    pub fn call(name: &str, args: Vec<Expr>) -> Expr {
        node(Head::Call(Name::new(name)), args)
    }

    /// `Vector[items…]`.
    pub fn vector(items: Vec<Expr>) -> Expr {
        node(Head::Vector, items)
    }

    /// The bracket list of `items`, as its text reads back: a `Matrix` when every item is a
    /// non-empty `Vector` of one length and no cell is a relation, else a `Vector`.
    pub fn list(items: Vec<Expr>) -> Expr {
        let head = if are_matrix_rows(&items) {
            Head::Matrix
        } else {
            Head::Vector
        };
        node(head, items)
    }

    /// `Matrix[Vector[row…]…]`.
    pub fn matrix(rows: Vec<Vec<Expr>>) -> Expr {
        node(Head::Matrix, rows.into_iter().map(vector).collect())
    }
}
