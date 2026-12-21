//! Specifications for the verified span derivation.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::super::kernel::spec::*;
#[cfg(verus_keep_ghost)]
use super::super::spans::Group;

verus! {

/// The byte offset at which token `a` starts.
pub open spec fn span_start(offsets: Seq<usize>, a: int) -> int {
    offsets[a] as int
}

/// The byte offset just past the end of token `b`.
pub open spec fn span_end(offsets: Seq<usize>, toks: Seq<&[u8]>, b: int) -> int {
    offsets[b] as int + toks[b]@.len()
}

/// The specification span of tokens `a..=b` as `(start, end)`.
pub open spec fn span_of(offsets: Seq<usize>, toks: Seq<&[u8]>, a: int, b: int) -> (int, int) {
    (span_start(offsets, a), span_end(offsets, toks, b))
}

/// Whether one group names tokens that exist and whose end offset fits.
pub open spec fn group_fits(offsets: Seq<usize>, toks: Seq<&[u8]>, group: Group) -> bool {
    &&& group.first <= group.last
    &&& group.last < toks.len()
    &&& group.last < offsets.len()
    &&& (offsets[group.last as int] as int + toks[group.last as int]@.len()) <= usize::MAX as int
}

/// The success condition of [`spans`]: equal lengths and every group fits.
pub open spec fn groups_fit(offsets: Seq<usize>, toks: Seq<&[u8]>, groups: Seq<Group>) -> bool {
    &&& offsets.len() == toks.len()
    &&& forall|g: int| 0 <= g < groups.len() ==> #[trigger] group_fits(
        offsets,
        toks,
        groups[g],
    )
}

/// Whether one token byte is printable ASCII and is not the comment marker.
pub open spec fn permitted_token_byte(byte: u8) -> bool {
    0x20 <= byte && byte <= 0x7e && byte != b'#'
}

/// Whether a token is non-empty and every byte is permitted and not `#`.
pub open spec fn token_permitted(token: &[u8]) -> bool {
    &&& token@.len() > 0
    &&& forall|i: int| 0 <= i < token@.len() ==> #[trigger] permitted_token_byte(token@[i])
}

/// Whether every token in a list is permitted and free of `#`.
pub open spec fn tokens_permitted(toks: Seq<&[u8]>) -> bool {
    forall|j: int| 0 <= j < toks.len() ==> #[trigger] token_permitted(toks[j])
}

/// L-span-bounds for token indices `a..=b`.
pub open spec fn span_bounded_at(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    b: int,
) -> bool {
    0 <= span_start(offsets, a) && span_start(offsets, a) < span_end(offsets, toks, b)
        && span_end(offsets, toks, b) <= s.len() as int
}

/// L-span-order for two groups: a group ending before another starts ends
/// first.
pub open spec fn span_ordered(
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    earlier: Group,
    later: Group,
) -> bool {
    earlier.last < later.first ==> span_end(offsets, toks, earlier.last as int) < span_start(
        offsets,
        later.first as int,
    )
}

/// L-span-nesting: a group inside another lies within its span.
pub open spec fn span_nested(
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    outer: Group,
    inner: Group,
) -> bool {
    outer.first <= inner.first && inner.last <= outer.last ==> (span_start(
        offsets,
        outer.first as int,
    ) <= span_start(offsets, inner.first as int) && span_end(offsets, toks, inner.last as int)
        <= span_end(offsets, toks, outer.last as int))
}

/// Whether byte `i` lies inside token `j`.
pub open spec fn in_token(offsets: Seq<usize>, toks: Seq<&[u8]>, j: int, i: int) -> bool {
    offsets[j] as int <= i && i < offsets[j] as int + toks[j]@.len()
}

/// Whether `i` lies in the permitted trivia gap before token `j`.
pub open spec fn in_gap_before(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    j: int,
    i: int,
) -> bool {
    &&& offsets[j - 1] as int + toks[j - 1]@.len() <= i
    &&& i < offsets[j] as int
    &&& trivia(s, offsets[j - 1] as int + toks[j - 1]@.len(), offsets[j] as int, false)
}

/// Whether byte `i` lies in the span of tokens `a..=b`.
pub open spec fn span_contains(
    offsets: Seq<usize>,
    toks: Seq<&[u8]>,
    a: int,
    b: int,
    i: int,
) -> bool {
    span_start(offsets, a) <= i && i < span_end(offsets, toks, b)
}

/// Whether byte `i` of the span of tokens `a..=b` lies in one of those tokens
/// or in a permitted trivia gap before one of them.
pub open spec fn span_member(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    b: int,
    i: int,
) -> bool {
    (exists|j: int| a <= j && j <= b && #[trigger] in_token(offsets, toks, j, i)) || (
    exists|j: int| a < j && j <= b && #[trigger] in_gap_before(s, toks, offsets, j, i))
}

/// L-span-partition: every byte of the span lies in its tokens or their gaps.
pub open spec fn span_partition(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    b: int,
) -> bool {
    forall|i: int| #[trigger] span_contains(offsets, toks, a, b, i) ==> span_member(
        s,
        toks,
        offsets,
        a,
        b,
        i,
    )
}

/// Whether `pairs` holds each group's specification span.
pub open spec fn pairs_correct(
    offsets: Seq<usize>,
    toks: Seq<&[u8]>,
    groups: Seq<Group>,
    pairs: Seq<(usize, usize)>,
) -> bool {
    &&& pairs.len() == groups.len()
    &&& forall|g: int| 0 <= g < groups.len() ==> {
        &&& group_fits(offsets, toks, groups[g])
        &&& pairs[g].0 as int == span_start(offsets, groups[g].first as int)
        &&& pairs[g].1 as int == span_end(offsets, toks, groups[g].last as int)
    }
}

/// The byte range of a group under an offset list, when the group fits.
pub open spec fn group_span_bounded(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    group: Group,
) -> bool {
    span_bounded_at(s, toks, offsets, group.first as int, group.last as int)
}

} // verus!
