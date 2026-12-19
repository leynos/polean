//! Exhaustive enumeration of the operand-shape table (`INV-identity`).
//!
//! The universe is built from AST constructors in this file, not from the
//! table under test. Every ordered pair in `U x U` is mapped, and the test
//! names the six expected pairs literally and asserts every other pair maps to
//! `None`.

use super::atoms::atom_for;
use crate::{
    frontend::{
        ast::{Expr, ExprKind},
        span::ByteSpan,
    },
    ir::Atom,
};

/// The seven dotted references the profile mentions, as root and path.
const REF_PATHS: [(&str, &[&str]); 7] = [
    ("input", &["subject", "tenant"]),
    ("input", &["resource", "tenant"]),
    ("input", &["action"]),
    ("input", &["subject", "role"]),
    ("input", &["subject", "id"]),
    ("input", &["resource", "owner"]),
    ("input", &["resource", "locked"]),
];

/// Wrap `kind` in an expression with an empty span.
fn expr(kind: ExprKind) -> Expr { Expr::new(ByteSpan::whole(""), kind) }

/// A variable named `name`.
fn var(name: &str) -> Expr { expr(ExprKind::Var(name.to_owned())) }

/// A dotted reference `root.segments...`.
fn path(root: &str, segments: &[&str]) -> Expr {
    segments.iter().fold(var(root), |refr, segment| {
        expr(ExprKind::RefDot {
            refr: Box::new(refr),
            field: (*segment).to_owned(),
        })
    })
}

/// A reference with the segment at `index` spelled as a bracket index.
fn bracket_at(root: &str, segments: &[&str], index: usize) -> Expr {
    segments
        .iter()
        .enumerate()
        .fold(var(root), |refr, (position, segment)| {
            if position == index {
                expr(ExprKind::RefBrack {
                    refr: Box::new(refr),
                    index: Box::new(string(segment)),
                })
            } else {
                expr(ExprKind::RefDot {
                    refr: Box::new(refr),
                    field: (*segment).to_owned(),
                })
            }
        })
}

/// A quoted string literal.
fn string(value: &str) -> Expr { expr(ExprKind::String(value.to_owned())) }

/// A raw string literal.
fn raw(value: &str) -> Expr { expr(ExprKind::RawString(value.to_owned())) }

/// A boolean literal.
fn boolean(value: bool) -> Expr { expr(ExprKind::Bool(value)) }

/// A number literal.
fn number(value: &str) -> Expr { expr(ExprKind::Number(value.to_owned())) }

/// A null literal.
fn null() -> Expr { expr(ExprKind::Null) }

/// Append `value` when it is not already in `universe`.
fn push_unique(universe: &mut Vec<Expr>, value: Expr) {
    if !universe.contains(&value) {
        universe.push(value);
    }
}

/// The base shapes the profile mentions.
fn base_shapes() -> Vec<Expr> {
    let mut universe = Vec::new();
    for (root, segments) in REF_PATHS {
        push_unique(&mut universe, path(root, segments));
    }
    push_unique(&mut universe, string("write"));
    push_unique(&mut universe, string("admin"));
    push_unique(&mut universe, boolean(true));
    push_unique(&mut universe, boolean(false));
    universe
}

/// The near-miss shapes of each kind.
fn near_misses() -> Vec<Expr> {
    let mut universe = Vec::new();
    for (root, segments) in REF_PATHS {
        for index in 0..segments.len() {
            push_unique(&mut universe, bracket_at(root, segments, index));
        }
        push_unique(&mut universe, path("data", segments));
        let Some((_, parent)) = segments.split_last() else {
            continue;
        };
        push_unique(&mut universe, path(root, parent));
        let mut extended = segments.to_vec();
        extended.push("extra");
        push_unique(&mut universe, path(root, &extended));
    }
    push_unique(&mut universe, raw("write"));
    push_unique(&mut universe, raw("admin"));
    push_unique(&mut universe, string("true"));
    push_unique(&mut universe, string("read"));
    push_unique(&mut universe, string("root"));
    push_unique(&mut universe, number("1"));
    push_unique(&mut universe, null());
    universe
}

/// The whole universe `U`: the base shapes and the near-misses.
fn universe() -> Vec<Expr> {
    let mut universe = base_shapes();
    for value in near_misses() {
        push_unique(&mut universe, value);
    }
    universe
}

/// The six expected pairs, named literally.
fn expected_pairs() -> [(Expr, Expr, Atom); 6] {
    [
        (
            path("input", &["subject", "tenant"]),
            path("input", &["resource", "tenant"]),
            Atom::SameTenant,
        ),
        (
            path("input", &["action"]),
            string("write"),
            Atom::WriteAction,
        ),
        (
            path("input", &["subject", "role"]),
            string("admin"),
            Atom::AdminRole,
        ),
        (
            path("input", &["subject", "id"]),
            path("input", &["resource", "owner"]),
            Atom::OwnsResource,
        ),
        (
            path("input", &["resource", "locked"]),
            boolean(true),
            Atom::Locked,
        ),
        (
            path("input", &["resource", "locked"]),
            boolean(false),
            Atom::Unlocked,
        ),
    ]
}

#[test]
fn exactly_six_pairs_map() {
    let universe = universe();
    let expected = expected_pairs();
    let mut matched = Vec::new();
    for lhs in &universe {
        for rhs in &universe {
            let want = expected
                .iter()
                .find_map(|(left, right, atom)| (left == lhs && right == rhs).then_some(*atom));
            match atom_for(lhs, rhs) {
                Some(actual) => {
                    assert_eq!(Some(actual), want, "only a named pair may map to an atom");
                    matched.push((lhs, rhs, actual));
                }
                None => assert!(want.is_none(), "the named pair {lhs:?} / {rhs:?} must map"),
            }
        }
    }
    assert_eq!(matched.len(), 6, "exactly six ordered pairs map");
    for (left, right, atom) in &expected {
        assert!(
            matched
                .iter()
                .any(|(lhs, rhs, actual)| lhs == &left && rhs == &right && actual == atom),
            "the named pair for {} must map",
            atom.name_str()
        );
        assert!(
            atom_for(right, left).is_none(),
            "the reversed pair for {} must not map",
            atom.name_str()
        );
    }
    for atom in Atom::ALL {
        let count = matched
            .iter()
            .filter(|(_, _, actual)| *actual == atom)
            .count();
        assert_eq!(count, 1, "the map is injective at {}", atom.name_str());
    }
}
