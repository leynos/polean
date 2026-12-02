//! The committed IR fixtures decode, and encode to their canonical bytes.
//!
//! These are the decoded forms of the example policies the rest of the
//! repository reasons about. Decoding them is the decoder's acceptance path,
//! and the canonical bytes are what roadmap 4.1 will bind and re-derive.

use polean::ir::{Atom, Policy};

use crate::support::{BASELINE_IR, DENY_ALL_IR, IR_FIXTURES, fixture_bytes};

/// The decoded baseline, built from the atoms the fixture names.
fn baseline_expected() -> Policy {
    let admin = polean::ir::Rule::new(vec![Atom::SameTenant, Atom::WriteAction, Atom::AdminRole])
        .expect("three atoms fit");
    let owner = polean::ir::Rule::new(vec![
        Atom::SameTenant,
        Atom::WriteAction,
        Atom::OwnsResource,
        Atom::Unlocked,
    ])
    .expect("four atoms fit");
    Policy::new(vec![admin, owner]).expect("two rules fit")
}

#[test]
fn every_committed_fixture_decodes() {
    for fixture in IR_FIXTURES {
        let bytes = fixture_bytes(fixture).expect("the fixture is readable");
        let policy = Policy::from_json_slice(&bytes)
            .unwrap_or_else(|error| panic!("{fixture} must decode: {error}"));
        assert!(
            policy.rules().len() <= 16,
            "{fixture} decodes within the rule bound"
        );
    }
}

#[test]
fn the_baseline_decodes_to_its_committed_rules_in_order() {
    let bytes = fixture_bytes(BASELINE_IR).expect("the baseline is readable");

    let policy = Policy::from_json_slice(&bytes).expect("the baseline decodes");

    assert_eq!(
        policy,
        baseline_expected(),
        "the rules keep their committed order"
    );
}

#[test]
fn the_deny_all_fixture_holds_no_rules() {
    let bytes = fixture_bytes(DENY_ALL_IR).expect("the deny-all fixture is readable");

    let policy = Policy::from_json_slice(&bytes).expect("the deny-all fixture decodes");

    assert!(
        policy.rules().is_empty(),
        "the deny-all policy holds no rules"
    );
}

#[test]
fn canonical_bytes_agree_with_serde_json_compact_rendering() {
    // An independent oracle: serde_json's own compact rendering with the same
    // field order, plus the final line feed. A proof of the wrong
    // specification would still meet a failing test.
    for fixture in IR_FIXTURES {
        let bytes = fixture_bytes(fixture).expect("the fixture is readable");
        let policy = Policy::from_json_slice(&bytes).expect("the fixture decodes");
        let rules: Vec<Vec<&str>> = policy
            .rules()
            .iter()
            .map(|rule| rule.atoms().iter().map(|atom| atom.name_str()).collect())
            .collect();
        let oracle = serde_json::json!({
            "profile": "polean.tenant-write.v0",
            "rules": rules,
        });
        let mut expected = serde_json::to_vec(&oracle).expect("the oracle renders");
        expected.push(b'\n');

        assert_eq!(
            policy.to_canonical_bytes().as_bytes(),
            expected.as_slice(),
            "{fixture} canonical bytes must equal the independent rendering"
        );
    }
}

#[test]
fn the_strict_reader_accepts_canonical_and_rejects_the_pretty_form() {
    let pretty = fixture_bytes(BASELINE_IR).expect("the baseline is readable");
    let policy = Policy::from_json_slice(&pretty).expect("the baseline decodes");
    let canonical = policy.to_canonical_bytes();

    let reread =
        Policy::from_canonical_bytes(canonical.as_bytes()).expect("canonical bytes decode");
    let refused = Policy::from_canonical_bytes(&pretty);

    assert_eq!(reread, policy, "the strict reader returns the same policy");
    assert!(
        refused.is_err(),
        "the pretty-printed fixture is not canonical, so the strict reader refuses it"
    );
}
