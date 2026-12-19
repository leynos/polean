//! Unit tests for the verified span derivation and its wrapper.
//!
//! The proofs establish the contracts; these tests exercise the executable
//! paths, including every `None` and `Malformed` arm, against concrete inputs.

use super::spans::{Group, Refusal, recognize_with_spans, spans};

/// A group with inclusive token indices.
const fn group(first: usize, last: usize) -> Group { Group { first, last } }

#[test]
fn spans_returns_each_group_range() {
    let offsets = [0, 4, 7];
    let tokens: [&[u8]; 3] = [b"ab", b"cd", b"ef"];
    let groups = [group(0, 1), group(2, 2)];
    let result = spans(&offsets, &tokens, &groups);
    assert_eq!(
        result,
        Some(vec![(0, 6), (7, 9)]),
        "a group spans from its first token's start to its last token's end"
    );
}

#[test]
fn spans_accepts_an_empty_group_list() {
    let offsets = [0, 4];
    let tokens: [&[u8]; 2] = [b"ab", b"cd"];
    assert_eq!(
        spans(&offsets, &tokens, &[]),
        Some(Vec::new()),
        "no groups need no offsets"
    );
}

#[test]
fn spans_refuses_a_length_mismatch() {
    let offsets = [0, 4];
    let tokens: [&[u8]; 1] = [b"ab"];
    let groups = [group(0, 0)];
    assert_eq!(
        spans(&offsets, &tokens, &groups),
        None,
        "a token without an offset is refused"
    );
}

#[test]
fn spans_refuses_a_reversed_group() {
    let offsets = [0, 4, 7];
    let tokens: [&[u8]; 3] = [b"ab", b"cd", b"ef"];
    let groups = [group(1, 0)];
    assert_eq!(
        spans(&offsets, &tokens, &groups),
        None,
        "first greater than last is refused"
    );
}

#[test]
fn spans_refuses_a_group_past_the_token_list() {
    let offsets = [0, 4, 7];
    let tokens: [&[u8]; 3] = [b"ab", b"cd", b"ef"];
    let groups = [group(0, 3)];
    assert_eq!(
        spans(&offsets, &tokens, &groups),
        None,
        "a last token at the list length is refused"
    );
}

#[test]
fn spans_refuses_an_overflowing_end() {
    let offsets = [usize::MAX];
    let tokens: [&[u8]; 1] = [b"a"];
    let groups = [group(0, 0)];
    assert_eq!(
        spans(&offsets, &tokens, &groups),
        None,
        "an end offset that does not fit is refused"
    );
}

#[test]
fn wrapper_accepts_permitted_trivia() {
    let source = b"alpha # note\nbeta";
    let tokens: [&[u8]; 2] = [b"alpha", b"beta"];
    let flags = [false, false];
    let groups = [group(0, 1)];
    let result = recognize_with_spans(source, &tokens, &flags, &groups);
    assert_eq!(
        result,
        Ok((vec![0, 13], vec![(0, 17)])),
        "comments and a line feed are permitted trivia"
    );
}

#[test]
fn wrapper_refuses_an_empty_token() {
    let tokens: [&[u8]; 1] = [b""];
    let result = recognize_with_spans(b"x", &tokens, &[false], &[group(0, 0)]);
    assert_eq!(result, Err(Refusal::Malformed));
}

#[test]
fn wrapper_refuses_a_non_printable_token() {
    let tokens: [&[u8]; 1] = [b"a\nb"];
    let result = recognize_with_spans(b"a\nb", &tokens, &[false], &[group(0, 0)]);
    assert_eq!(result, Err(Refusal::Malformed));
}

#[test]
fn wrapper_refuses_a_hash_in_a_token() {
    let tokens: [&[u8]; 1] = [b"a#b"];
    let result = recognize_with_spans(b"a#b", &tokens, &[false], &[group(0, 0)]);
    assert_eq!(result, Err(Refusal::Malformed));
}

#[test]
fn wrapper_refuses_a_flag_length_mismatch() {
    let tokens: [&[u8]; 2] = [b"a", b"b"];
    let result = recognize_with_spans(b"a b", &tokens, &[false], &[group(0, 1)]);
    assert_eq!(result, Err(Refusal::Malformed));
}

#[test]
fn wrapper_refuses_a_malformed_group() {
    let tokens: [&[u8]; 2] = [b"a", b"b"];
    let result = recognize_with_spans(b"a b", &tokens, &[false, false], &[group(1, 0)]);
    assert_eq!(result, Err(Refusal::Malformed));
}

#[test]
fn wrapper_reports_the_kernel_refusal_offset() {
    let tokens: [&[u8]; 2] = [b"alpha", b"beta"];
    let result = recognize_with_spans(b"alpha x beta", &tokens, &[false, false], &[group(0, 1)]);
    assert_eq!(
        result,
        Err(Refusal::Offset(6)),
        "the kernel stops at the first unexpected byte"
    );
}
