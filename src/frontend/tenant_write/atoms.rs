//! The operand-shape table: which decoded AST shapes spell each atom.
//!
//! The walk matches decoded shapes rather than rendered text, so an escaped
//! string, a raw string, or a bracketed reference cannot borrow a registered
//! atom's spelling. Each pair is matched in the registered order only; the
//! reversed pair is deliberately not an atom. The table is written here
//! independently of [`super::tokens`], and a contract test compares both with
//! `contracts/profile.json`.

use crate::{
    frontend::ast::{Expr, ExprKind},
    ir::Atom,
};

/// The shape of one comparison operand.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Shape {
    /// A dotted reference rooted at `root` with the given path segments.
    Ref {
        /// The root variable's name.
        root: &'static str,
        /// The path segments after the root, in order.
        path: &'static [&'static str],
    },
    /// A quoted string with exactly this value.
    String(&'static str),
    /// A boolean literal with exactly this value.
    Bool(bool),
}

/// One registered atom and the two operand shapes that spell it, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Entry {
    /// The atom the pair denotes.
    pub(super) atom: Atom,
    /// The left operand's shape.
    pub(super) left: Shape,
    /// The right operand's shape.
    pub(super) right: Shape,
}

/// Every registered atom, in profile order.
pub(super) const TABLE: [Entry; 6] = [
    Entry {
        atom: Atom::SameTenant,
        left: Shape::Ref {
            root: "input",
            path: &["subject", "tenant"],
        },
        right: Shape::Ref {
            root: "input",
            path: &["resource", "tenant"],
        },
    },
    Entry {
        atom: Atom::WriteAction,
        left: Shape::Ref {
            root: "input",
            path: &["action"],
        },
        right: Shape::String("write"),
    },
    Entry {
        atom: Atom::AdminRole,
        left: Shape::Ref {
            root: "input",
            path: &["subject", "role"],
        },
        right: Shape::String("admin"),
    },
    Entry {
        atom: Atom::OwnsResource,
        left: Shape::Ref {
            root: "input",
            path: &["subject", "id"],
        },
        right: Shape::Ref {
            root: "input",
            path: &["resource", "owner"],
        },
    },
    Entry {
        atom: Atom::Locked,
        left: Shape::Ref {
            root: "input",
            path: &["resource", "locked"],
        },
        right: Shape::Bool(true),
    },
    Entry {
        atom: Atom::Unlocked,
        left: Shape::Ref {
            root: "input",
            path: &["resource", "locked"],
        },
        right: Shape::Bool(false),
    },
];

/// The atom a comparison's operands denote, if the ordered pair is registered.
#[must_use]
pub(super) fn atom_for(lhs: &Expr, rhs: &Expr) -> Option<Atom> {
    TABLE.iter().find_map(|entry| {
        (matches_shape(lhs, entry.left) && matches_shape(rhs, entry.right)).then_some(entry.atom)
    })
}

/// Whether `expr` has `shape`.
fn matches_shape(expr: &Expr, shape: Shape) -> bool {
    match shape {
        Shape::Ref { root, path } => matches_ref(expr, root, path),
        Shape::String(value) => matches!(&expr.kind, ExprKind::String(actual) if actual == value),
        Shape::Bool(value) => matches!(&expr.kind, ExprKind::Bool(actual) if *actual == value),
    }
}

/// Whether `expr` is a dotted reference rooted at `root` with `path` segments.
fn matches_ref(expr: &Expr, root: &str, path: &[&str]) -> bool {
    let Some((last, prefix)) = path.split_last() else {
        return is_var(expr, root);
    };
    match &expr.kind {
        ExprKind::RefDot { refr, field } => {
            field.as_str() == *last && matches_ref(refr, root, prefix)
        }
        _ => false,
    }
}

/// Whether `expr` is a variable named `root`.
fn is_var(expr: &Expr, root: &str) -> bool {
    matches!(&expr.kind, ExprKind::Var(actual) if actual == root)
}
