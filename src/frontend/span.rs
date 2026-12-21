//! The byte span a diagnostic reports, and what that span rests on.
//!
//! A [`ByteSpan`] is a half-open range `[start, end)` of byte offsets into one
//! policy source. Every value has been checked to be ordered, inside its
//! source, on UTF-8 character boundaries, and to fit in a `u32`, so an
//! unchecked range cannot reach a diagnostic. The range is never part of the
//! policy IR and cannot change what a policy means.

/// A half-open byte range `[start, end)` into one policy source.
///
/// Offsets are zero-based. An empty range has `start == end`, which represents
/// an empty locus at end of input without a special case.
///
/// ```compile_fail,E0451
/// use polean::frontend::span::ByteSpan;
/// let _ = ByteSpan { start: 2, end: 1 };
/// ```
///
/// ```compile_fail,E0616
/// use polean::frontend::span::ByteSpan;
/// fn change(mut span: ByteSpan) { span.start = u32::MAX; }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteSpan {
    /// The inclusive byte offset the range starts at.
    start: u32,
    /// The exclusive byte offset the range ends at.
    end: u32,
}

impl ByteSpan {
    /// Build a span after checking `start` and `end` against `source`.
    ///
    /// The offsets must be ordered (`start <= end`), inside `source`, on UTF-8
    /// character boundaries, and within `u32`. A range that splits a character
    /// is refused, because a diagnostic points at a character, not at part of
    /// its encoding.
    #[must_use]
    pub(crate) fn checked(source: &str, start: usize, end: usize) -> Option<Self> {
        if start > end || end > source.len() {
            return None;
        }
        if !source.is_char_boundary(start) || !source.is_char_boundary(end) {
            return None;
        }
        Some(Self {
            start: u32::try_from(start).ok()?,
            end: u32::try_from(end).ok()?,
        })
    }

    /// A span covering all of `source`.
    ///
    /// `PolicySource` caps a source below `u32::MAX`, so the end offset fits
    /// for every source this crate admits. The saturating fallback keeps the
    /// constructor total for any `&str`.
    #[must_use]
    pub(crate) fn whole(source: &str) -> Self {
        let end = u32::try_from(source.len()).unwrap_or(u32::MAX);
        Self { start: 0, end }
    }

    /// The inclusive byte offset the span starts at.
    #[must_use]
    pub const fn start(self) -> u32 { self.start }

    /// The exclusive byte offset the span ends at.
    #[must_use]
    pub const fn end(self) -> u32 { self.end }

    /// Whether the span covers no bytes.
    #[must_use]
    pub const fn is_empty(self) -> bool { self.start == self.end }
}

/// What a rejection's span rests on.
///
/// The basis is part of the diagnostic because the three kinds of span have
/// different provenance. See ADR 0010 and decision D6 in the 2.1.2 `ExecPlan`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanBasis {
    /// The byte where the verified canonical-token recognizer stopped.
    Recognizer,
    /// A span the pinned frontend reported and the decoder validated.
    Frontend,
    /// The whole source, `[0, len)`, used when there is no locus.
    WholeSource,
}
