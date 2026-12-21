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
            Self::Shape => "the witness must have one offset and one flag per token",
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

/// A byte offset into the witness source.
#[derive(Clone, Copy)]
struct Cursor(usize);

/// The source bytes the witness is checking.
#[derive(Clone, Copy)]
struct Source<'a>(&'a [u8]);

impl<'a> Source<'a> {
    /// A gap between two offsets with the given trailing-token rule.
    const fn gap(self, from: Cursor, to: Cursor, mode: GapMode) -> Gap<'a> {
        Gap {
            source: self,
            from,
            to,
            mode,
        }
    }

    /// Whether the range between two offsets holds a line feed.
    fn contains_newline(self, from: Cursor, to: Cursor) -> bool {
        self.0
            .get(from.0..to.0)
            .unwrap_or_default()
            .contains(&b'\n')
    }
}

/// Whether a token follows the gap, which governs a trailing comment.
#[derive(Clone, Copy, Eq, PartialEq)]
enum GapMode {
    /// A token follows, so a comment must end with a line feed inside the gap.
    BeforeToken,
    /// No token follows, so a comment may reach the end of the source.
    Trailing,
}

/// A gap range waiting to be validated.
#[derive(Clone, Copy)]
struct Gap<'a> {
    /// The source the gap belongs to.
    source: Source<'a>,
    /// The inclusive start offset.
    from: Cursor,
    /// The exclusive end offset.
    to: Cursor,
    /// Whether a token follows the gap.
    mode: GapMode,
}

impl Gap<'_> {
    /// Validate every byte in the gap as permitted trivia.
    fn check(self) -> Result<(), WitnessFault> {
        let gap = self
            .source
            .0
            .get(self.from.0..self.to.0)
            .ok_or(WitnessFault::GapRange)?;
        Scanner {
            gap,
            mode: self.mode,
        }
        .check()
    }
}

/// A validated gap being scanned from left to right.
#[derive(Clone, Copy)]
struct Scanner<'a> {
    /// The bytes of the gap.
    gap: &'a [u8],
    /// Whether a token follows the gap.
    mode: GapMode,
}

impl Scanner<'_> {
    /// Advance across the gap, failing on the first forbidden byte.
    fn check(self) -> Result<(), WitnessFault> {
        let mut at = Cursor(0);
        while at.0 < self.gap.len() {
            at = self.step(at)?;
        }
        Ok(())
    }

    /// Consume one trivia byte or comment starting at `at`.
    fn step(self, at: Cursor) -> Result<Cursor, WitnessFault> {
        match self.gap.get(at.0) {
            Some(b' ' | b'\t' | b'\n') => Ok(Cursor(at.0.saturating_add(1))),
            Some(b'\r') if self.gap.get(at.0.saturating_add(1)) == Some(&b'\n') => {
                Ok(Cursor(at.0.saturating_add(1)))
            }
            Some(b'#') => self.comment_step(at),
            Some(_) => Err(WitnessFault::GapByte),
            None => Ok(at),
        }
    }

    /// Consume a comment, enforcing the line-feed rule when a token follows.
    fn comment_step(self, at: Cursor) -> Result<Cursor, WitnessFault> {
        let end = self.comment_end(at)?;
        if end.0 == self.gap.len() && self.mode == GapMode::BeforeToken {
            return Err(WitnessFault::CommentLineFeed);
        }
        Ok(end)
    }

    /// Find the end of the comment that starts at `hash`.
    fn comment_end(self, hash: Cursor) -> Result<Cursor, WitnessFault> {
        let start = Cursor(hash.0.saturating_add(1));
        let mut end = start;
        while let Some(&byte) = self.gap.get(end.0) {
            if self.is_line_end(end) {
                break;
            }
            if !matches!(byte, b'\t' | 0x20..=0x7e) {
                return Err(WitnessFault::CommentByte);
            }
            end = Cursor(end.0.saturating_add(1));
        }
        let body = self.gap.get(start.0..end.0).unwrap_or_default();
        if has_metadata(body) {
            return Err(WitnessFault::MetadataComment);
        }
        Ok(end)
    }

    /// Whether the byte at `at` ends a line: a line feed, or a carriage return
    /// that precedes one.
    fn is_line_end(self, at: Cursor) -> bool {
        match self.gap.get(at.0) {
            Some(&b'\n') => true,
            Some(&b'\r') => self.gap.get(at.0.saturating_add(1)) == Some(&b'\n'),
            Some(_) | None => false,
        }
    }
}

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
    let source = Source(src);
    let mut cursor = Cursor(0);
    for (index, (token, &offset)) in toks.iter().zip(offsets).enumerate() {
        let placement = Placement {
            source,
            token,
            needed: needs_newline.get(index).copied().unwrap_or(false),
            index,
            offset: Cursor(offset),
            cursor,
        };
        placement.check_bounds()?;
        placement.check_gap()?;
        placement.check_flag()?;
        placement.check_bytes()?;
        cursor = Cursor(offset.saturating_add(token.len()));
    }
    source
        .gap(cursor, Cursor(src.len()), GapMode::Trailing)
        .check()
}

/// One token's placement in the source.
#[derive(Clone, Copy)]
struct Placement<'a> {
    /// The source being checked.
    source: Source<'a>,
    /// The token bytes expected at the placement.
    token: &'a [u8],
    /// Whether the preceding gap needs a line feed.
    needed: bool,
    /// The token's index in the sequence.
    index: usize,
    /// The reported token offset.
    offset: Cursor,
    /// The end of the previous token.
    cursor: Cursor,
}

impl Placement<'_> {
    /// Check the token's non-emptiness and its offset order.
    const fn check_bounds(self) -> Result<(), WitnessFault> {
        if self.token.is_empty() {
            return Err(WitnessFault::EmptyToken);
        }
        if self.offset.0 < self.cursor.0 {
            return Err(WitnessFault::Overlap);
        }
        if self.index > 0 && self.offset.0 == self.cursor.0 {
            return Err(WitnessFault::EmptyGap);
        }
        Ok(())
    }

    /// Check the gap before the token.
    fn check_gap(self) -> Result<(), WitnessFault> {
        self.source
            .gap(self.cursor, self.offset, GapMode::BeforeToken)
            .check()
    }

    /// Check that the gap satisfies its line-feed flag.
    fn check_flag(self) -> Result<(), WitnessFault> {
        if self.needed && !self.source.contains_newline(self.cursor, self.offset) {
            return Err(WitnessFault::MissingLineFeed);
        }
        Ok(())
    }

    /// Check that the token's bytes sit at its reported offset.
    fn check_bytes(self) -> Result<(), WitnessFault> {
        let end = Cursor(self.offset.0.saturating_add(self.token.len()));
        if self.source.0.get(self.offset.0..end.0) != Some(self.token) {
            return Err(WitnessFault::TokenMismatch);
        }
        Ok(())
    }
}
