//! The decoder's rejection classes and their precedence.
//!
//! One row per rejection class in the plan's table, plus the pairs that fix the
//! documented precedence. Each row names the class it holds, so a failure says
//! which fault was misclassified rather than only which input failed.

use rstest::rstest;

use super::{DecodeError, Field, IR_DOCUMENT_BYTES_MAX, JsonErrorClass};
use crate::ir::{Atom, Policy, Rule};

/// A well-formed document, as the tests' starting point.
const BASELINE: &str =
    r#"{"profile":"polean.tenant-write.v0","rules":[["same_tenant","write_action"]]}"#;

/// The baseline as a policy.
fn baseline() -> Policy {
    let rule = Rule::new(vec![Atom::SameTenant, Atom::WriteAction]).expect("two atoms fit");
    Policy::new(vec![rule]).expect("one rule fits")
}

#[test]
fn the_baseline_decodes() {
    let policy = Policy::from_json_slice(BASELINE.as_bytes()).expect("the baseline is well formed");

    assert_eq!(
        policy,
        baseline(),
        "the decoded policy equals the constructed one"
    );
}

#[test]
fn a_pretty_printed_document_decodes() {
    let pretty = r#"{
      "profile": "polean.tenant-write.v0",
      "rules": [
        ["same_tenant", "write_action"]
      ]
    }"#;

    let policy = Policy::from_json_slice(pretty.as_bytes()).expect("any layout decodes");

    assert_eq!(policy, baseline(), "layout does not change the policy");
}

#[test]
fn either_key_order_decodes() {
    let reversed =
        r#"{"rules":[["same_tenant","write_action"]],"profile":"polean.tenant-write.v0"}"#;

    let policy = Policy::from_json_slice(reversed.as_bytes()).expect("either key order decodes");

    assert_eq!(policy, baseline(), "key order does not change the policy");
}

#[test]
fn zero_rules_is_valid() {
    let deny_all = r#"{"profile":"polean.tenant-write.v0","rules":[]}"#;

    let policy = Policy::from_json_slice(deny_all.as_bytes()).expect("zero rules is valid");

    assert!(
        policy.rules().is_empty(),
        "the deny-all policy holds no rules"
    );
}

#[rstest]
#[case::over_the_cap(
    vec![b'a'; IR_DOCUMENT_BYTES_MAX + 1],
    DecodeError::TooLarge { limit: IR_DOCUMENT_BYTES_MAX },
)]
#[case::invalid_utf8(
    vec![b'{', 0x80],
    DecodeError::InvalidUtf8 { valid_up_to: 1 },
)]
#[case::truncated(b"{".to_vec(), DecodeError::Json {
    class: JsonErrorClass::Eof,
    line: 1,
    column: 1,
})]
#[case::malformed(b"{,}".to_vec(), DecodeError::Json {
    class: JsonErrorClass::Syntax,
    line: 1,
    column: 2,
})]
#[case::trailing_content(
    format!("{BASELINE} 1").into_bytes(),
    DecodeError::Json { class: JsonErrorClass::Syntax, line: 1, column: 79 },
)]
#[case::not_an_array(b"[]".to_vec(), DecodeError::NotAnObject)]
#[case::not_an_object_scalar(b"1".to_vec(), DecodeError::NotAnObject)]
#[case::not_an_object_null(b"null".to_vec(), DecodeError::NotAnObject)]
#[case::escaped_key(
    br#"{"pro\u0066ile":"polean.tenant-write.v0","rules":[]}"#.to_vec(),
    DecodeError::EscapedText,
)]
#[case::duplicate_profile(
    br#"{"profile":"polean.tenant-write.v0","profile":"polean.tenant-write.v0","rules":[]}"#.to_vec(),
    DecodeError::DuplicateField(Field::Profile),
)]
#[case::unknown_field(
    br#"{"profile":"polean.tenant-write.v0","rules":[],"comment":"x"}"#.to_vec(),
    DecodeError::UnknownField,
)]
#[case::missing_profile(
    br#"{"rules":[]}"#.to_vec(),
    DecodeError::MissingField(Field::Profile),
)]
#[case::missing_rules(
    br#"{"profile":"polean.tenant-write.v0"}"#.to_vec(),
    DecodeError::MissingField(Field::Rules),
)]
#[case::profile_not_string(
    br#"{"profile":1,"rules":[]}"#.to_vec(),
    DecodeError::ProfileNotString,
)]
#[case::wrong_profile(
    br#"{"profile":"polean.other.v0","rules":[]}"#.to_vec(),
    DecodeError::WrongProfile,
)]
#[case::rules_not_array(
    br#"{"profile":"polean.tenant-write.v0","rules":{}}"#.to_vec(),
    DecodeError::RulesNotArray,
)]
#[case::too_many_rules(
    format!(
        r#"{{"profile":"polean.tenant-write.v0","rules":[{}]}}"#,
        vec!["[\"locked\"]"; 17].join(",")
    )
    .into_bytes(),
    DecodeError::TooManyRules { count: 17 },
)]
#[case::rule_not_array(
    br#"{"profile":"polean.tenant-write.v0","rules":[1]}"#.to_vec(),
    DecodeError::RuleNotArray { rule: 0 },
)]
#[case::empty_body(
    br#"{"profile":"polean.tenant-write.v0","rules":[[]]}"#.to_vec(),
    DecodeError::EmptyBody { rule: 0 },
)]
#[case::too_many_atoms(
    format!(
        r#"{{"profile":"polean.tenant-write.v0","rules":[[{}]]}}"#,
        vec!["\"locked\""; 17].join(",")
    )
    .into_bytes(),
    DecodeError::TooManyAtoms { rule: 0, count: 17 },
)]
#[case::atom_not_string(
    br#"{"profile":"polean.tenant-write.v0","rules":[[1]]}"#.to_vec(),
    DecodeError::AtomNotString { rule: 0, position: 0 },
)]
#[case::unknown_atom(
    br#"{"profile":"polean.tenant-write.v0","rules":[["nope"]]}"#.to_vec(),
    DecodeError::UnknownAtom { rule: 0, position: 0 },
)]
#[case::escaped_atom(
    br#"{"profile":"polean.tenant-write.v0","rules":[["\u006ccked"]]}"#.to_vec(),
    DecodeError::EscapedText,
)]
fn rejects_a_class_with_its_variant(#[case] bytes: Vec<u8>, #[case] expected: DecodeError) {
    let result = Policy::from_json_slice(&bytes);

    assert_eq!(
        result,
        Err(expected.clone()),
        "the decoder reports {expected}"
    );
}

#[rstest]
// A duplicate outranks the type of the value it repeats.
#[case::duplicate_outranks_type(br#"{"profile":"polean.tenant-write.v0","profile":1,"rules":[]}"#)]
// An unknown key outranks a missing field.
#[case::unknown_outranks_missing(br#"{"comment":"x"}"#)]
// A key fault outranks a value fault that appears earlier in the document.
#[case::key_fault_outranks_value(br#"{"profile":1,"rules":[],"comment":"x"}"#)]
fn a_key_fault_wins_over_a_later_value_fault(#[case] document: &[u8]) {
    let result = Policy::from_json_slice(document);

    assert!(
        matches!(
            result,
            Err(DecodeError::DuplicateField(_) | DecodeError::UnknownField)
        ),
        "a key fault must win, got {result:?}"
    );
}

#[test]
fn missing_profile_outranks_missing_rules() {
    let result = Policy::from_json_slice(b"{}");

    assert_eq!(
        result,
        Err(DecodeError::MissingField(Field::Profile)),
        "the earlier missing field is reported"
    );
}

#[test]
fn a_profile_fault_outranks_a_rules_fault() {
    let result = Policy::from_json_slice(br#"{"profile":1,"rules":{}}"#);

    assert_eq!(
        result,
        Err(DecodeError::ProfileNotString),
        "the profile is checked before the rules"
    );
}

#[test]
fn a_syntax_fault_outranks_a_type_fault() {
    // The rules value is the wrong type, but the document is also truncated;
    // the syntax pass runs first, so the truncation is reported.
    let result = Policy::from_json_slice(br#"{"profile":"polean.tenant-write.v0","rules":1"#);

    assert!(
        matches!(result, Err(DecodeError::Json { .. })),
        "the syntax fault wins, got {result:?}"
    );
}

#[test]
fn the_size_check_outranks_the_encoding_check() {
    let mut bytes = vec![0x80; IR_DOCUMENT_BYTES_MAX + 1];

    let result = Policy::from_json_slice(&bytes);

    assert_eq!(
        result,
        Err(DecodeError::TooLarge {
            limit: IR_DOCUMENT_BYTES_MAX
        }),
        "size is checked before UTF-8"
    );
    bytes.clear();
}

#[test]
fn the_encoding_check_outranks_the_json_check() {
    let result = Policy::from_json_slice(b"\x80{");

    assert_eq!(
        result,
        Err(DecodeError::InvalidUtf8 { valid_up_to: 0 }),
        "UTF-8 is checked before JSON"
    );
}

#[test]
fn the_strict_reader_accepts_canonical_bytes() {
    let canonical = baseline().to_canonical_bytes();

    let policy =
        Policy::from_canonical_bytes(canonical.as_bytes()).expect("canonical bytes decode");

    assert_eq!(policy, baseline(), "the strict reader returns the policy");
}

#[test]
fn the_strict_reader_rejects_any_other_layout() {
    let result = Policy::from_canonical_bytes(BASELINE.as_bytes());

    assert_eq!(
        result,
        Err(DecodeError::NonCanonical),
        "a non-canonical layout is refused"
    );
}

#[test]
fn the_strict_reader_rejects_a_trailing_newline_removed() {
    let mut canonical = baseline().to_canonical_bytes().into_bytes();
    canonical.pop();

    let result = Policy::from_canonical_bytes(&canonical);

    assert_eq!(
        result,
        Err(DecodeError::NonCanonical),
        "the final line feed is required"
    );
}

/// A document whose unknown field nests `depth` bracket pairs.
fn nested_unknown(depth: usize) -> Vec<u8> {
    let mut document = br#"{"profile":"polean.tenant-write.v0","rules":[],"unknown":"#.to_vec();
    document.extend(std::iter::repeat_n(b'[', depth));
    document.extend(std::iter::repeat_n(b']', depth));
    document.push(b'}');
    document
}

/// A document whose `rules` value nests `depth` bracket pairs.
fn nested_rules(depth: usize) -> Vec<u8> {
    let mut document = br#"{"profile":"polean.tenant-write.v0","rules":"#.to_vec();
    document.extend(std::iter::repeat_n(b'[', depth));
    document.extend(std::iter::repeat_n(b']', depth));
    document.push(b'}');
    document
}

#[rstest]
#[case::escaped_duplicate(
    br#"{"profile":"polean.tenant-write.v0","pro\u0066ile":"polean.tenant-write.v0","rules":[]}"#.to_vec(),
    DecodeError::EscapedText,
)]
#[case::nul_escape_in_key(
    br#"{"profile":"polean.tenant-write.v0","rules":[],"profile\u0000":1}"#.to_vec(),
    DecodeError::EscapedText,
)]
#[case::homoglyph_key(
    "{\"profile\":\"polean.tenant-write.v0\",\"rules\":[],\"\u{0440}rofile\":1}"
        .as_bytes()
        .to_vec(),
    DecodeError::UnknownField,
)]
fn rejects_a_key_spelling_with_its_variant(#[case] bytes: Vec<u8>, #[case] expected: DecodeError) {
    let result = Policy::from_json_slice(&bytes);

    assert_eq!(
        result,
        Err(expected.clone()),
        "the decoder reports {expected}"
    );
}

/// A value the pinned parser cannot represent is refused before its type is
/// classified, so a *typed* field reports the JSON class rather than a field
/// fault.
///
/// `serde_json` rejects an out-of-range number while converting it, and a
/// deeply nested typed value exceeds its recursion limit, so no typed pass
/// ever produces a value to classify. Both documents still fail closed. D29
/// records the precedence refinement.
#[rstest]
#[case::out_of_range_profile(b"{\"profile\":1e999,\"rules\":[]}".to_vec())]
#[case::unpaired_surrogate_in_key(
    br#"{"profile":"polean.tenant-write.v0","rules":[],"\ud800":1}"#.to_vec(),
)]
#[case::unpaired_surrogate_in_profile(
    br#"{"profile":"\ud800","rules":[]}"#.to_vec(),
)]
#[case::unpaired_surrogate_in_atom(
    br#"{"profile":"polean.tenant-write.v0","rules":[["\ud800"]]}"#.to_vec(),
)]
#[case::deep_nesting_in_rules(nested_rules(32_000))]
fn a_typed_value_the_parser_cannot_represent_is_a_json_fault(#[case] bytes: Vec<u8>) {
    let result = Policy::from_json_slice(&bytes);

    assert!(
        matches!(result, Err(DecodeError::Json { .. })),
        "the parser refuses the document, got {result:?}"
    );
}

/// An unknown field is skipped lexically, so the key fault wins even when its
/// value is something the typed parser could not represent.
///
/// This is the plan's deep-nesting row: 32,000 bracket pairs, the most the
/// document cap allows, must give `UnknownField` without exhausting the stack.
/// D28 restates the planned 60,000 pairs, which would exceed the cap.
#[rstest]
#[case::out_of_range_unknown(
    br#"{"profile":"polean.tenant-write.v0","rules":[],"unknown":1e999}"#.to_vec(),
)]
#[case::deep_nesting_in_unknown(nested_unknown(32_000))]
fn an_ignored_value_is_skipped_and_the_key_fault_wins(#[case] bytes: Vec<u8>) {
    let result = Policy::from_json_slice(&bytes);

    assert_eq!(
        result,
        Err(DecodeError::UnknownField),
        "the key fault outranks the value's parse failure"
    );
}

#[test]
fn no_diagnostic_quotes_the_document() {
    let document = br#"{"profile":"attacker-chosen","rules":[]}"#;

    let error = Policy::from_json_slice(document).expect_err("the profile is wrong");

    assert!(
        !error.to_string().contains("attacker-chosen"),
        "the diagnostic must not echo the document: {error}"
    );
}
