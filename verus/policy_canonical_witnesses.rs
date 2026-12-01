//! Concrete witnesses for the canonical encoder.
//!
//! The refinement and injectivity theorems are universal. A universal
//! statement is satisfied by a specification that describes the wrong bytes, so
//! these witnesses pin the two documents the tests also compare: the empty
//! policy and the baseline policy. Each is stated as a literal byte sequence,
//! not as a re-rendering of the same constants, so it cannot agree with a
//! wrong specification by construction.
//!
//! The baseline witness also exercises refinement on a real value: its
//! hypothesis names the atoms the executable encoder is given in
//! `tests/ingestion/properties/canonical.rs`.

use vstd::prelude::*;

verus! {

use super::*;

/// The canonical bytes of the policy with no rules, byte for byte.
pub open spec fn empty_document() -> Seq<u8> {
    seq![
        b'{', b'"', b'p', b'r', b'o', b'f', b'i', b'l',
        b'e', b'"', b':', b'"', b'p', b'o', b'l', b'e',
        b'a', b'n', b'.', b't', b'e', b'n', b'a', b'n',
        b't', b'-', b'w', b'r', b'i', b't', b'e', b'.',
        b'v', b'0', b'"', b',', b'"', b'r', b'u', b'l',
        b'e', b's', b'"', b':', b'[', b']', b'}', 0x0a,    ]
}

/// The canonical bytes of the baseline policy, byte for byte.
///
/// The baseline is one rule of `same_tenant` then `write_action`, which is the
/// document `tests/ingestion` decodes and re-encodes.
pub open spec fn baseline_document() -> Seq<u8> {
    seq![
        b'{', b'"', b'p', b'r', b'o', b'f', b'i', b'l',
        b'e', b'"', b':', b'"', b'p', b'o', b'l', b'e',
        b'a', b'n', b'.', b't', b'e', b'n', b'a', b'n',
        b't', b'-', b'w', b'r', b'i', b't', b'e', b'.',
        b'v', b'0', b'"', b',', b'"', b'r', b'u', b'l',
        b'e', b's', b'"', b':', b'[', b'[', b'"', b's',
        b'a', b'm', b'e', b'_', b't', b'e', b'n', b'a',
        b'n', b't', b'"', b',', b'"', b'w', b'r', b'i',
        b't', b'e', b'_', b'a', b'c', b't', b'i', b'o',
        b'n', b'"', b']', b']', b'}', 0x0a,    ]
}

/// `render` of the empty policy is [`empty_document`].
pub proof fn lemma_render_empty_policy(p: Policy)
    requires p.rules_spec().len() == 0,
    ensures render(p) == empty_document(),
{
    reveal(render);
    reveal(prefix_rules);
    assert(render(p) == header() + footer());
}

/// `render` of the baseline policy is [`baseline_document`].
pub proof fn lemma_render_baseline_policy(p: Policy)
    requires
        p.rules_spec().len() == 1,
        p.rules_spec()[0].atoms_spec().len() == 2,
        p.rules_spec()[0].atoms_spec()[0] == Atom::SameTenant,
        p.rules_spec()[0].atoms_spec()[1] == Atom::WriteAction,
    ensures render(p) == baseline_document(),
{
    reveal(render);
    reveal(prefix_rules);
    reveal(Rule::body);
    reveal(Rule::atoms_spec);
    reveal(prefix_atoms);
    let atoms = p.rules_spec()[0].atoms_spec();
    assert(atoms == seq![Atom::SameTenant, Atom::WriteAction]);
    assert(prefix_rules(p.rules_spec(), 1) == p.rules_spec()[0].body());
    assert(prefix_atoms(atoms, 2)
        == prefix_atoms(atoms, 1) + COMMA@ + quoted(atoms[1]));
    assert(prefix_atoms(atoms, 1) == quoted(atoms[0]));
    assert(render(p) == header() + prefix_rules(p.rules_spec(), 1) + footer());
}

} // verus!
