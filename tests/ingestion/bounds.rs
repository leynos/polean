//! Constructor bounds, the maximum canonical length, and fixture bytes.
//!
//! The constructors are the only way to obtain a value, so their edges are
//! where a bound can be wrong. The maximum-length case pins the encoder's
//! largest output, and the snapshot records the canonical bytes of every
//! committed fixture so a change to the encoder is reviewed rather than
//! absorbed.

use polean::{
    ir::{Atom, CanonicalIr, Policy, PolicyError, Rule, RuleError},
    profile::{BODY_ATOMS_MAX, RULES_MAX},
};
use rstest::rstest;

/// A rule body of `count` copies of one atom.
fn body(count: usize) -> Vec<Atom> { vec![Atom::OwnsResource; count] }

/// A policy of `count` one-atom rules.
fn rules(count: usize) -> Vec<Rule> {
    (0..count)
        .map(|_| Rule::new(vec![Atom::Locked]).expect("one atom fits"))
        .collect()
}

#[rstest]
#[case::empty(0, Err(RuleError::Empty))]
#[case::one(1, Ok(()))]
#[case::at_the_max(BODY_ATOMS_MAX, Ok(()))]
#[case::over_the_max(BODY_ATOMS_MAX + 1, Err(RuleError::TooManyAtoms { count: 17 }))]
fn rule_new_enforces_the_body_bounds(
    #[case] count: usize,
    #[case] expected: Result<(), RuleError>,
) {
    let result = Rule::new(body(count)).map(|_| ());

    assert_eq!(result, expected, "a body of {count} atoms");
}

#[rstest]
#[case::empty(0, Ok(()))]
#[case::at_the_max(RULES_MAX, Ok(()))]
#[case::over_the_max(RULES_MAX + 1, Err(PolicyError::TooManyRules { count: 17 }))]
fn policy_new_enforces_the_rule_bounds(
    #[case] count: usize,
    #[case] expected: Result<(), PolicyError>,
) {
    let result = Policy::new(rules(count)).map(|_| ());

    assert_eq!(result, expected, "a policy of {count} rules");
}

/// The largest policy the profile admits.
fn maximum_policy() -> Policy {
    let rule = Rule::new(body(BODY_ATOMS_MAX)).expect("sixteen atoms fit");
    Policy::new(vec![rule; RULES_MAX]).expect("sixteen rules fit")
}

#[test]
fn the_maximum_policy_is_the_documented_length() {
    // 45 bytes of header, sixteen bodies of 257 bytes, fifteen separators, the
    // list's closing bracket, and the two closing bytes with the line feed.
    assert_eq!(
        maximum_policy().to_canonical_bytes().as_bytes().len(),
        4_175,
        "the documented maximum"
    );
}

#[test]
fn the_maximum_policy_is_within_the_document_cap() {
    let bytes = maximum_policy().to_canonical_bytes();

    assert!(
        bytes.as_bytes().len() <= polean::ir::IR_DOCUMENT_BYTES_MAX,
        "the largest policy must decode again"
    );
    assert!(
        Policy::from_canonical_bytes(bytes.as_bytes()).is_ok(),
        "the largest policy round-trips through the strict reader"
    );
}

/// The executable encoder writes the witness's literal baseline bytes.
///
/// `verus/policy_canonical_witnesses.rs` proves the same bytes from the
/// specification. This is the executable counterpart: the shipped encoder,
/// given the committed fixture's rules, must produce them.
#[test]
fn the_encoder_writes_the_witnessed_baseline_bytes() {
    let first = Rule::new(vec![Atom::SameTenant, Atom::WriteAction, Atom::AdminRole])
        .expect("three atoms fit");
    let second = Rule::new(vec![
        Atom::SameTenant,
        Atom::WriteAction,
        Atom::OwnsResource,
        Atom::Unlocked,
    ])
    .expect("four atoms fit");
    let policy = Policy::new(vec![first, second]).expect("two rules fit");

    assert_eq!(
        policy.to_canonical_bytes().as_bytes(),
        b"{\"profile\":\"polean.tenant-write.v0\",\"rules\":[[\"same_tenant\",\"write_action\",\"admin_role\"],[\"same_tenant\",\"write_action\",\"owns_resource\",\"unlocked\"]]}\n",
        "the encoder writes the witnessed bytes"
    );
}

/// The canonical bytes of every committed IR fixture.
fn fixture_documents() -> Vec<(String, String)> {
    crate::support::IR_FIXTURES
        .iter()
        .map(|name| {
            let bytes = crate::support::fixture_bytes(name).expect("the fixture is readable");
            let policy = Policy::from_json_slice(&bytes).expect("the fixture decodes");
            let canonical: CanonicalIr = policy.to_canonical_bytes();
            let text =
                String::from_utf8(canonical.into_bytes()).expect("canonical bytes are UTF-8");
            ((*name).to_owned(), text)
        })
        .collect()
}

#[test]
fn every_fixture_has_a_reviewed_canonical_form() {
    insta::assert_debug_snapshot!("fixture_documents", fixture_documents());
}
