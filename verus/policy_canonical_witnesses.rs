//! Concrete witnesses for the canonical encoder.
//!
//! The refinement and injectivity theorems are universal. A universal
//! statement is satisfied by a specification that describes the wrong bytes, so
//! these witnesses pin the two documents the tests also compare: the empty
//! policy and the baseline policy. Each is stated as a literal byte sequence,
//! not as a re-rendering of the same constants, so it cannot agree with a
//! wrong specification by construction.
//!
//! These witnesses establish the specification equality. The executable
//! encoder is exercised separately by
//! `tests/ingestion/bounds.rs`'s
//! `the_encoder_writes_the_witnessed_baseline_bytes`, which runs the shipped
//! encoder on the same rules and compares the bytes; a proof function cannot
//! call it.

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

/// The canonical bytes of the committed baseline policy, byte for byte.
///
/// The baseline is `examples/tenant-write/policy.json`: two rules, the first
/// `same_tenant`, `write_action`, `admin_role`, and the second `same_tenant`,
/// `write_action`, `owns_resource`, `unlocked`.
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
        b'n', b'"', b',', b'"', b'a', b'd', b'm', b'i',
        b'n', b'_', b'r', b'o', b'l', b'e', b'"', b']',
        b',', b'[', b'"', b's', b'a', b'm', b'e', b'_',
        b't', b'e', b'n', b'a', b'n', b't', b'"', b',',
        b'"', b'w', b'r', b'i', b't', b'e', b'_', b'a',
        b'c', b't', b'i', b'o', b'n', b'"', b',', b'"',
        b'o', b'w', b'n', b's', b'_', b'r', b'e', b's',
        b'o', b'u', b'r', b'c', b'e', b'"', b',', b'"',
        b'u', b'n', b'l', b'o', b'c', b'k', b'e', b'd',
        b'"', b']', b']', b'}', 0x0a,
    ]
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

/// `render` of the committed baseline is [`baseline_document`].
///
/// The hypotheses are the fixture's rules, so the statement is about the
/// document the repository commits, not a convenient one-rule stand-in.
pub proof fn lemma_render_baseline_policy(p: Policy)
    requires
        p.rules_spec().len() == 2,
        p.rules_spec()[0].atoms_spec()
            == seq![Atom::SameTenant, Atom::WriteAction, Atom::AdminRole],
        p.rules_spec()[1].atoms_spec()
            == seq![Atom::SameTenant, Atom::WriteAction, Atom::OwnsResource, Atom::Unlocked],
    ensures render(p) == baseline_document(),
{
    reveal(render);
    reveal(prefix_rules);
    reveal(Rule::body);
    reveal(Rule::atoms_spec);
    reveal(prefix_atoms);
    let first = p.rules_spec()[0].atoms_spec();
    let second = p.rules_spec()[1].atoms_spec();
    assert(first == seq![Atom::SameTenant, Atom::WriteAction, Atom::AdminRole]);
    assert(second
        == seq![Atom::SameTenant, Atom::WriteAction, Atom::OwnsResource, Atom::Unlocked]);
    assert(prefix_rules(p.rules_spec(), 2)
        == prefix_rules(p.rules_spec(), 1) + COMMA@ + p.rules_spec()[1].body());
    assert(prefix_rules(p.rules_spec(), 1) == p.rules_spec()[0].body());
    assert(prefix_atoms(first, 3)
        == prefix_atoms(first, 2) + COMMA@ + quoted(first[2]));
    assert(prefix_atoms(first, 2) == prefix_atoms(first, 1) + COMMA@ + quoted(first[1]));
    assert(prefix_atoms(first, 1) == quoted(first[0]));
    assert(prefix_atoms(second, 4)
        == prefix_atoms(second, 3) + COMMA@ + quoted(second[3]));
    assert(prefix_atoms(second, 3)
        == prefix_atoms(second, 2) + COMMA@ + quoted(second[2]));
    assert(prefix_atoms(second, 2) == prefix_atoms(second, 1) + COMMA@ + quoted(second[1]));
    assert(prefix_atoms(second, 1) == quoted(second[0]));
    assert(render(p) == header() + prefix_rules(p.rules_spec(), 2) + footer());
}

} // verus!
