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

/// The policy as compact JSON with `whitespace` after every structural byte.
fn laid_out(policy: &Policy, whitespace: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for byte in compact(policy) {
        bytes.push(byte);
        if matches!(byte, b'{' | b'}' | b'[' | b']' | b',' | b':') {
            bytes.extend_from_slice(whitespace);
        }
    }
    bytes
}

/// The policy with `rules` before `profile`.
fn rules_first(policy: &Policy) -> Vec<u8> {
    let rules: Vec<Vec<&str>> = policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().iter().map(|atom| atom.name_str()).collect())
        .collect();
    let rendered = serde_json::to_string(&rules).expect("the rules render");
    format!(r#"{{"rules":{rendered},"profile":"polean.tenant-write.v0"}}"#).into_bytes()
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
        prop_assert!(
            canonical.as_bytes().len() <= 4_175,
            "every generated policy fits the documented maximum"
        );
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

    /// Any whitespace between tokens, and either key order, decodes leniently
    /// and is refused by the strict reader.
    #[test]
    fn any_layout_decodes_leniently(
        policy in policy(),
        whitespace in proptest::collection::vec(
            proptest::sample::select(vec![b' ', b'\n', b'\t', b'\r']),
            0..4,
        ),
    ) {
        let canonical = policy.to_canonical_bytes();
        for document in [laid_out(&policy, &whitespace), rules_first(&policy)] {
            prop_assert_eq!(Policy::from_json_slice(&document), Ok(policy.clone()));
            let strict = Policy::from_canonical_bytes(&document);
            if document == canonical.as_bytes() {
                prop_assert_eq!(strict, Ok(policy.clone()));
            } else {
                prop_assert_eq!(strict, Err(polean::ir::DecodeError::NonCanonical));
            }
        }
    }

    /// A typed mutation of a valid document produces its expected fault.
    ///
    /// Each arm is a mutation whose class is known from the document alone, so
    /// a decoder that rejected every input, or accepted every input, would
    /// fail rather than pass vacuously.
    #[test]
    fn a_typed_mutation_produces_its_expected_fault(
        policy in policy(),
        choice in 0_usize..7,
    ) {
        let canonical = policy.to_canonical_bytes();
        let text = String::from_utf8(canonical.as_bytes().to_vec())
            .expect("canonical bytes are UTF-8");
        let profile = "\"profile\":\"polean.tenant-write.v0\"";
        let bytes = match choice {
            0 => {
                // Dropping the footer leaves the rule list unterminated.
                let mut bytes = canonical.as_bytes().to_vec();
                let _ = bytes.pop();
                let _ = bytes.pop();
                let _ = bytes.pop();
                bytes
            }
            1 => text.replacen(profile, &format!("{profile},{profile}"), 1).into_bytes(),
            2 => text.replacen('}', ",\"extra\":1}", 1).into_bytes(),
            3 => text
                .replacen(
                    "\"profile\":\"polean.tenant-write.v0\"",
                    "\"profile\":\"polean.other.v0\"",
                    1,
                )
                .into_bytes(),
            4 => text.replacen('{', "{\"extra\":1,", 1).into_bytes(),
            5 => text
                .replacen("\"profile\"", "\"pro\\u0066ile\"", 1)
                .into_bytes(),
            _ => text
                .replacen("\"rules\":", "\"rules\":[],\"rules\":", 1)
                .into_bytes(),
        };
        prop_assert_eq!(
            Policy::from_json_slice(canonical.as_bytes()),
            Ok(policy.clone()),
            "the unmutated document decodes"
        );
        let outcome = Policy::from_json_slice(&bytes);
        match choice {
            0 => {
                let is_json = matches!(outcome, Err(polean::ir::DecodeError::Json { .. }));
                prop_assert!(is_json, "a truncated document is a JSON fault");
            },
            1 => prop_assert_eq!(
                outcome,
                Err(polean::ir::DecodeError::DuplicateField(
                    polean::ir::Field::Profile
                ))
            ),
            2 | 4 => prop_assert_eq!(
                outcome,
                Err(polean::ir::DecodeError::UnknownField)
            ),
            3 => prop_assert_eq!(
                outcome,
                Err(polean::ir::DecodeError::WrongProfile)
            ),
            5 => prop_assert_eq!(
                outcome,
                Err(polean::ir::DecodeError::EscapedText)
            ),
            _ => prop_assert_eq!(
                outcome,
                Err(polean::ir::DecodeError::DuplicateField(
                    polean::ir::Field::Rules
                ))
            ),
        }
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
    let mut saw_one_atom = false;
    let mut saw_sixteen_atoms = false;
    for _ in 0..512 {
        let policy = policy()
            .new_tree(&mut runner)
            .expect("the strategy builds")
            .current();
        saw_empty |= policy.rules().is_empty();
        saw_full |= policy.rules().len() == 16;
        for rule in policy.rules() {
            saw_one_atom |= rule.atoms().len() == 1;
            saw_sixteen_atoms |= rule.atoms().len() == 16;
        }
    }

    assert!(saw_empty, "the generator must reach the zero-rule policy");
    assert!(saw_full, "the generator must reach the sixteen-rule policy");
    assert!(saw_one_atom, "the generator must reach a one-atom body");
    assert!(
        saw_sixteen_atoms,
        "the generator must reach a sixteen-atom body"
    );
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

#[test]
fn the_generator_covers_every_atom_repetition_and_length_bound() {
    // Every atom, each twice in one body, and that body twice as a rule. The
    // generated policy therefore exercises repeated atoms, repeated rules, and
    // every atom name, which a run of random samples need not.
    let all: Vec<polean::ir::Atom> = polean::ir::Atom::ALL
        .iter()
        .chain(polean::ir::Atom::ALL.iter())
        .copied()
        .collect();
    let rule = Rule::new(all).expect("twelve atoms fit");
    let full = Policy::new(vec![rule.clone(), rule]).expect("two rules fit");

    let canonical = full.to_canonical_bytes();
    assert!(
        canonical.as_bytes().len() <= 4_175,
        "every generated policy fits the documented maximum"
    );
    assert_eq!(
        Policy::from_json_slice(canonical.as_bytes()),
        Ok(full.clone()),
        "the repeated shape round-trips"
    );
    assert_eq!(
        Policy::from_canonical_bytes(&pretty(&full)),
        Err(polean::ir::DecodeError::NonCanonical),
        "a non-canonical layout is refused"
    );
}
