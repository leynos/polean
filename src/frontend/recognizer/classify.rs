//! Classification of a recognizer refusal at a byte offset.
//!
//! The verified kernel names the offset where recognition stopped but not the
//! reason. The classifier is unverified repository code that turns the offset
//! into a closed [`Rejection`]: a `#` whose comment spells `METADATA` is
//! `trivia.metadata`, a byte the profile does not permit outside a token is
//! `trivia.byte`, and anything else is `token.mismatch`. A valid offset yields
//! a [`SpanBasis::Recognizer`] span covering the whole character at that
//! offset, or an empty span at the end of the source.
//!
//! The classifier uses the kernel's own comment rule, so the offset the kernel
//! stopped at and the reason code reported for it cannot disagree. An offset
//! that does not fit a [`ByteSpan`] is a defect in Polean and is reported as
//! `internal.inconsistency` on a whole-source basis.

use super::kernel::{comment_body, has_metadata};
use crate::frontend::{
    diagnostic::{ReasonCode, Rejection},
    span::{ByteSpan, SpanBasis},
};

/// Classify a recognizer refusal at `offset` in `source`.
///
/// A valid offset yields a [`Rejection`] on a [`SpanBasis::Recognizer`] basis.
/// An offset outside the source or off a UTF-8 character boundary cannot come
/// from the verified kernel; it is reported as `internal.inconsistency` on the
/// whole source rather than given an invented locus.
#[must_use]
pub fn classify(source: &str, offset: usize) -> Rejection {
    refusal_span(source, offset).map_or_else(
        || {
            Rejection::new(
                ReasonCode::InternalInconsistency,
                ByteSpan::whole(source),
                SpanBasis::WholeSource,
            )
        },
        |span| {
            Rejection::new(
                refusal_code(source.as_bytes(), offset),
                span,
                SpanBasis::Recognizer,
            )
        },
    )
}

/// The reason code for a refusal at `offset`.
fn refusal_code(source: &[u8], offset: usize) -> ReasonCode {
    let Some(&byte) = source.get(offset) else {
        return ReasonCode::TokenMismatch;
    };
    if byte == b'#' && metadata_comment(source, offset) {
        ReasonCode::TriviaMetadata
    } else if forbidden_byte(source, offset, byte) {
        ReasonCode::TriviaByte
    } else {
        ReasonCode::TokenMismatch
    }
}

/// Whether the comment starting at `hash` spells `METADATA`.
fn metadata_comment(source: &[u8], hash: usize) -> bool { has_metadata(comment_body(source, hash)) }

/// Whether `byte` is a byte the profile does not permit outside a token.
///
/// A carriage return is permitted only as the first half of a line ending.
fn forbidden_byte(source: &[u8], offset: usize, byte: u8) -> bool {
    if byte == b'\r' {
        return source.get(offset.saturating_add(1)) != Some(&b'\n');
    }
    !matches!(byte, b'\t' | b'\n' | 0x20..=0x7e)
}

/// The source range a refusal points at, when `offset` is a valid position.
///
/// The range covers the whole character that starts at `offset`, so a multi-byte
/// character is never split, and is empty when `offset` is the end of the
/// source.
fn refusal_span(source: &str, offset: usize) -> Option<ByteSpan> {
    let end = source.get(offset..).map_or(offset, |tail| {
        tail.chars().next().map_or(offset, |character| {
            offset.saturating_add(character.len_utf8())
        })
    });
    ByteSpan::checked(source, offset, end)
}
