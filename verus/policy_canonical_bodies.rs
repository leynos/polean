//! Injectivity over every sequence of atom sequences.
//!
//! `lemma_render_injective` proves injectivity for policies, whose rules are
//! never empty. The plan's theorem is stated over `Seq<Seq<Atom>>`, which also
//! admits empty bodies, so this file supplies a body-level grammar: a
//! specifier `render_bodies` and a parser that inverts it for *every* body,
//! empty or not. `render` of a policy is the same function applied to its
//! rules' atom sequences, so the policy theorem follows with no hypothesis.

use vstd::prelude::*;

verus! {

use super::*;

/// One body: bracketed atoms, with no minimum.
pub open spec fn body_of(atoms: Seq<Atom>) -> Seq<u8> {
    LBRACKET@ + prefix_atoms(atoms, atoms.len() as int) + RBRACKET@
}

/// The bytes of `bodies`, one body per position.
pub open spec fn window_bodies(bodies: Seq<Seq<Atom>>, lo: int, count: int) -> Seq<u8>
    decreases count,
{
    if count <= 0 {
        seq![]
    } else if count == 1 {
        body_of(bodies[lo])
    } else {
        window_bodies(bodies, lo, count - 1) + COMMA@ + body_of(bodies[lo + count - 1])
    }
}

/// A whole canonical document over `bodies`.
pub open spec fn render_bodies(bodies: Seq<Seq<Atom>>) -> Seq<u8> {
    header() + window_bodies(bodies, 0, bodies.len() as int) + footer()
}

/// One quoted atom, or nothing, at the front of `bytes`.
///
/// Unlike `parse_atoms_free`, an empty run is a success: an empty body is a
/// body the profile forbids but the encoding still distinguishes.
pub open spec fn parse_atoms_any(bytes: Seq<u8>, fuel: nat) -> Option<(Seq<Atom>, Seq<u8>)>
    decreases fuel,
{
    if fuel == 0 {
        None
    } else {
        match parse_quoted(bytes) {
            None => Some((seq![], bytes)),
            Some((atom, rest)) => {
                if rest.len() > 0 && rest[0] == COMMA@[0] {
                    match parse_atoms_any(rest.subrange(1, rest.len() as int), (fuel - 1) as nat) {
                        None => None,
                        Some((atoms, tail)) => Some((seq![atom] + atoms, tail)),
                    }
                } else {
                    Some((seq![atom], rest))
                }
            },
        }
    }
}

/// A bracketed body with any number of atoms.
pub open spec fn parse_body_any(bytes: Seq<u8>, fuel: nat) -> Option<(Seq<Atom>, Seq<u8>)> {
    if !begins_with(bytes, LBRACKET@) {
        None
    } else {
        match parse_atoms_any(after(bytes, LBRACKET@), fuel) {
            None => None,
            Some((atoms, rest)) => if begins_with(rest, RBRACKET@) {
                Some((atoms, after(rest, RBRACKET@)))
            } else {
                None
            },
        }
    }
}

/// A list of bodies, with whatever follows still unconsumed.
pub open spec fn parse_bodies_prefix(
    bytes: Seq<u8>,
    fuel: nat,
) -> Option<(Seq<Seq<Atom>>, Seq<u8>)>
    decreases fuel,
{
    if fuel == 0 {
        None
    } else {
        match parse_body_any(bytes, fuel) {
            None => None,
            Some((atoms, rest)) => {
                if rest.len() > 0 && rest[0] == COMMA@[0] {
                    match parse_bodies_prefix(rest.subrange(1, rest.len() as int), (fuel - 1) as nat) {
                        None => None,
                        Some((bodies, tail)) => Some((seq![atoms] + bodies, tail)),
                    }
                } else {
                    Some((seq![atoms], rest))
                }
            },
        }
    }
}

/// A whole document, read back to its bodies.
pub open spec fn parse_render_bodies(bytes: Seq<u8>, fuel: nat) -> Option<Seq<Seq<Atom>>> {
    if !begins_with(bytes, header()) {
        None
    } else {
        let body = after(bytes, header());
        if body == footer() {
            Some(seq![])
        } else {
            match parse_bodies_prefix(body, fuel) {
                None => None,
                Some((bodies, rest)) => if rest == footer() { Some(bodies) } else { None },
            }
        }
    }
}

/// A closing bracket begins no quoted atom.
pub proof fn lemma_bracket_is_no_quote(rest: Seq<u8>)
    ensures parse_quoted(RBRACKET@ + rest) is None,
{
    assert(RBRACKET@[0] == b']');
    assert(QUOTE@[0] == b'"');
    assert forall|atom: Atom| !begins_with(RBRACKET@ + rest, quoted(atom)) by {
        assert(quoted(atom) == QUOTE@ + atom.name() + QUOTE@);
        assert(quoted(atom)[0] == b'"');
        assert((RBRACKET@ + rest)[0] == b']');
    }
}

/// The any-atom parser inverts a window plus a tail that cannot continue it.
#[verifier::rlimit(300)]
pub proof fn lemma_parse_atoms_any_self(
    atoms: Seq<Atom>,
    lo: int,
    count: int,
    fuel: nat,
    rest: Seq<u8>,
)
    requires
        0 <= lo,
        count >= 0,
        lo + count <= atoms.len(),
        fuel >= count + 1,
        parse_quoted(rest) is None,
        rest.len() == 0 || rest[0] != COMMA@[0],
    ensures
        parse_atoms_any(window(atoms, lo, count) + rest, fuel)
            == Some((atoms.subrange(lo, lo + count), rest)),
    decreases count,
{
    if count == 0 {
        assert(window(atoms, lo, 0) == seq![]);
        assert(atoms.subrange(lo, lo) == seq![]);
        assert(parse_atoms_any(rest, fuel) == Some((seq![], rest)));
    } else if count == 1 {
        lemma_parse_quoted_self(atoms[lo], rest);
        assert(window(atoms, lo, 1) == quoted(atoms[lo]));
        assert(parse_atoms_any(quoted(atoms[lo]) + rest, fuel)
            == Some((seq![atoms[lo]], rest)));
        assert(atoms.subrange(lo, lo + 1) == seq![atoms[lo]]);
    } else {
        lemma_window_front(atoms, lo, count);
        lemma_parse_quoted_self(atoms[lo], COMMA@ + window(atoms, lo + 1, count - 1) + rest);
        lemma_seq_assoc(COMMA@, window(atoms, lo + 1, count - 1), rest);
        lemma_seq_assoc(quoted(atoms[lo]) + COMMA@, window(atoms, lo + 1, count - 1), rest);
        assert(window(atoms, lo, count) + rest
            == quoted(atoms[lo]) + (COMMA@ + (window(atoms, lo + 1, count - 1) + rest)));
        assert(COMMA@ + window(atoms, lo + 1, count - 1) + rest
            == COMMA@ + (window(atoms, lo + 1, count - 1) + rest));
        lemma_after_self(COMMA@, window(atoms, lo + 1, count - 1) + rest);
        assert((COMMA@ + (window(atoms, lo + 1, count - 1) + rest)).subrange(
            1,
            (COMMA@ + (window(atoms, lo + 1, count - 1) + rest)).len() as int,
        ) == window(atoms, lo + 1, count - 1) + rest);
        lemma_parse_atoms_any_self(atoms, lo + 1, count - 1, (fuel - 1) as nat, rest);
        assert(parse_atoms_any(window(atoms, lo, count) + rest, fuel)
            == Some((seq![atoms[lo]] + atoms.subrange(lo + 1, lo + count), rest)));
        lemma_subrange_push(atoms, lo, count);
    }
}

/// The any-body parser inverts a bracketed body.
pub proof fn lemma_parse_body_any_self(atoms: Seq<Atom>, rest: Seq<u8>, fuel: nat)
    requires fuel >= atoms.len() + 1,
    ensures
        parse_body_any(
            LBRACKET@ + (window(atoms, 0, atoms.len() as int) + (RBRACKET@ + rest)),
            fuel,
        ) == Some((atoms, rest)),
{
    let tail = RBRACKET@ + rest;
    let inside = window(atoms, 0, atoms.len() as int) + tail;
    let bytes = LBRACKET@ + inside;
    lemma_begins_self(bytes, LBRACKET@, inside);
    lemma_after_self(LBRACKET@, inside);
    assert(after(bytes, LBRACKET@) == inside);
    lemma_bracket_is_no_quote(rest);
    assert(inside == window(atoms, 0, atoms.len() as int) + tail);
    lemma_parse_atoms_any_self(atoms, 0, atoms.len() as int, fuel, tail);
    assert(atoms.subrange(0, atoms.len() as int) == atoms);
    lemma_begins_self(tail, RBRACKET@, rest);
    lemma_after_self(RBRACKET@, rest);
    assert(after(tail, RBRACKET@) == rest);
}

/// The body window's front decomposition.
pub proof fn lemma_window_bodies_front(
    bodies: Seq<Seq<Atom>>,
    lo: int,
    count: int,
)
    requires count >= 2,
    ensures
        window_bodies(bodies, lo, count)
            == body_of(bodies[lo]) + COMMA@ + window_bodies(bodies, lo + 1, count - 1),
    decreases count,
{
    if count == 2 {
        assert(window_bodies(bodies, lo, 2)
            == window_bodies(bodies, lo, 1) + COMMA@ + body_of(bodies[lo + 1]));
        assert(window_bodies(bodies, lo, 1) == body_of(bodies[lo]));
    } else {
        lemma_window_bodies_front(bodies, lo, count - 1);
        assert(window_bodies(bodies, lo, count)
            == window_bodies(bodies, lo, count - 1) + COMMA@ + body_of(bodies[lo + count - 1]));
        assert(window_bodies(bodies, lo + 1, count - 1)
            == window_bodies(bodies, lo + 1, count - 2) + COMMA@ + body_of(bodies[lo + count - 1]));
        lemma_seq_assoc(
            body_of(bodies[lo]) + COMMA@,
            window_bodies(bodies, lo + 1, count - 2),
            COMMA@ + body_of(bodies[lo + count - 1]),
        );
    }
}

/// The any-body parser inverts a body window plus an unconsumed tail.
#[verifier::rlimit(400)]
pub proof fn lemma_parse_bodies_prefix_self(
    bodies: Seq<Seq<Atom>>,
    lo: int,
    count: int,
    fuel: nat,
    rest: Seq<u8>,
)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= bodies.len(),
        forall|j: int| lo <= j < lo + count
            ==> bodies[j].len() + 1 + (j - lo) <= fuel,
        rest.len() == 0 || rest[0] != COMMA@[0],
    ensures
        parse_bodies_prefix(window_bodies(bodies, lo, count) + rest, fuel)
            == Some((bodies.subrange(lo, lo + count), rest)),
    decreases count,
{
    if count == 1 {
        assert(bodies[lo].len() + 1 + (lo - lo) <= fuel);
        lemma_parse_body_any_self(bodies[lo], rest, fuel);
        lemma_window_is_prefix(bodies[lo], bodies[lo].len() as int);
        assert(prefix_atoms(bodies[lo], bodies[lo].len() as int)
            == window(bodies[lo], 0, bodies[lo].len() as int));
        lemma_seq_assoc(
            LBRACKET@,
            window(bodies[lo], 0, bodies[lo].len() as int),
            RBRACKET@,
        );
        assert(body_of(bodies[lo])
            == LBRACKET@ + (window(bodies[lo], 0, bodies[lo].len() as int)
                + RBRACKET@));
        assert(window_bodies(bodies, lo, 1) + rest
            == LBRACKET@ + (window(bodies[lo], 0, bodies[lo].len() as int)
                + (RBRACKET@ + rest)));
        assert(bodies.subrange(lo, lo + 1) == seq![bodies[lo]]);
    } else {
        let tail = COMMA@ + window_bodies(bodies, lo + 1, count - 1);
        assert(bodies[lo].len() + 1 + (lo - lo) <= fuel);
        lemma_parse_body_any_self(bodies[lo], tail + rest, fuel);
        lemma_window_bodies_front(bodies, lo, count);
        lemma_window_is_prefix(bodies[lo], bodies[lo].len() as int);
        assert(prefix_atoms(bodies[lo], bodies[lo].len() as int)
            == window(bodies[lo], 0, bodies[lo].len() as int));
        lemma_seq_assoc(
            LBRACKET@,
            window(bodies[lo], 0, bodies[lo].len() as int),
            RBRACKET@,
        );
        assert(body_of(bodies[lo])
            == LBRACKET@ + (window(bodies[lo], 0, bodies[lo].len() as int)
                + RBRACKET@));
        assert(window_bodies(bodies, lo, count)
            == body_of(bodies[lo]) + tail);
        assert(window_bodies(bodies, lo, count) + rest
            == LBRACKET@ + (window(bodies[lo], 0, bodies[lo].len() as int)
                + (RBRACKET@ + (tail + rest))));
        assert(parse_body_any(window_bodies(bodies, lo, count) + rest, fuel)
            == Some((bodies[lo], tail + rest)));
        assert(tail.len() > 0);
        assert(tail[0] == COMMA@[0]);
        lemma_seq_assoc(COMMA@, window_bodies(bodies, lo + 1, count - 1), rest);
        assert((tail + rest).subrange(1, (tail + rest).len() as int)
            == window_bodies(bodies, lo + 1, count - 1) + rest);
        lemma_parse_bodies_prefix_self(bodies, lo + 1, count - 1, (fuel - 1) as nat, rest);
        lemma_subrange_push(bodies, lo, count);
    }
}

/// A body window begins with the opening bracket of its first body.
pub proof fn lemma_window_bodies_starts_with_bracket(
    bodies: Seq<Seq<Atom>>,
    lo: int,
    count: int,
)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= bodies.len(),
    ensures window_bodies(bodies, lo, count)[0] == LBRACKET@[0],
    decreases count,
{
    assert(LBRACKET@[0] == b'[');
    assert(body_of(bodies[lo])[0] == LBRACKET@[0]);
    if count == 1 {
        assert(window_bodies(bodies, lo, 1) == body_of(bodies[lo]));
    } else {
        lemma_window_bodies_front(bodies, lo, count);
        assert(window_bodies(bodies, lo, count)
            == body_of(bodies[lo]) + (COMMA@ + window_bodies(bodies, lo + 1, count - 1)));
        lemma_seq_assoc(
            body_of(bodies[lo]),
            COMMA@,
            window_bodies(bodies, lo + 1, count - 1),
        );
    }
}

/// The document parser inverts `render_bodies`.
pub proof fn lemma_parse_render_bodies_self(bodies: Seq<Seq<Atom>>, fuel: nat)
    requires
        forall|j: int| 0 <= j < bodies.len() ==> bodies[j].len() + 1 + j <= fuel,
    ensures parse_render_bodies(render_bodies(bodies), fuel) == Some(bodies),
{
    let n = bodies.len() as int;
    let wr = window_bodies(bodies, 0, n);
    lemma_seq_assoc(header(), wr, footer());
    assert(render_bodies(bodies) == header() + (wr + footer()));
    lemma_begins_self(render_bodies(bodies), header(), wr + footer());
    lemma_after_self(header(), wr + footer());
    assert(after(render_bodies(bodies), header()) == wr + footer());
    if n == 0 {
        assert(wr == seq![]);
        assert(wr + footer() == footer());
        assert(parse_render_bodies(render_bodies(bodies), fuel) == Some(seq![]));
    } else {
        lemma_parse_bodies_prefix_self(bodies, 0, n, fuel, footer());
        assert(parse_bodies_prefix(wr + footer(), fuel) == Some((bodies, footer())));
        lemma_window_bodies_starts_with_bracket(bodies, 0, n);
        assert(wr[0] == LBRACKET@[0]);
        assert(footer()[0] == RBRACKET@[0]);
        assert(LBRACKET@[0] != RBRACKET@[0]);
        assert((wr + footer())[0] == wr[0]);
        assert(wr + footer() != footer());
    }
}

/// Equal canonical bytes carry equal body sequences.
pub proof fn lemma_render_bodies_injective(
    left: Seq<Seq<Atom>>,
    right: Seq<Seq<Atom>>,
    fuel: nat,
)
    requires
        render_bodies(left) == render_bodies(right),
        forall|j: int| 0 <= j < left.len() ==> left[j].len() + 1 + j <= fuel,
        forall|j: int| 0 <= j < right.len() ==> right[j].len() + 1 + j <= fuel,
    ensures left == right,
{
    lemma_parse_render_bodies_self(left, fuel);
    lemma_parse_render_bodies_self(right, fuel);
    assert(parse_render_bodies(render_bodies(left), fuel)
        == parse_render_bodies(render_bodies(right), fuel));
}

/// A rule's body is `body_of` its atoms.
pub proof fn lemma_body_of_rule(rule: Rule)
    ensures body_of(rule.atoms_spec()) == rule.body(),
{
    reveal(Rule::body);
}

/// The body window over a policy's rules is the kernel's rule prefix.
pub proof fn lemma_window_bodies_is_prefix_rules(rules: Seq<Rule>, count: int)
    requires
        0 <= count <= rules.len(),
    ensures
        window_bodies(rules.map(|_index: int, rule: Rule| rule.atoms_spec()), 0, count)
            == prefix_rules(rules, count),
    decreases count,
{
    reveal(prefix_rules);
    if count == 0 {
        assert(window_bodies(rules.map(|_index: int, rule: Rule| rule.atoms_spec()), 0, 0) == seq![]);
        assert(prefix_rules(rules, 0) == seq![]);
    } else if count == 1 {
        lemma_body_of_rule(rules[0]);
        assert(window_bodies(rules.map(|_index: int, rule: Rule| rule.atoms_spec()), 0, 1)
            == body_of(rules[0].atoms_spec()));
        assert(prefix_rules(rules, 1) == rules[0].body());
    } else {
        lemma_window_bodies_is_prefix_rules(rules, count - 1);
        lemma_body_of_rule(rules[count - 1]);
        assert(window_bodies(rules.map(|_index: int, rule: Rule| rule.atoms_spec()), 0, count)
            == window_bodies(rules.map(|_index: int, rule: Rule| rule.atoms_spec()), 0, count - 1)
                + COMMA@
                + body_of(rules[count - 1].atoms_spec()));
        assert(prefix_rules(rules, count)
            == prefix_rules(rules, count - 1) + COMMA@ + rules[count - 1].body());
    }
}

/// `render` of a policy is `render_bodies` of its rules' atoms.
pub proof fn lemma_render_is_render_bodies(p: Policy)
    ensures
        render(p) == render_bodies(
            p.rules_spec().map(|_index: int, rule: Rule| rule.atoms_spec()),
        ),
{
    reveal(render);
    let rules = p.rules_spec();
    lemma_window_bodies_is_prefix_rules(rules, rules.len() as int);
    assert(render(p) == header() + prefix_rules(rules, rules.len() as int) + footer());
}

} // verus!
