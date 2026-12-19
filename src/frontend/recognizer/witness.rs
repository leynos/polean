//! An independent checker for a recognizer witness.
//!
//! `recognize` returns offsets, and a wrong offset list is only visible when
//! something other than the kernel reads it. The witness slices the source at
//! the reported offsets and validates each gap on its own, so it shares the
//! kernel's rules but none of its control flow: a mistake in the kernel's loop
//! cannot also be a mistake in the witness's slicing.
//!
//! The witness is the oracle for every `Ok` the corpus and the properties see,
//! and it is what catches the seeded kernel faults in the tests: a kernel with
//! one rule removed returns offsets the witness refuses. It takes tokens as
//! byte slices and does not know a profile.

use std::{error::Error, fmt};

use super::kernel::has_metadata;

/// Why the witness refused an offset list.
///
/// The set is closed and each variant names a rule the witness found broken;
/// no variant holds source text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WitnessFault {
    /// The token, offset, and flag lists do not have one entry per token.
    Shape,
    /// A token is empty.
    EmptyToken,
    /// A token starts before the previous token ends.
    Overlap,
    /// The gap before a non-first token is empty.
    EmptyGap,
    /// A gap is not a range inside the source.
    GapRange,
    /// A gap holds a byte that is not permitted trivia.
    GapByte,
    /// A comment in a gap is not followed by a line feed.
    CommentLineFeed,
    /// A comment body holds a byte that is not permitted.
    CommentByte,
    /// A comment body spells the reserved metadata marker.
    MetadataComment,
    /// A gap before a token lacks the line feed its flag requires.
    MissingLineFeed,
    /// A token is not the bytes at its reported offset.
    TokenMismatch,
}

impl fmt::Display for WitnessFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Shape => "the witness has one offset and one flag per token",
            Self::EmptyToken => "a token is empty",
            Self::Overlap => "a token starts before the previous token ends",
            Self::EmptyGap => "the gap before a token is empty",
            Self::GapRange => "a gap is not a source range",
            Self::GapByte => "a gap holds a byte that is not trivia",
            Self::CommentLineFeed => "a comment is not followed by a line feed",
            Self::CommentByte => "a comment holds a byte that is not permitted",
            Self::MetadataComment => "a comment spells METADATA",
            Self::MissingLineFeed => "the gap before a token has no line feed",
            Self::TokenMismatch => "a token is not the bytes at its offset",
        };
        formatter.write_str(message)
    }
}

impl Error for WitnessFault {}

/// Confirm that `offsets` decompose `src` into `toks`.
///
/// # Errors
///
/// Returns the first [`WitnessFault`] the witness finds broken.
pub fn confirm(
    src: &[u8],
    toks: &[&[u8]],
    needs_newline: &[bool],
    offsets: &[usize],
) -> Result<(), WitnessFault> {
    if toks.len() != offsets.len() || toks.len() != needs_newline.len() {
        return Err(WitnessFault::Shape);
    }
    let mut cursor = 0_usize;
    for (index, (token, &offset)) in toks.iter().zip(offsets).enumerate() {
        check_bounds(token, index, offset, cursor)?;
        check_gap(src, cursor, offset, false)?;
        check_flag(
            src,
            needs_newline.get(index).copied().unwrap_or(false),
            cursor,
            offset,
        )?;
        check_bytes(src, token, offset)?;
        cursor = offset.saturating_add(token.len());
    }
    check_gap(src, cursor, src.len(), true)
}

/// Check the token's non-emptiness and its offset order.
const fn check_bounds(
    token: &[u8],
    index: usize,
    offset: usize,
    cursor: usize,
) -> Result<(), WitnessFault> {
    if token.is_empty() {
        return Err(WitnessFault::EmptyToken);
    }
    if offset < cursor {
        return Err(WitnessFault::Overlap);
    }
    if index > 0 && offset == cursor {
        return Err(WitnessFault::EmptyGap);
    }
    Ok(())
}

/// Check that the gap before a token satisfies its line-feed flag.
fn check_flag(src: &[u8], required: bool, from: usize, to: usize) -> Result<(), WitnessFault> {
    if required && !contains_newline(src, from, to) {
        return Err(WitnessFault::MissingLineFeed);
    }
    Ok(())
}

/// Check that the token's bytes sit at its reported offset.
fn check_bytes(src: &[u8], token: &[u8], offset: usize) -> Result<(), WitnessFault> {
    if src.get(offset..offset.saturating_add(token.len())) != Some(token) {
        return Err(WitnessFault::TokenMismatch);
    }
    Ok(())
}

/// Whether the range `from..to` holds a line feed.
fn contains_newline(src: &[u8], from: usize, to: usize) -> bool {
    src.get(from..to).unwrap_or_default().contains(&b'\n')
}

/// Validate one gap of trivia.
///
/// `last` says no token follows, which permits a comment to end at the end of
/// the source; otherwise a comment must be followed by its line feed inside the
/// gap, because a token on a comment's line belongs to the comment.
fn check_gap(src: &[u8], from: usize, to: usize, last: bool) -> Result<(), WitnessFault> {
    if from > to || to > src.len() {
        return Err(WitnessFault::GapRange);
    }
    let gap = src.get(from..to).ok_or(WitnessFault::GapRange)?;
    let mut at = 0;
    while let Some(&byte) = gap.get(at) {
        match byte {
            b' ' | b'\t' | b'\n' => at += 1,
            b'\r' if gap.get(at.saturating_add(1)) == Some(&b'\n') => at += 1,
            b'#' => {
                let end = comment_end(gap, at)?;
                if end == gap.len() && !last {
                    return Err(WitnessFault::CommentLineFeed);
                }
                at = end;
            }
            _ => return Err(WitnessFault::GapByte),
        }
    }
    Ok(())
}

/// Find the end of the comment that starts at `hash`.
fn comment_end(gap: &[u8], hash: usize) -> Result<usize, WitnessFault> {
    let start = hash.saturating_add(1);
    let mut end = start;
    while let Some(&byte) = gap.get(end) {
        if is_line_end(gap, end) {
            break;
        }
        if !matches!(byte, b'\t' | 0x20..=0x7e) {
            return Err(WitnessFault::CommentByte);
        }
        end += 1;
    }
    let body = gap.get(start..end).unwrap_or_default();
    if has_metadata(body) {
        return Err(WitnessFault::MetadataComment);
    }
    Ok(end)
}

/// Whether the byte at `at` ends a line: a line feed, or a carriage return
/// that precedes one.
fn is_line_end(gap: &[u8], at: usize) -> bool {
    match gap.get(at) {
        Some(&b'\n') => true,
        Some(&b'\r') => gap.get(at.saturating_add(1)) == Some(&b'\n'),
        Some(_) | None => false,
    }
}
