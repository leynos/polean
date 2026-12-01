//! Decoding inverts encoding, and the strict reader accepts only the
//! canonical form.
//!
//! INV-ROUND-TRIP quantifies over every well-formed policy, so it is a
//! property. INV-STRICT-READER is the same generator with a second claim: the
//! canonical layout is accepted and every other layout is `NonCanonical`.

use polean::ir::{Atom, Policy, Rule};
use proptest::{prelude::*, strategy::ValueTree};

use crate::support::fixture_bytes;

/// One of the profile's six atoms.
fn atom() -> impl Strategy<Value = Atom> { proptest::sample::select(Atom::ALL.as_slice()) }

/// A rule, with a body the generator keeps inside the bound.
fn rule() -> impl Strategy<Value = Rule> {
    proptest::collection::vec(atom(), 1..=16).prop_map(|atoms| match Rule::new(atoms) {
        Ok(built) => built,
        Err(error) => panic!("the generator produces a valid body: {error}"),
    })
}

/// A policy, with a rule count the generator keeps inside the bound.
pub(crate) fn policy() -> impl Strategy<Value = Policy> {
    proptest::collection::vec(rule(), 0..=16).prop_map(|rules| match Policy::new(rules) {
        Ok(built) => built,
        Err(error) => panic!("the generator produces a valid policy: {error}"),
    })
}

/// The policy as `serde_json` renders it compactly, plus the final line feed.
///
/// This is an independent rendering of the same fields: it shares no code with
/// the encoder, so a proof of the wrong specification, or an encoder that
/// agreed only with itself, would still fail the comparison.
fn compact(policy: &Policy) -> Vec<u8> {
    let rules: Vec<Vec<&str>> = policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().iter().map(|atom| atom.name_str()).collect())
        .collect();
    let document = serde_json::json!({
        "profile": "polean.tenant-write.v0",
        "rules": rules,
    });
    let mut bytes = serde_json::to_vec(&document).expect("the document renders");
    bytes.push(b'\n');
    bytes
}

/// Render `policy` with `serde_json`'s pretty printer, which is not canonical.
fn pretty(policy: &Policy) -> Vec<u8> {
    let rules: Vec<Vec<&str>> = policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().iter().map(|atom| atom.name_str()).collect())
        .collect();
    let document = serde_json::json!({
        "profile": "polean.tenant-write.v0",
        "rules": rules,
    });
    serde_json::to_vec_pretty(&document).expect("the document renders")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    /// A policy's canonical bytes decode back to that policy, and match an
    /// independent rendering of the same fields.
    #[test]
    fn canonical_bytes_round_trip(policy in policy()) {
        let canonical = policy.to_canonical_bytes();
        let expected = compact(&policy);

        prop_assert_eq!(canonical.as_bytes(), expected.as_slice());
        let decoded = Policy::from_json_slice(canonical.as_bytes());

        prop_assert_eq!(decoded, Ok(policy));
    }

    /// The strict reader accepts exactly the canonical bytes.
    #[test]
    fn the_strict_reader_accepts_only_canonical_bytes(policy in policy()) {
        let canonical = policy.to_canonical_bytes();

        prop_assert_eq!(
            Policy::from_canonical_bytes(canonical.as_bytes()),
            Ok(policy.clone())
        );
        prop_assert_eq!(
            Policy::from_canonical_bytes(&pretty(&policy)),
            Err(polean::ir::DecodeError::NonCanonical)
        );
    }

    /// A pretty-printed layout still decodes through the lenient entry point.
    #[test]
    fn a_pretty_layout_decodes_leniently(policy in policy()) {
        prop_assert_eq!(Policy::from_json_slice(&pretty(&policy)), Ok(policy));
    }

    /// Trailing whitespace keeps a document valid but leaves canonical form.
    #[test]
    fn trailing_whitespace_is_valid_but_not_canonical(policy in policy()) {
        let mut padded = policy.to_canonical_bytes().into_bytes();
        padded.extend_from_slice(b"\n\n");

        prop_assert_eq!(Policy::from_json_slice(&padded), Ok(policy.clone()));
        prop_assert_eq!(
            Policy::from_canonical_bytes(&padded),
            Err(polean::ir::DecodeError::NonCanonical)
        );
    }
}

#[test]
fn the_generator_reaches_both_bounds() {
    // A property that never produced the empty policy or a maximum one would
    // pass without exercising the shapes the bounds exist for.
    use proptest::test_runner::TestRunner;

    let mut runner = TestRunner::deterministic();
    let mut saw_empty = false;
    let mut saw_full = false;
    for _ in 0..512 {
        let policy = policy()
            .new_tree(&mut runner)
            .expect("the strategy builds")
            .current();
        saw_empty |= policy.rules().is_empty();
        saw_full |= policy.rules().len() == 16;
    }

    assert!(saw_empty, "the generator must reach the zero-rule policy");
    assert!(saw_full, "the generator must reach the sixteen-rule policy");
}

#[test]
fn every_committed_fixture_round_trips() {
    for fixture in crate::support::IR_FIXTURES {
        let bytes = fixture_bytes(fixture).expect("the fixture is readable");
        let policy = Policy::from_json_slice(&bytes).expect("the fixture decodes");
        let canonical = policy.to_canonical_bytes();

        assert_eq!(
            Policy::from_canonical_bytes(canonical.as_bytes()),
            Ok(policy),
            "{fixture} round-trips through its canonical bytes"
        );
    }
}
