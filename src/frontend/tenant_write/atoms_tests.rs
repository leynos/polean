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

/// A dotted reference path, as its root name and segments.
#[derive(Clone, Copy)]
struct PathSpec<'a> {
    /// The root variable, such as `input`.
    root: &'a str,
    /// The dotted segments that follow the root.
    segments: &'a [&'a str],
}

const INPUT_SUBJECT_TENANT: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["subject", "tenant"],
};
const INPUT_RESOURCE_TENANT: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["resource", "tenant"],
};
const INPUT_ACTION: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["action"],
};
const INPUT_SUBJECT_ROLE: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["subject", "role"],
};
const INPUT_SUBJECT_ID: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["subject", "id"],
};
const INPUT_RESOURCE_OWNER: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["resource", "owner"],
};
const INPUT_RESOURCE_LOCKED: PathSpec<'static> = PathSpec {
    root: "input",
    segments: &["resource", "locked"],
};

/// The seven dotted references the profile mentions, as root and path.
const REF_PATHS: [PathSpec<'static>; 7] = [
    INPUT_SUBJECT_TENANT,
    INPUT_RESOURCE_TENANT,
    INPUT_ACTION,
    INPUT_SUBJECT_ROLE,
    INPUT_SUBJECT_ID,
    INPUT_RESOURCE_OWNER,
    INPUT_RESOURCE_LOCKED,
];

/// Wrap `kind` in an expression with an empty span.
fn expr(kind: ExprKind) -> Expr { Expr::new(ByteSpan::whole(""), kind) }

/// A dotted reference `root.segments...`.
fn path(spec: PathSpec<'_>) -> Expr {
    spec.segments.iter().fold(
        expr(ExprKind::Var(spec.root.to_owned())),
        |refr, segment| {
            expr(ExprKind::RefDot {
                refr: Box::new(refr),
                field: (*segment).to_owned(),
            })
        },
    )
}

/// A reference with the segment at `index` spelled as a bracket index.
fn bracket_at(spec: PathSpec<'_>, index: usize) -> Expr {
    spec.segments.iter().enumerate().fold(
        expr(ExprKind::Var(spec.root.to_owned())),
        |refr, (position, segment)| {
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
        },
    )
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
    for spec in REF_PATHS {
        push_unique(&mut universe, path(spec));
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
    for spec in REF_PATHS {
        for index in 0..spec.segments.len() {
            push_unique(&mut universe, bracket_at(spec, index));
        }
        push_unique(
            &mut universe,
            path(PathSpec {
                root: "data",
                segments: spec.segments,
            }),
        );
        let Some((_, parent)) = spec.segments.split_last() else {
            continue;
        };
        push_unique(
            &mut universe,
            path(PathSpec {
                root: spec.root,
                segments: parent,
            }),
        );
        let mut extended = spec.segments.to_vec();
        extended.push("extra");
        push_unique(
            &mut universe,
            path(PathSpec {
                root: spec.root,
                segments: &extended,
            }),
        );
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
            path(INPUT_SUBJECT_TENANT),
            path(INPUT_RESOURCE_TENANT),
            Atom::SameTenant,
        ),
        (path(INPUT_ACTION), string("write"), Atom::WriteAction),
        (path(INPUT_SUBJECT_ROLE), string("admin"), Atom::AdminRole),
        (
            path(INPUT_SUBJECT_ID),
            path(INPUT_RESOURCE_OWNER),
            Atom::OwnsResource,
        ),
        (path(INPUT_RESOURCE_LOCKED), boolean(true), Atom::Locked),
        (path(INPUT_RESOURCE_LOCKED), boolean(false), Atom::Unlocked),
    ]
}

/// The atom `expected` names for the pair, if any.
fn expected_atom(expected: &[(Expr, Expr, Atom)], lhs: &Expr, rhs: &Expr) -> Option<Atom> {
    expected
        .iter()
        .find_map(|(left, right, atom)| (left == lhs && right == rhs).then_some(*atom))
}

/// Require `atom_for(lhs, rhs)` to agree with `want` and record any match.
fn check_pair<'a>(
    lhs: &'a Expr,
    rhs: &'a Expr,
    want: Option<Atom>,
    matched: &mut Vec<(&'a Expr, &'a Expr, Atom)>,
) {
    match atom_for(lhs, rhs) {
        Some(actual) => {
            assert_eq!(Some(actual), want, "only a named pair may map to an atom");
            matched.push((lhs, rhs, actual));
        }
        None => assert!(want.is_none(), "the named pair {lhs:?} / {rhs:?} must map"),
    }
}

/// Check every ordered pair and collect the matches.
fn matched_pairs<'a>(
    universe: &'a [Expr],
    expected: &[(Expr, Expr, Atom)],
) -> Vec<(&'a Expr, &'a Expr, Atom)> {
    let mut matched = Vec::new();
    for lhs in universe {
        for rhs in universe {
            let want = expected_atom(expected, lhs, rhs);
            check_pair(lhs, rhs, want, &mut matched);
        }
    }
    matched
}

/// Require every literally named pair to map and its reverse not to.
fn assert_named_pairs_map(matched: &[(&Expr, &Expr, Atom)], expected: &[(Expr, Expr, Atom)]) {
    for (left, right, atom) in expected {
        assert!(
            matched
                .iter()
                .any(|(lhs, rhs, actual)| { lhs == &left && rhs == &right && actual == atom }),
            "the named pair for {} must map",
            atom.name_str()
        );
        assert!(
            atom_for(right, left).is_none(),
            "the reversed pair for {} must not map",
            atom.name_str()
        );
    }
}

/// Require each registered atom to match exactly one pair.
fn assert_injective(matched: &[(&Expr, &Expr, Atom)]) {
    for atom in Atom::ALL {
        let count = matched
            .iter()
            .filter(|(_, _, actual)| *actual == atom)
            .count();
        assert_eq!(count, 1, "the map is injective at {}", atom.name_str());
    }
}

#[test]
fn exactly_six_pairs_map() {
    let universe = universe();
    let expected = expected_pairs();
    let matched = matched_pairs(&universe, &expected);
    assert_eq!(matched.len(), 6, "exactly six ordered pairs map");
    assert_named_pairs_map(&matched, &expected);
    assert_injective(&matched);
}
