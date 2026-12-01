//! `L-CANON-SHAPE`: the canonical document's byte vocabulary.
//!
//! The refinement and injectivity theorems constrain the document's structure.
//! This one constrains its bytes: the document begins with the fixed header,
//! ends with the fixed footer, carries no line feed except the last, and
//! contains only bytes below `0x80` and none of the three ASCII whitespace
//! characters other than that line feed. Together they are what lets an
//! independent tool reproduce the bytes without knowing the encoder.

use vstd::prelude::*;

verus! {

use super::*;

/// A byte the canonical form may hold anywhere except its final line feed.
pub open spec fn is_plain(byte: u8) -> bool {
    byte < 0x80 && byte != b' ' && byte != b'\t' && byte != b'\r' && byte != b'\n'
}

/// Every byte of `bytes` is plain.
pub open spec fn plain(bytes: Seq<u8>) -> bool {
    forall|i: int| 0 <= i < bytes.len() ==> is_plain(bytes[i])
}

/// Plainness is preserved by concatenation.
pub proof fn lemma_plain_concat(left: Seq<u8>, right: Seq<u8>)
    requires plain(left), plain(right),
    ensures plain(left + right),
{
    assert forall|i: int| 0 <= i < (left + right).len()
        implies is_plain((left + right)[i]) by {
        if i < left.len() {
            assert((left + right)[i] == left[i]);
        } else {
            assert((left + right)[i] == right[i - left.len()]);
        }
    }
}

/// Every byte of the six atom names is plain.
pub proof fn lemma_names_plain(atom: Atom)
    ensures plain(atom.name()),
{
    match atom {
        Atom::SameTenant => {
            assert(atom.name() == SAME_TENANT@);
            assert(SAME_TENANT@ == seq![
                b's', b'a', b'm', b'e', b'_', b't', b'e', b'n', b'a', b'n', b't',
            ]);
        },
        Atom::WriteAction => {
            assert(atom.name() == WRITE_ACTION@);
            assert(WRITE_ACTION@ == seq![
                b'w', b'r', b'i', b't', b'e', b'_', b'a', b'c', b't', b'i', b'o', b'n',
            ]);
        },
        Atom::AdminRole => {
            assert(atom.name() == ADMIN_ROLE@);
            assert(ADMIN_ROLE@ == seq![
                b'a', b'd', b'm', b'i', b'n', b'_', b'r', b'o', b'l', b'e',
            ]);
        },
        Atom::OwnsResource => {
            assert(atom.name() == OWNS_RESOURCE@);
            assert(OWNS_RESOURCE@ == seq![
                b'o', b'w', b'n', b's', b'_', b'r', b'e', b's', b'o', b'u', b'r', b'c', b'e',
            ]);
        },
        Atom::Locked => {
            assert(atom.name() == LOCKED@);
            assert(LOCKED@ == seq![b'l', b'o', b'c', b'k', b'e', b'd']);
        },
        Atom::Unlocked => {
            assert(atom.name() == UNLOCKED@);
            assert(UNLOCKED@ == seq![b'u', b'n', b'l', b'o', b'c', b'k', b'e', b'd']);
        },
    }
}

/// One quoted atom is plain.
pub proof fn lemma_quoted_plain(atom: Atom)
    ensures plain(quoted(atom)),
{
    lemma_names_plain(atom);
    assert(QUOTE@ == seq![b'"']);
    assert(quoted(atom) == QUOTE@ + atom.name() + QUOTE@);
    lemma_plain_concat(QUOTE@, atom.name());
    lemma_plain_concat(QUOTE@ + atom.name(), QUOTE@);
}

/// Every body byte is plain, so the document's only line feed is its last.
pub open spec fn shaped(bytes: Seq<u8>) -> bool {
    forall|i: int| 0 <= i < bytes.len() ==>
        bytes[i] < 0x80
            && bytes[i] != b' '
            && bytes[i] != b'\t'
            && bytes[i] != b'\r'
            && (bytes[i] == b'\n' ==> i == bytes.len() - 1)
}

/// A plain sequence is shaped: it has no line feed to place.
pub proof fn lemma_plain_is_shaped(bytes: Seq<u8>)
    requires plain(bytes),
    ensures shaped(bytes),
{
    assert forall|i: int| 0 <= i < bytes.len() implies (
        bytes[i] < 0x80
            && bytes[i] != b' '
            && bytes[i] != b'\t'
            && bytes[i] != b'\r'
            && (bytes[i] == b'\n' ==> i == bytes.len() - 1)
    ) by {
    }
}

/// A plain prefix followed by a shaped suffix is shaped.
pub proof fn lemma_shaped_concat(left: Seq<u8>, right: Seq<u8>)
    requires plain(left), shaped(right),
    ensures shaped(left + right),
{
    assert forall|i: int| 0 <= i < (left + right).len() implies (
        (left + right)[i] < 0x80
            && (left + right)[i] != b' '
            && (left + right)[i] != b'\t'
            && (left + right)[i] != b'\r'
            && ((left + right)[i] == b'\n' ==> i == (left + right).len() - 1)
    ) by {
        if i < left.len() {
            assert((left + right)[i] == left[i]);
        } else {
            assert((left + right)[i] == right[i - left.len()]);
        }
    }
}

/// Every byte of the comma and the brackets is plain.
pub proof fn lemma_punctuation_plain()
    ensures plain(COMMA@), plain(LBRACKET@), plain(RBRACKET@), plain(QUOTE@),
{
    assert(COMMA@ == seq![b',']);
    assert(LBRACKET@ == seq![b'[']);
    assert(RBRACKET@ == seq![b']']);
    assert(QUOTE@ == seq![b'"']);
}

/// Every atom window is plain.
pub proof fn lemma_window_plain(atoms: Seq<Atom>, lo: int, count: int)
    requires
        0 <= lo,
        count >= 0,
        lo + count <= atoms.len(),
    ensures plain(window(atoms, lo, count)),
    decreases count,
{
    if count == 0 {
        assert(window(atoms, lo, 0) == seq![]);
        assert(plain(seq![]));
    } else if count == 1 {
        lemma_quoted_plain(atoms[lo]);
        assert(window(atoms, lo, 1) == quoted(atoms[lo]));
    } else {
        lemma_window_plain(atoms, lo, count - 1);
        lemma_quoted_plain(atoms[lo + count - 1]);
        lemma_punctuation_plain();
        assert(window(atoms, lo, count)
            == window(atoms, lo, count - 1) + COMMA@ + quoted(atoms[lo + count - 1]));
        lemma_plain_concat(window(atoms, lo, count - 1), COMMA@);
        lemma_plain_concat(
            window(atoms, lo, count - 1) + COMMA@,
            quoted(atoms[lo + count - 1]),
        );
    }
}

/// Every rule body is plain.
pub proof fn lemma_body_plain(rule: Rule)
    ensures plain(rule.body()),
{
    reveal(Rule::body);
    reveal(prefix_atoms);
    lemma_rule_body_shape(rule);
    lemma_window_plain(rule.atoms_spec(), 0, rule.atoms_spec().len() as int);
    lemma_punctuation_plain();
    assert(rule.body()
        == LBRACKET@ + (window(rule.atoms_spec(), 0, rule.atoms_spec().len() as int)
            + RBRACKET@));
    lemma_plain_concat(
        window(rule.atoms_spec(), 0, rule.atoms_spec().len() as int),
        RBRACKET@,
    );
    lemma_plain_concat(
        LBRACKET@,
        window(rule.atoms_spec(), 0, rule.atoms_spec().len() as int) + RBRACKET@,
    );
}

/// Every rule list is plain.
pub proof fn lemma_prefix_rules_plain(rules: Seq<Rule>, count: int)
    requires
        0 <= count,
        count <= rules.len(),
    ensures plain(prefix_rules(rules, count)),
    decreases count,
{
    reveal(prefix_rules);
    if count == 0 {
        assert(prefix_rules(rules, 0) == seq![]);
        assert(plain(seq![]));
    } else if count == 1 {
        lemma_body_plain(rules[0]);
        assert(prefix_rules(rules, 1) == rules[0].body());
    } else {
        lemma_prefix_rules_plain(rules, count - 1);
        lemma_body_plain(rules[count - 1]);
        lemma_punctuation_plain();
        assert(prefix_rules(rules, count)
            == prefix_rules(rules, count - 1) + COMMA@ + rules[count - 1].body());
        lemma_plain_concat(prefix_rules(rules, count - 1), COMMA@);
        lemma_plain_concat(
            prefix_rules(rules, count - 1) + COMMA@,
            rules[count - 1].body(),
        );
    }
}

/// The header prefix and the footer suffix.
pub open spec fn has_shape(bytes: Seq<u8>) -> bool {
    begins_with(bytes, header())
        && bytes.subrange(
            bytes.len() as int - footer().len() as int,
            bytes.len() as int,
        ) == footer()
        && shaped(bytes)
}

/// A suffix is what follows its prefix.
pub proof fn lemma_suffix_self(prefix: Seq<u8>, suffix: Seq<u8>)
    ensures (prefix + suffix).subrange(
        prefix.len() as int,
        (prefix + suffix).len() as int,
    ) == suffix,
{
}

/// Every byte of the header is plain.
pub proof fn lemma_header_plain()
    ensures plain(header()),
{
    assert(LBRACE@ == seq![b'{']);
    assert(PROFILE_KEY@ == seq![
        b'"', b'p', b'r', b'o', b'f', b'i', b'l', b'e', b'"', b':',
    ]);
    assert(QUOTE@ == seq![b'"']);
    assert(PROFILE@ == seq![
        b'p', b'o', b'l', b'e', b'a', b'n', b'.', b't', b'e', b'n', b'a',
        b'n', b't', b'-', b'w', b'r', b'i', b't', b'e', b'.', b'v', b'0',
    ]);
    assert(COMMA@ == seq![b',']);
    assert(RULES_KEY@ == seq![
        b'"', b'r', b'u', b'l', b'e', b's', b'"', b':',
    ]);
    assert(LBRACKET@ == seq![b'[']);
    let a = LBRACE@;
    let b = a + PROFILE_KEY@;
    let c = b + QUOTE@;
    let d = c + PROFILE@;
    let e = d + QUOTE@;
    let f = e + COMMA@;
    let g = f + RULES_KEY@;
    lemma_plain_concat(a, PROFILE_KEY@);
    lemma_plain_concat(b, QUOTE@);
    lemma_plain_concat(c, PROFILE@);
    lemma_plain_concat(d, QUOTE@);
    lemma_plain_concat(e, COMMA@);
    lemma_plain_concat(f, RULES_KEY@);
    lemma_plain_concat(g, LBRACKET@);
    assert(header() == g + LBRACKET@);
}

/// Every byte of the footer is shaped: the line feed is its last.
pub proof fn lemma_footer_shaped()
    ensures shaped(footer()),
{
    assert(footer() == seq![b']', b'}', b'\n']);
}

/// `L-CANON-SHAPE`: every canonical document has the fixed shape.
pub proof fn lemma_render_shape(p: Policy)
    ensures has_shape(render(p)),
{
    let rules = p.rules_spec();
    let n = rules.len() as int;
    lemma_header_plain();
    lemma_prefix_rules_plain(rules, n);
    lemma_footer_shaped();
    lemma_plain_concat(header(), prefix_rules(rules, n));
    lemma_shaped_concat(header() + prefix_rules(rules, n), footer());
    assert(render(p) == (header() + prefix_rules(rules, n)) + footer());
    lemma_seq_assoc(header(), prefix_rules(rules, n), footer());
    assert(render(p) == header() + (prefix_rules(rules, n) + footer()));
    lemma_begins_self(render(p), header(), prefix_rules(rules, n) + footer());
    lemma_suffix_self(header() + prefix_rules(rules, n), footer());
    assert(render(p).subrange(
        render(p).len() as int - footer().len() as int,
        render(p).len() as int,
    ) == footer());
}

/// One body is plain, whatever its atom count.
pub proof fn lemma_body_of_plain(atoms: Seq<Atom>)
    ensures plain(body_of(atoms)),
{
    let count = atoms.len() as int;
    lemma_window_plain(atoms, 0, count);
    lemma_window_is_prefix(atoms, count);
    assert(window(atoms, 0, count) == prefix_atoms(atoms, count));
    lemma_punctuation_plain();
    lemma_plain_concat(prefix_atoms(atoms, count), RBRACKET@);
    lemma_plain_concat(LBRACKET@, prefix_atoms(atoms, count) + RBRACKET@);
}

/// Every body window is plain.
pub proof fn lemma_window_bodies_plain(
    bodies: Seq<Seq<Atom>>,
    lo: int,
    count: int,
)
    requires
        0 <= lo,
        count >= 0,
        lo + count <= bodies.len(),
    ensures plain(window_bodies(bodies, lo, count)),
    decreases count,
{
    if count == 0 {
        assert(window_bodies(bodies, lo, 0) == seq![]);
        assert(plain(seq![]));
    } else if count == 1 {
        lemma_body_of_plain(bodies[lo]);
        assert(window_bodies(bodies, lo, 1) == body_of(bodies[lo]));
    } else {
        lemma_window_bodies_plain(bodies, lo, count - 1);
        lemma_body_of_plain(bodies[lo + count - 1]);
        lemma_punctuation_plain();
        assert(window_bodies(bodies, lo, count)
            == window_bodies(bodies, lo, count - 1) + COMMA@
                + body_of(bodies[lo + count - 1]));
        lemma_plain_concat(window_bodies(bodies, lo, count - 1), COMMA@);
        lemma_plain_concat(
            window_bodies(bodies, lo, count - 1) + COMMA@,
            body_of(bodies[lo + count - 1]),
        );
    }
}

/// `L-CANON-SHAPE` over every sequence of atom sequences.
pub proof fn lemma_render_bodies_shape(bodies: Seq<Seq<Atom>>)
    ensures has_shape(render_bodies(bodies)),
{
    let count = bodies.len() as int;
    lemma_header_plain();
    lemma_window_bodies_plain(bodies, 0, count);
    lemma_footer_shaped();
    lemma_plain_concat(header(), window_bodies(bodies, 0, count));
    lemma_shaped_concat(header() + window_bodies(bodies, 0, count), footer());
    assert(render_bodies(bodies)
        == (header() + window_bodies(bodies, 0, count)) + footer());
    lemma_seq_assoc(header(), window_bodies(bodies, 0, count), footer());
    assert(render_bodies(bodies)
        == header() + (window_bodies(bodies, 0, count) + footer()));
    lemma_begins_self(
        render_bodies(bodies),
        header(),
        window_bodies(bodies, 0, count) + footer(),
    );
    lemma_suffix_self(header() + window_bodies(bodies, 0, count), footer());
    assert(render_bodies(bodies).subrange(
        render_bodies(bodies).len() as int - footer().len() as int,
        render_bodies(bodies).len() as int,
    ) == footer());
}

} // verus!
