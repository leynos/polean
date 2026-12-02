//! Decoder edge rows: key spellings, parser refusals, and deep nesting.
//!
//! These are the plan's edge rows, kept apart from the rejection table so each
//! file stays within the module-length bound. One row per input class, each
//! naming the fault it expects rather than only the input that failed.

use rstest::rstest;

use super::DecodeError;
use crate::ir::Policy;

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
