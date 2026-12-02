//! The injectivity proof for the canonical policy encoding.
//!
//! `render` is injective: distinct policies have distinct canonical bytes. A
//! digest of those bytes therefore names at most one policy, assuming the hash
//! itself does not collide; collision-freedom is a property of the hash, which
//! this proof does not establish. The route is a specification-level parser
//! that is a left inverse of `render`, so `render(p) = render(p')` gives
//! `p = p'` by applying the parser to both sides and reading off the rule
//! sequences.
//!
//! # Shape of the argument
//!
//! The atom names begin with six distinct letters — `s`, `w`, `a`, `o`, `l`, and
//! `u` — so for atoms `a != b`, the quoted forms differ at their second byte.
//! [`lemma_quoted_prefix_free`] states that, and it is what lets the parser
//! consume exactly one atom and hand back what follows. The body parser feeds
//! the rule parser the same way, because a body begins with an opening bracket
//! and the list's terminator is a closing bracket; the brackets are what keep
//! `[[a],[b]]` and `[[a,b]]` apart.
//!
//! # What this establishes
//!
//! Only that `render` is injective over `Policy` values. It says nothing about
//! Rego, admission, or a runtime.
//!
//! Everything here is ghost code, erased by `verus!` from the shipped library.

use vstd::prelude::*;

verus! {

use super::*;

/// `bytes` begins with `token`.
pub proof fn lemma_begins_self(bytes: Seq<u8>, token: Seq<u8>, rest: Seq<u8>)
    requires bytes == token + rest,
    ensures begins_with(bytes, token),
{
    assert(bytes.len() == token.len() + rest.len());
    assert(bytes.subrange(0, token.len() as int) == token);
}

/// The remainder after a token the sequence begins with.
pub proof fn lemma_after_self(token: Seq<u8>, rest: Seq<u8>)
    ensures after(token + rest, token) == rest,
{
    assert(token.len() <= (token + rest).len());
}

/// A sequence that begins with `token` does not begin with a token whose first
/// differing position falls inside both.
pub proof fn lemma_not_begins_of_differing(
    bytes: Seq<u8>,
    token: Seq<u8>,
    other: Seq<u8>,
    index: int,
)
    requires
        0 <= index < token.len(),
        index < other.len(),
        bytes.len() >= token.len(),
        token[index] != other[index],
        bytes.subrange(0, token.len() as int) == token,
    ensures !begins_with(bytes, other),
{
    if begins_with(bytes, other) {
        assert(bytes.subrange(0, other.len() as int) == other);
        assert(bytes[index] == token[index]);
        assert(bytes[index] == other[index]);
    }
}

/// The six names have six distinct first letters, so two different atoms never
/// have quoted forms where one begins at the other's start.
///
/// This is the property the parser relies on: a comma or a closing bracket
/// cannot begin a quoted name, and no quoted name begins another. The proof is
/// by cases on the two atoms, since the enum is closed and has six values.
pub proof fn lemma_quoted_prefix_free(a: Atom, b: Atom)
    requires a != b,
    ensures
        !(quoted(a).len() <= quoted(b).len()
            && quoted(b).subrange(0, quoted(a).len() as int) == quoted(a)),
        quoted(a) != quoted(b),
{
    // Each atom's second byte is its name's first letter, because the quote
    // occupies index 0 of the quoted form. Six distinct letters make every
    // pair distinguishable there, so no two quoted forms can begin alike. The
    // match is exhaustive over the closed enum, which is why the six atoms are
    // not `#[non_exhaustive]`: a seventh atom must break this proof.
    match a {
        Atom::SameTenant => match b {
            Atom::SameTenant => {},
            Atom::WriteAction => {
                assert(quoted(a)[1] == b's');
                assert(quoted(b)[1] == b'w');
            },
            Atom::AdminRole => {
                assert(quoted(a)[1] == b's');
                assert(quoted(b)[1] == b'a');
            },
            Atom::OwnsResource => {
                assert(quoted(a)[1] == b's');
                assert(quoted(b)[1] == b'o');
            },
            Atom::Locked => {
                assert(quoted(a)[1] == b's');
                assert(quoted(b)[1] == b'l');
            },
            Atom::Unlocked => {
                assert(quoted(a)[1] == b's');
                assert(quoted(b)[1] == b'u');
            },
        },
        Atom::WriteAction => match b {
            Atom::SameTenant => {
                assert(quoted(a)[1] == b'w');
                assert(quoted(b)[1] == b's');
            },
            Atom::WriteAction => {},
            Atom::AdminRole => {
                assert(quoted(a)[1] == b'w');
                assert(quoted(b)[1] == b'a');
            },
            Atom::OwnsResource => {
                assert(quoted(a)[1] == b'w');
                assert(quoted(b)[1] == b'o');
            },
            Atom::Locked => {
                assert(quoted(a)[1] == b'w');
                assert(quoted(b)[1] == b'l');
            },
            Atom::Unlocked => {
                assert(quoted(a)[1] == b'w');
                assert(quoted(b)[1] == b'u');
            },
        },
        Atom::AdminRole => match b {
            Atom::SameTenant => {
                assert(quoted(a)[1] == b'a');
                assert(quoted(b)[1] == b's');
            },
            Atom::WriteAction => {
                assert(quoted(a)[1] == b'a');
                assert(quoted(b)[1] == b'w');
            },
            Atom::AdminRole => {},
            Atom::OwnsResource => {
                assert(quoted(a)[1] == b'a');
                assert(quoted(b)[1] == b'o');
            },
            Atom::Locked => {
                assert(quoted(a)[1] == b'a');
                assert(quoted(b)[1] == b'l');
            },
            Atom::Unlocked => {
                assert(quoted(a)[1] == b'a');
                assert(quoted(b)[1] == b'u');
            },
        },
        Atom::OwnsResource => match b {
            Atom::SameTenant => {
                assert(quoted(a)[1] == b'o');
                assert(quoted(b)[1] == b's');
            },
            Atom::WriteAction => {
                assert(quoted(a)[1] == b'o');
                assert(quoted(b)[1] == b'w');
            },
            Atom::AdminRole => {
                assert(quoted(a)[1] == b'o');
                assert(quoted(b)[1] == b'a');
            },
            Atom::OwnsResource => {},
            Atom::Locked => {
                assert(quoted(a)[1] == b'o');
                assert(quoted(b)[1] == b'l');
            },
            Atom::Unlocked => {
                assert(quoted(a)[1] == b'o');
                assert(quoted(b)[1] == b'u');
            },
        },
        Atom::Locked => match b {
            Atom::SameTenant => {
                assert(quoted(a)[1] == b'l');
                assert(quoted(b)[1] == b's');
            },
            Atom::WriteAction => {
                assert(quoted(a)[1] == b'l');
                assert(quoted(b)[1] == b'w');
            },
            Atom::AdminRole => {
                assert(quoted(a)[1] == b'l');
                assert(quoted(b)[1] == b'a');
            },
            Atom::OwnsResource => {
                assert(quoted(a)[1] == b'l');
                assert(quoted(b)[1] == b'o');
            },
            Atom::Locked => {},
            Atom::Unlocked => {
                assert(quoted(a)[1] == b'l');
                assert(quoted(b)[1] == b'u');
            },
        },
        Atom::Unlocked => match b {
            Atom::SameTenant => {
                assert(quoted(a)[1] == b'u');
                assert(quoted(b)[1] == b's');
            },
            Atom::WriteAction => {
                assert(quoted(a)[1] == b'u');
                assert(quoted(b)[1] == b'w');
            },
            Atom::AdminRole => {
                assert(quoted(a)[1] == b'u');
                assert(quoted(b)[1] == b'a');
            },
            Atom::OwnsResource => {
                assert(quoted(a)[1] == b'u');
                assert(quoted(b)[1] == b'o');
            },
            Atom::Locked => {
                assert(quoted(a)[1] == b'u');
                assert(quoted(b)[1] == b'l');
            },
            Atom::Unlocked => {},
        },
    }
}

/// `parse_quoted` reads `quoted(atom)` from the front of `quoted(atom) + rest`.
///
/// The two claims are that the right alternative is taken, which needs
/// prefix-freeness, and that what follows is exactly `rest`.
pub proof fn lemma_parse_quoted_self(atom: Atom, rest: Seq<u8>)
    ensures parse_quoted(quoted(atom) + rest) == Some((atom, rest)),
{
    lemma_begins_self(quoted(atom) + rest, quoted(atom), rest);

    // No earlier alternative can match: each names a different atom, and
    // prefix-freeness rules it out.
    match atom {
        Atom::SameTenant => {},
        Atom::WriteAction => {
            lemma_not_begins_for(quoted(Atom::WriteAction) + rest, Atom::WriteAction, rest, Atom::SameTenant);
        },
        Atom::AdminRole => {
            lemma_not_begins_for(quoted(Atom::AdminRole) + rest, Atom::AdminRole, rest, Atom::SameTenant);
            lemma_not_begins_for(quoted(Atom::AdminRole) + rest, Atom::AdminRole, rest, Atom::WriteAction);
        },
        Atom::OwnsResource => {
            lemma_not_begins_for(quoted(Atom::OwnsResource) + rest, Atom::OwnsResource, rest, Atom::SameTenant);
            lemma_not_begins_for(quoted(Atom::OwnsResource) + rest, Atom::OwnsResource, rest, Atom::WriteAction);
            lemma_not_begins_for(quoted(Atom::OwnsResource) + rest, Atom::OwnsResource, rest, Atom::AdminRole);
        },
        Atom::Locked => {
            lemma_not_begins_for(quoted(Atom::Locked) + rest, Atom::Locked, rest, Atom::SameTenant);
            lemma_not_begins_for(quoted(Atom::Locked) + rest, Atom::Locked, rest, Atom::WriteAction);
            lemma_not_begins_for(quoted(Atom::Locked) + rest, Atom::Locked, rest, Atom::AdminRole);
            lemma_not_begins_for(quoted(Atom::Locked) + rest, Atom::Locked, rest, Atom::OwnsResource);
        },
        Atom::Unlocked => {
            lemma_not_begins_for(quoted(Atom::Unlocked) + rest, Atom::Unlocked, rest, Atom::SameTenant);
            lemma_not_begins_for(quoted(Atom::Unlocked) + rest, Atom::Unlocked, rest, Atom::WriteAction);
            lemma_not_begins_for(quoted(Atom::Unlocked) + rest, Atom::Unlocked, rest, Atom::AdminRole);
            lemma_not_begins_for(quoted(Atom::Unlocked) + rest, Atom::Unlocked, rest, Atom::OwnsResource);
            lemma_not_begins_for(quoted(Atom::Unlocked) + rest, Atom::Unlocked, rest, Atom::Locked);
        },
    }

    lemma_after_self(quoted(atom), rest);
}

/// `bytes` does not begin with `other`, when `bytes` begins with a different
/// quoted atom.
///
/// This is the "wrong alternative" case: the parser tries the atoms in a fixed
/// order, and each earlier atom must be ruled out. The two quoted forms differ
/// at index 1, and both are long enough to reach it, so `bytes` cannot begin
/// both.
pub proof fn lemma_not_begins_for(bytes: Seq<u8>, atom: Atom, rest: Seq<u8>, other: Atom)
    requires
        atom != other,
        bytes == quoted(atom) + rest,
    ensures !begins_with(bytes, quoted(other)),
{
    lemma_quoted_prefix_free(atom, other);
    // The quoted forms differ at index 1, and index 1 is inside both.
    assert(quoted(atom)[1] != quoted(other)[1]);
    assert(quoted(atom).len() > 1);
    assert(quoted(other).len() > 1);
    assert(bytes.subrange(0, quoted(atom).len() as int) == quoted(atom));
    lemma_not_begins_of_differing(
        bytes,
        quoted(atom),
        quoted(other),
        1,
    );
}


/// `prefix_atoms` over a window `[lo, lo + count)`, in back-peeling form.
///
/// This is `prefix_atoms(atoms.subrange(lo, lo + count), count)` with the
/// subrange written out. Naming the window explicitly lets the induction use
/// index arithmetic instead of nested subranges, which the solver does not
/// rewrite reliably.
pub open spec fn window(atoms: Seq<Atom>, lo: int, count: int) -> Seq<u8>
    decreases count,
{
    if count <= 0 {
        seq![]
    } else if count == 1 {
        quoted(atoms[lo])
    } else {
        window(atoms, lo, count - 1) + COMMA@ + quoted(atoms[lo + count - 1])
    }
}

/// The window agrees with `prefix_atoms`.
pub proof fn lemma_window_is_prefix(atoms: Seq<Atom>, count: int)
    requires count >= 0, count <= atoms.len(),
    ensures window(atoms, 0, count) == prefix_atoms(atoms, count),
    decreases count,
{
    if count >= 2 {
        lemma_window_is_prefix(atoms, count - 1);
    }
}

/// The window's own back step.
pub proof fn lemma_window_step(atoms: Seq<Atom>, lo: int, count: int)
    requires count >= 2,
    ensures window(atoms, lo, count) == window(atoms, lo, count - 1) + COMMA@
        + quoted(atoms[lo + count - 1]),
    decreases count,
{
}

/// The front decomposition: the first atom, then the window from the next.
///
/// This is the bridging lemma between the back-peeling window the encoder
/// builds and the front-reading parser. The statement is guarded on
/// `count >= 2` so the recursive call's postcondition applies directly.
pub proof fn lemma_window_front(atoms: Seq<Atom>, lo: int, count: int)
    requires count >= 2,
    ensures window(atoms, lo, count) == quoted(atoms[lo]) + COMMA@
        + window(atoms, lo + 1, count - 1),
    decreases count,
{
    if count == 2 {
        lemma_window_step(atoms, lo, 2);
    } else {
        lemma_window_front(atoms, lo, count - 1);
        lemma_window_step(atoms, lo, count);
        lemma_window_step(atoms, lo + 1, count - 1);
    }
}


/// Sequence concatenation associates.
///
/// The encoder appends at the back, so its byte forms are associated one way;
/// a parser rebuilding them associates the other. Naming the identity keeps
/// each proof step visible instead of relying on the solver to find it.
pub proof fn lemma_seq_assoc<A>(a: Seq<A>, b: Seq<A>, c: Seq<A>)
    ensures (a + b) + c == a + (b + c),
{
}

/// One atom's subrange decomposition: a prefix of `count + 1` atoms at `lo` is
/// the atom at `lo` followed by the rest.
///
/// `parse_atoms` rebuilds the atom sequence one element at a time, so this is
/// the identity that connects what it builds to the subrange the decoder
/// promises.
pub proof fn lemma_subrange_push<A>(atoms: Seq<A>, lo: int, count: int)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= atoms.len(),
    ensures
        seq![atoms[lo]] + atoms.subrange(lo + 1, lo + count) == atoms.subrange(lo, lo + count),
{
    let left = seq![atoms[lo]] + atoms.subrange(lo + 1, lo + count);
    let right = atoms.subrange(lo, lo + count);
    assert(left.len() == count);
    assert(right.len() == count);
    assert forall|i: int| 0 <= i < count implies left[i] == right[i] by {
        if i == 0 {
            assert(left[0] == atoms[lo]);
            assert(right[0] == atoms[lo]);
        } else {
            assert(left[i] == atoms.subrange(lo + 1, lo + count)[i - 1]);
            assert(atoms.subrange(lo + 1, lo + count)[i - 1] == atoms[lo + i]);
            assert(right[i] == atoms[lo + i]);
        }
    }
    assert(left =~= right);
}

/// `parse_atoms` inverts the front-form window over `count` atoms.
///
/// This is the induction that turns the parser into a left inverse at the list
/// level: reading `window(atoms, lo, count)` with a count of `count` returns
/// exactly those atoms and the suffix after them.
pub proof fn lemma_parse_atoms_self(atoms: Seq<Atom>, lo: int, count: int, rest: Seq<u8>)
    requires
        count >= 0,
        0 <= lo,
        lo + count <= atoms.len(),
    ensures
        parse_atoms(window(atoms, lo, count) + rest, count)
            == Some((atoms.subrange(lo, lo + count), rest)),
    decreases count,
{
    if count == 0 {
        assert(atoms.subrange(lo, lo) == seq![]);
    } else if count == 1 {
        lemma_parse_quoted_self(atoms[lo], rest);
        lemma_subrange_push(atoms, lo, 1);
    } else {
        lemma_window_front(atoms, lo, count);
        // `window(count)` is the first quoted atom, a comma, and the rest of
        // the window. Parsing therefore consumes exactly one atom.
        assert(window(atoms, lo, count)
            == quoted(atoms[lo]) + COMMA@ + window(atoms, lo + 1, count - 1));
        lemma_seq_assoc(
            quoted(atoms[lo]),
            COMMA@ + window(atoms, lo + 1, count - 1),
            rest,
        );
        assert(window(atoms, lo, count) + rest
            == quoted(atoms[lo]) + (COMMA@ + window(atoms, lo + 1, count - 1) + rest));
        lemma_parse_quoted_self(atoms[lo], COMMA@ + window(atoms, lo + 1, count - 1) + rest);
        assert(parse_quoted(window(atoms, lo, count) + rest)
            == Some((atoms[lo], COMMA@ + window(atoms, lo + 1, count - 1) + rest)));
        // The byte after the atom is the comma, so the loop continues.
        let tail = COMMA@ + window(atoms, lo + 1, count - 1) + rest;
        assert(tail.len() > 0);
        assert(tail[0] == COMMA@[0]);
        assert(tail.subrange(1, tail.len() as int)
            == window(atoms, lo + 1, count - 1) + rest);
        lemma_parse_atoms_self(atoms, lo + 1, count - 1, rest);
        lemma_subrange_push(atoms, lo, count);
    }
}


/// A bracketed body followed by a suffix parses back to its atoms.
///
/// This is [`Rule::body`]'s shape with the window written out: an opening
/// bracket, the atoms, a closing bracket. The parser strips the first and last
/// and hands the rest back unchanged. The grouping is explicit because the
/// parser's `after` is defined by prefix length, so the proof must present the
/// bytes in the same association the parser peels them from.
pub proof fn lemma_parse_body_self(atoms: Seq<Atom>, rest: Seq<u8>)
    requires atoms.len() >= 1,
    ensures
        parse_body(
            LBRACKET@ + (window(atoms, 0, atoms.len() as int) + (RBRACKET@ + rest)),
            atoms.len() as int,
        ) == Some((atoms, rest)),
{
    let tail = RBRACKET@ + rest;
    let inside = window(atoms, 0, atoms.len() as int) + tail;
    let bytes = LBRACKET@ + inside;
    lemma_begins_self(bytes, LBRACKET@, inside);
    lemma_after_self(LBRACKET@, inside);
    assert(after(bytes, LBRACKET@) == inside);
    lemma_parse_atoms_self(atoms, 0, atoms.len() as int, tail);
    assert(atoms.subrange(0, atoms.len() as int) == atoms);
    assert(parse_atoms(inside, atoms.len() as int) == Some((atoms, tail)));
    lemma_begins_self(tail, RBRACKET@, rest);
    lemma_after_self(RBRACKET@, rest);
    assert(after(tail, RBRACKET@) == rest);
}


/// A quoted atom's name holds no comma, so a comma always separates atoms.
///
/// The parser finds the end of an atom by looking for the next comma; that is
/// only sound because no name contains one.
pub proof fn lemma_quoted_no_comma(atom: Atom)
    ensures
        forall|i: int| 0 <= i < quoted(atom).len() ==> quoted(atom)[i] != COMMA@[0],
{
    match atom {
        Atom::SameTenant => {},
        Atom::WriteAction => {},
        Atom::AdminRole => {},
        Atom::OwnsResource => {},
        Atom::Locked => {},
        Atom::Unlocked => {},
    }
}

/// A quoted atom's name holds no bracket.
///
/// A body ends at its first closing bracket; that is only sound because no name
/// contains one, and no name contains an opening bracket either, so the body's
/// own bracket is the first.
pub proof fn lemma_quoted_no_bracket(atom: Atom)
    ensures
        forall|i: int| 0 <= i < quoted(atom).len() ==>
            quoted(atom)[i] != LBRACKET@[0] && quoted(atom)[i] != RBRACKET@[0],
{
    match atom {
        Atom::SameTenant => {},
        Atom::WriteAction => {},
        Atom::AdminRole => {},
        Atom::OwnsResource => {},
        Atom::Locked => {},
        Atom::Unlocked => {},
    }
}

/// The first byte of a quoted atom is the opening quote, which is neither a
/// comma nor a bracket.
pub proof fn lemma_quoted_starts_with_quote(atom: Atom)
    ensures
        quoted(atom)[0] == QUOTE@[0],
        quoted(atom)[0] != COMMA@[0],
        quoted(atom)[0] != RBRACKET@[0],
{
}


/// A window begins with its first atom's opening quote.
pub proof fn lemma_window_starts_with_quote(atoms: Seq<Atom>, lo: int, count: int)
    requires count >= 1,
    ensures window(atoms, lo, count)[0] == quoted(atoms[lo])[0],
    decreases count,
{
    if count >= 2 {
        lemma_window_front(atoms, lo, count);
    }
}

/// The self-delimiting atom parser inverts the window.
///
/// Stated over a window start so the induction's recursive call keeps the same
/// atom sequence; shifting into a subrange would need a separate agreement
/// lemma that the parser's own structure does not require.
#[verifier::rlimit(400)]
pub proof fn lemma_parse_atoms_free_self(
    atoms: Seq<Atom>,
    lo: int,
    count: int,
    rest: Seq<u8>,
)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= atoms.len(),
        rest.len() == 0 || rest[0] != COMMA@[0],
    ensures
        parse_atoms_free(window(atoms, lo, count) + rest)
            == Some((atoms.subrange(lo, lo + count), rest)),
    decreases count,
{
    if count == 1 {
        lemma_parse_quoted_self(atoms[lo], rest);
        lemma_subrange_push(atoms, lo, 1);
        assert(window(atoms, lo, 1) == quoted(atoms[lo]));
        assert(atoms.subrange(lo, lo + 1) == seq![atoms[lo]]);
    } else {
        lemma_window_front(atoms, lo, count);
        assert(window(atoms, lo, count)
            == quoted(atoms[lo]) + COMMA@ + window(atoms, lo + 1, count - 1));
        lemma_seq_assoc(
            quoted(atoms[lo]),
            COMMA@ + window(atoms, lo + 1, count - 1),
            rest,
        );
        assert(window(atoms, lo, count) + rest
            == quoted(atoms[lo]) + (COMMA@ + window(atoms, lo + 1, count - 1) + rest));
        lemma_parse_quoted_self(atoms[lo], COMMA@ + window(atoms, lo + 1, count - 1) + rest);
        let tail = COMMA@ + window(atoms, lo + 1, count - 1) + rest;
        assert(tail.len() > 0);
        assert(tail[0] == COMMA@[0]);
        assert(tail.subrange(1, tail.len() as int)
            == window(atoms, lo + 1, count - 1) + rest);
        lemma_quoted_starts_with_quote(atoms[lo + 1]);
        lemma_window_starts_with_quote(atoms, lo + 1, count - 1);
        assert(window(atoms, lo + 1, count - 1)[0] == quoted(atoms[lo + 1])[0]);
        lemma_parse_atoms_free_self(atoms, lo + 1, count - 1, rest);
        lemma_subrange_push(atoms, lo, count);
    }
}


/// The self-delimiting body parser inverts a bracketed body.
///
/// A body is self-delimiting because no atom name contains a bracket, so the
/// closing bracket the parser finds is the one that ends the body.
#[verifier::rlimit(400)]
pub proof fn lemma_parse_body_free_self(atoms: Seq<Atom>, rest: Seq<u8>)
    requires atoms.len() >= 1,
    ensures
        parse_body_free(
            LBRACKET@ + (window(atoms, 0, atoms.len() as int) + (RBRACKET@ + rest)),
        ) == Some((atoms, rest)),
{
    let tail = RBRACKET@ + rest;
    let inside = window(atoms, 0, atoms.len() as int) + tail;
    let bytes = LBRACKET@ + inside;
    lemma_begins_self(bytes, LBRACKET@, inside);
    lemma_after_self(LBRACKET@, inside);
    assert(after(bytes, LBRACKET@) == inside);
    // The closing bracket is not a separator, so the atom parser stops.
    assert(RBRACKET@[0] != COMMA@[0]);
    lemma_parse_atoms_free_self(atoms, 0, atoms.len() as int, tail);
    assert(atoms.subrange(0, atoms.len() as int) == atoms);
    assert(parse_atoms_free(inside) == Some((atoms, tail)));
    lemma_begins_self(tail, RBRACKET@, rest);
    lemma_after_self(RBRACKET@, rest);
    assert(after(tail, RBRACKET@) == rest);
}


/// A bracketed body's only brackets are its own, at its two ends.
///
/// This is what makes a rule list self-delimiting: the last body begins at the
/// last opening bracket in the list, because no body contains one inside.
pub proof fn lemma_body_brackets(atoms: Seq<Atom>, lo: int, count: int)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= atoms.len(),
    ensures
        window(atoms, lo, count)[0] != LBRACKET@[0],
        window(atoms, lo, count)[0] != RBRACKET@[0],
        forall|i: int| 0 <= i < window(atoms, lo, count).len() ==>
            window(atoms, lo, count)[i] != LBRACKET@[0]
                && window(atoms, lo, count)[i] != RBRACKET@[0],
    decreases count,
{
    if count == 1 {
        lemma_quoted_starts_with_quote(atoms[lo]);
        lemma_quoted_no_bracket(atoms[lo]);
        assert(window(atoms, lo, 1) == quoted(atoms[lo]));
    } else {
        lemma_window_front(atoms, lo, count);
        assert(window(atoms, lo, count)
            == quoted(atoms[lo]) + COMMA@ + window(atoms, lo + 1, count - 1));
        lemma_quoted_no_bracket(atoms[lo]);
        lemma_quoted_starts_with_quote(atoms[lo]);
        lemma_body_brackets(atoms, lo + 1, count - 1);
        assert(COMMA@[0] != LBRACKET@[0]);
        assert(COMMA@[0] != RBRACKET@[0]);
        assert forall|i: int| 0 <= i < window(atoms, lo, count).len() implies
            window(atoms, lo, count)[i] != LBRACKET@[0]
                && window(atoms, lo, count)[i] != RBRACKET@[0] by {
            if i < quoted(atoms[lo]).len() {
            } else if i == quoted(atoms[lo]).len() {
            } else {
            }
        }
    }
}


/// The bodies of `rules[lo .. lo + count]`, joined by commas.
///
/// This mirrors [`window`] one level up: the same back-peeling shape over rule
/// bodies instead of atoms, so the encoder's loop invariant and the parser's
/// front reading relate the same way they do for atoms.
pub open spec fn window_rules(rules: Seq<Rule>, lo: int, count: int) -> Seq<u8>
    decreases count,
{
    if count <= 0 {
        seq![]
    } else if count == 1 {
        rules[lo].body()
    } else {
        window_rules(rules, lo, count - 1) + COMMA@ + rules[lo + count - 1].body()
    }
}

/// The rule window's own back step.
pub proof fn lemma_window_rules_step(rules: Seq<Rule>, lo: int, count: int)
    requires count >= 2,
    ensures
        window_rules(rules, lo, count) == window_rules(rules, lo, count - 1) + COMMA@
            + rules[lo + count - 1].body(),
    decreases count,
{
}

/// The rule window's front decomposition.
pub proof fn lemma_window_rules_front(rules: Seq<Rule>, lo: int, count: int)
    requires count >= 2,
    ensures
        window_rules(rules, lo, count) == rules[lo].body() + COMMA@
            + window_rules(rules, lo + 1, count - 1),
    decreases count,
{
    if count == 2 {
        lemma_window_rules_step(rules, lo, 2);
    } else {
        lemma_window_rules_front(rules, lo, count - 1);
        lemma_window_rules_step(rules, lo, count);
        lemma_window_rules_step(rules, lo + 1, count - 1);
    }
}

/// The rule window at zero agrees with the kernel's `prefix_rules`.
pub proof fn lemma_window_rules_is_prefix(rules: Seq<Rule>, count: int)
    requires count >= 0, count <= rules.len(),
    ensures window_rules(rules, 0, count) == prefix_rules(rules, count),
    decreases count,
{
    if count >= 2 {
        lemma_window_rules_is_prefix(rules, count - 1);
    }
}

/// The atom sequences of `rules[lo .. lo + count]`, in order.
///
/// Written in front form, which is the order the parser rebuilds them in.
pub open spec fn bodies_of(rules: Seq<Rule>, lo: int, count: int) -> Seq<Seq<Atom>>
    decreases count,
{
    if count <= 0 {
        seq![]
    } else {
        seq![rules[lo].atoms_spec()] + bodies_of(rules, lo + 1, count - 1)
    }
}


/// A rule's body is its bracketed atom window.
///
/// The kernel's `body` is written over `prefix_atoms`; the parser reasons over
/// the equivalent `window`. This states the bridge once.
pub proof fn lemma_rule_body_shape(rule: Rule)
    ensures
        rule.body() == LBRACKET@ + (window(
            rule.atoms_spec(),
            0,
            rule.atoms_spec().len() as int,
        ) + RBRACKET@),
{
    reveal(Rule::body);
    reveal(Rule::atoms_spec);
    lemma_window_is_prefix(rule.atoms_spec(), rule.atoms_spec().len() as int);
}

/// The rule-list parser inverts a rule window.
///
/// Each rule's encoding is self-delimiting, so the body parser stops at the
/// closing bracket and the comma that follows it is the separator. The parser
/// therefore recovers the whole list.
///
/// `bodies` is the non-emptiness hypothesis the body parser needs: a profile
/// rule body holds at least one atom. The kernel's `Rule` does not carry that
/// fact in its type, so it is stated here and supplied by the constructor's
/// postcondition at the call site.
pub proof fn lemma_parse_rule_list_self(
    rules: Seq<Rule>,
    lo: int,
    count: int,
    fuel: nat,
)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= rules.len(),
        fuel >= count,
        forall|i: int| lo <= i < lo + count ==> rules[i].atoms_spec().len() >= 1,
    ensures
        parse_rule_list(window_rules(rules, lo, count), fuel)
            == Some(bodies_of(rules, lo, count)),
    decreases count,
{
    if count == 1 {
        let atoms = rules[lo].atoms_spec();
        lemma_rule_body_shape(rules[lo]);
        lemma_parse_body_free_self(atoms, seq![]);
        assert(window_rules(rules, lo, 1) == rules[lo].body());
        assert(parse_body_free(rules[lo].body()) == Some((atoms, seq![])));
        assert(seq![atoms] + bodies_of(rules, lo + 1, 0) == seq![atoms]);
        assert(bodies_of(rules, lo, 1) == seq![atoms]);
    } else {
        let atoms = rules[lo].atoms_spec();
        let wr = window_rules(rules, lo + 1, count - 1);
        let tail = COMMA@ + wr;
        lemma_window_rules_front(rules, lo, count);
        lemma_rule_body_shape(rules[lo]);
        lemma_parse_body_free_self(atoms, tail);
        lemma_seq_assoc(rules[lo].body(), COMMA@, wr);
        lemma_seq_assoc(
            LBRACKET@,
            window(atoms, 0, atoms.len() as int) + RBRACKET@,
            tail,
        );
        lemma_seq_assoc(
            window(atoms, 0, atoms.len() as int),
            RBRACKET@,
            tail,
        );
        assert(window_rules(rules, lo, count)
            == LBRACKET@ + (window(atoms, 0, atoms.len() as int)
                + (RBRACKET@ + tail)));
        assert(parse_body_free(window_rules(rules, lo, count)) == Some((atoms, tail)));
        // The separator is consumed, leaving the rest of the window.
        assert(tail.len() > 0);
        assert(tail[0] == COMMA@[0]);
        assert(tail.subrange(1, tail.len() as int) == window_rules(rules, lo + 1, count - 1));
        assert forall|i: int| lo + 1 <= i < lo + count
            implies rules[i].atoms_spec().len() >= 1 by {
        }
        lemma_parse_rule_list_self(rules, lo + 1, count - 1, (fuel - 1) as nat);
        assert(bodies_of(rules, lo, count)
            == seq![atoms] + bodies_of(rules, lo + 1, count - 1));
    }
}

/// A rule window begins with the opening bracket of its first body.
pub proof fn lemma_window_rules_starts_with_bracket(
    rules: Seq<Rule>,
    lo: int,
    count: int,
)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= rules.len(),
    ensures window_rules(rules, lo, count)[0] == LBRACKET@[0],
    decreases count,
{
    if count == 1 {
        lemma_rule_body_shape(rules[lo]);
        assert(rules[lo].body()[0] == LBRACKET@[0]);
    } else {
        lemma_window_rules_starts_with_bracket(rules, lo, count - 1);
        assert(window_rules(rules, lo, count)
            == window_rules(rules, lo, count - 1) + COMMA@ + rules[lo + count - 1].body());
        assert((window_rules(rules, lo, count - 1) + COMMA@
            + rules[lo + count - 1].body())[0]
            == window_rules(rules, lo, count - 1)[0]);
    }
}

/// The rule-list prefix parser inverts a rule window plus an unconsumed tail.
///
/// The tail must not begin with a comma, which is what tells the parser the
/// list has ended. The document's footer satisfies that.
#[verifier::rlimit(400)]
pub proof fn lemma_parse_rule_list_prefix_self(
    rules: Seq<Rule>,
    lo: int,
    count: int,
    fuel: nat,
    rest: Seq<u8>,
)
    requires
        0 <= lo,
        count >= 1,
        lo + count <= rules.len(),
        fuel >= count,
        forall|i: int| lo <= i < lo + count ==> rules[i].atoms_spec().len() >= 1,
        rest.len() == 0 || rest[0] != COMMA@[0],
    ensures
        parse_rule_list_prefix(window_rules(rules, lo, count) + rest, fuel)
            == Some((bodies_of(rules, lo, count), rest)),
    decreases count,
{
    if count == 1 {
        let atoms = rules[lo].atoms_spec();
        lemma_rule_body_shape(rules[lo]);
        lemma_parse_body_free_self(atoms, rest);
        lemma_seq_assoc(LBRACKET@, window(atoms, 0, atoms.len() as int) + RBRACKET@, rest);
        lemma_seq_assoc(window(atoms, 0, atoms.len() as int), RBRACKET@, rest);
        assert(window_rules(rules, lo, 1) + rest
            == LBRACKET@ + (window(atoms, 0, atoms.len() as int)
                + (RBRACKET@ + rest)));
        assert(parse_body_free(window_rules(rules, lo, 1) + rest)
            == Some((atoms, rest)));
        assert(bodies_of(rules, lo, 1) == seq![atoms] + bodies_of(rules, lo + 1, 0));
        assert(seq![atoms] + bodies_of(rules, lo + 1, 0) == seq![atoms]);
    } else {
        let atoms = rules[lo].atoms_spec();
        let wr = window_rules(rules, lo + 1, count - 1);
        let mid = COMMA@ + wr;
        lemma_window_rules_front(rules, lo, count);
        lemma_rule_body_shape(rules[lo]);
        lemma_parse_body_free_self(atoms, mid + rest);
        lemma_seq_assoc(rules[lo].body(), COMMA@, wr);
        lemma_seq_assoc(rules[lo].body(), mid, rest);
        lemma_seq_assoc(LBRACKET@, window(atoms, 0, atoms.len() as int) + RBRACKET@, mid + rest);
        lemma_seq_assoc(window(atoms, 0, atoms.len() as int), RBRACKET@, mid + rest);
        assert(rules[lo].body() + (mid + rest)
            == LBRACKET@ + (window(atoms, 0, atoms.len() as int)
                + (RBRACKET@ + (mid + rest))));
        assert(window_rules(rules, lo, count) + rest == rules[lo].body() + (mid + rest));
        assert(parse_body_free(window_rules(rules, lo, count) + rest)
            == Some((atoms, mid + rest)));
        // The comma is consumed, leaving the rest of the window with the tail.
        assert(mid.len() > 0);
        assert(mid[0] == COMMA@[0]);
        lemma_seq_assoc(COMMA@, wr, rest);
        lemma_after_self(COMMA@, wr + rest);
        assert((mid + rest).subrange(1, (mid + rest).len() as int) == wr + rest);
        assert forall|i: int| lo + 1 <= i < lo + count
            implies rules[i].atoms_spec().len() >= 1 by {
        }
        lemma_parse_rule_list_prefix_self(rules, lo + 1, count - 1, (fuel - 1) as nat, rest);
        assert(bodies_of(rules, lo, count)
            == seq![atoms] + bodies_of(rules, lo + 1, count - 1));
    }
}

/// `bodies_of` holds one entry per rule.
pub proof fn lemma_bodies_of_len(rules: Seq<Rule>, lo: int, count: int)
    requires
        0 <= lo,
        count >= 0,
        lo + count <= rules.len(),
    ensures bodies_of(rules, lo, count).len() == count,
    decreases count,
{
    if count >= 1 {
        lemma_bodies_of_len(rules, lo + 1, count - 1);
    }
}

/// Each entry of `bodies_of` is the atom sequence of the rule it came from.
pub proof fn lemma_bodies_of_index(rules: Seq<Rule>, lo: int, count: int, i: int)
    requires
        0 <= lo,
        0 <= i < count,
        lo + count <= rules.len(),
    ensures bodies_of(rules, lo, count)[i] == rules[lo + i].atoms_spec(),
    decreases count,
{
    if i == 0 {
        assert(bodies_of(rules, lo, count)
            == seq![rules[lo].atoms_spec()] + bodies_of(rules, lo + 1, count - 1));
        lemma_bodies_of_len(rules, lo + 1, count - 1);
        assert(rules[lo + 0] == rules[lo]);
        assert((seq![rules[lo].atoms_spec()] + bodies_of(rules, lo + 1, count - 1))[0]
            == rules[lo].atoms_spec());
        assert(bodies_of(rules, lo, count)[0] == rules[lo].atoms_spec());
        assert(bodies_of(rules, lo, count)[0] == rules[lo + 0].atoms_spec());
    } else {
        assert(bodies_of(rules, lo, count)
            == seq![rules[lo].atoms_spec()] + bodies_of(rules, lo + 1, count - 1));
        lemma_bodies_of_len(rules, lo + 1, count - 1);
        lemma_bodies_of_index(rules, lo + 1, count - 1, i - 1);
        assert((seq![rules[lo].atoms_spec()] + bodies_of(rules, lo + 1, count - 1))[i]
            == bodies_of(rules, lo + 1, count - 1)[i - 1]);
        assert(rules[(lo + 1) + (i - 1)] == rules[lo + i]);
    }
}

/// The canonical document parser inverts `render`.
///
/// The document is the fixed header, the rule list, and the fixed footer. Each
/// part is recovered exactly, so the rule bodies are recovered exactly.
#[verifier::rlimit(400)]
pub proof fn lemma_parse_render_self(policy: Policy, fuel: nat)
    requires
        fuel >= policy.rules_spec().len(),
        forall|i: int| 0 <= i < policy.rules_spec().len()
            ==> policy.rules_spec()[i].atoms_spec().len() >= 1,
    ensures
        parse_render(render(policy), fuel)
            == Some(bodies_of(policy.rules_spec(), 0, policy.rules_spec().len() as int)),
{
    let rules = policy.rules_spec();
    let n = rules.len() as int;
    let pr = prefix_rules(rules, n);
    let inner = pr + footer();
    lemma_seq_assoc(header(), pr, footer());
    assert(render(policy) == header() + inner);
    lemma_begins_self(header() + inner, header(), inner);
    lemma_after_self(header(), inner);
    assert(after(render(policy), header()) == inner);
    if n == 0 {
        assert(pr == seq![]);
        assert(inner == footer());
        assert(bodies_of(rules, 0, 0) == seq![]);
        assert(parse_render(render(policy), fuel) == Some(seq![]));
    } else {
        lemma_window_rules_is_prefix(rules, n);
        assert(window_rules(rules, 0, n) == pr);
        lemma_parse_rule_list_prefix_self(rules, 0, n, fuel, footer());
        assert(parse_rule_list_prefix(inner, fuel)
            == Some((bodies_of(rules, 0, n), footer())));
        lemma_window_rules_starts_with_bracket(rules, 0, n);
        assert(pr[0] == LBRACKET@[0]);
        assert(footer()[0] == RBRACKET@[0]);
        assert(LBRACKET@[0] != RBRACKET@[0]);
        assert(inner[0] == pr[0]);
        assert(inner != footer());
        assert(parse_render(render(policy), fuel)
            == Some(bodies_of(rules, 0, n)));
    }
}

/// The canonical bytes determine the policy's rules.
///
/// This is the injectivity half of the encoding claim, over *every* sequence of
/// atom sequences: two policies with the same canonical bytes have the same
/// number of rules and, at each position, the same atom sequence. An empty
/// body would be a body the profile forbids, and the body-level grammar in
/// `policy_canonical_bodies.rs` covers it too, so no non-emptiness hypothesis
/// is needed.
///
/// Equality of `Rule` values themselves is not available in spec code — Verus
/// does not make `Vec`'s view injective — so the conclusion is stated over the
/// atoms, which is the same information: a `Rule` holds one `Vec` and nothing
/// else.
///
/// `fuel` bounds the parser's recursion. It is not a restriction on policies:
/// every policy is finite, so a sufficient fuel always exists.
pub proof fn lemma_render_injective(p: Policy, q: Policy, fuel: nat)
    requires
        render(p) == render(q),
        forall|j: int| 0 <= j < p.rules_spec().len()
            ==> p.rules_spec()[j].atoms_spec().len() + 1 + j <= fuel,
        forall|j: int| 0 <= j < q.rules_spec().len()
            ==> q.rules_spec()[j].atoms_spec().len() + 1 + j <= fuel,
    ensures
        p.rules_spec().len() == q.rules_spec().len(),
        forall|i: int| 0 <= i < p.rules_spec().len()
            ==> p.rules_spec()[i].atoms_spec() == q.rules_spec()[i].atoms_spec(),
{
    let np = p.rules_spec().len() as int;
    let nq = q.rules_spec().len() as int;
    lemma_render_is_render_bodies(p);
    lemma_render_is_render_bodies(q);
    let left = p.rules_spec().map(|_index: int, rule: Rule| rule.atoms_spec());
    let right = q.rules_spec().map(|_index: int, rule: Rule| rule.atoms_spec());
    assert forall|j: int| 0 <= j < left.len()
        implies left[j].len() + 1 + j <= fuel by {
        assert(left[j] == p.rules_spec()[j].atoms_spec());
    }
    assert forall|j: int| 0 <= j < right.len()
        implies right[j].len() + 1 + j <= fuel by {
        assert(right[j] == q.rules_spec()[j].atoms_spec());
    }
    lemma_render_bodies_injective(left, right, fuel);
    assert(np == nq);
    assert forall|i: int| 0 <= i < np
        implies p.rules_spec()[i].atoms_spec() == q.rules_spec()[i].atoms_spec() by {
        assert(left[i] == p.rules_spec()[i].atoms_spec());
        assert(right[i] == q.rules_spec()[i].atoms_spec());
        assert(left[i] == right[i]);
    }
}

} // verus!
