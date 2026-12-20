//! The specification and proof obligations for the verified span derivation.
//!
//! The specification defines group validity, span bounds, sibling order,
//! nesting, and the span partition. The five span lemmas lift the kernel's
//! decomposition predicate to the byte spans of token groups, and the witness
//! lemmas instantiate the concrete baseline ranges. The executable span
//! arithmetic and the wrapper contract are proved in
//! `src/frontend/recognizer/spans.rs`.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::kernel::lemmas::*;
#[cfg(verus_keep_ghost)]
use super::kernel::spec::*;
#[cfg(verus_keep_ghost)]
use super::spans::Group;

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


/// L-offsets-monotone: a later token starts after an earlier token ends.
pub proof fn lemma_offsets_monotone(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    i: int,
    j: int,
)
    requires
        decomposes_at(s, toks, offsets),
        0 <= i < j < toks.len(),
    ensures
        offsets[i] as int + toks[i]@.len() < offsets[j] as int,
    decreases j - i,
{
    if j == i + 1 {
        assert(toks[i]@.len() > 0);
        assert((offsets[i] as int) + toks[i]@.len() < (offsets[j] as int));
    } else {
        lemma_offsets_monotone(s, toks, offsets, i, j - 1);
        assert((offsets[j - 1] as int) + toks[j - 1]@.len() < (offsets[j] as int));
        assert(toks[j - 1]@.len() > 0);
        assert((offsets[i] as int) + toks[i]@.len() < (offsets[j] as int));
    }
}

/// L-span-bounds: the span of a valid token range lies inside the source.
pub proof fn lemma_span_bounds(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    b: int,
)
    requires
        decomposes_at(s, toks, offsets),
        0 <= a <= b < toks.len(),
    ensures
        span_bounded_at(s, toks, offsets, a, b),
{
    assert(prefix_decomposes(s, toks, offsets, toks.len() as int));
    // Keep the presence premise as a term so failures report at the bounds
    // assertion below rather than at a separate premise assertion.
    let _present: bool = token_at(s, offsets[b] as int, toks[b]);
    assert((offsets[b] as int) + toks[b]@.len() <= (s.len() as int));
    if a == b {
        assert(span_start(offsets, a) < span_end(offsets, toks, b));
    } else {
        lemma_offsets_monotone(s, toks, offsets, a, b);
        assert(span_start(offsets, a) < span_end(offsets, toks, b));
    }
    assert(0 <= span_start(offsets, a));
}

/// L-span-order: a group ending before another starts ends before it starts.
pub proof fn lemma_span_order(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    b: int,
    c: int,
    d: int,
)
    requires
        decomposes_at(s, toks, offsets),
        0 <= a <= b < c <= d < toks.len(),
    ensures
        span_end(offsets, toks, b) < span_start(offsets, c),
{
    assert(toks[c]@.len() > 0);
    assert(prefix_decomposes(s, toks, offsets, toks.len() as int));
    assert(token_at(s, offsets[c] as int, toks[c]));
    assert((offsets[c] as int) + toks[c]@.len() <= (s.len() as int));
    if b + 1 == c {
        assert((offsets[b] as int) + toks[b]@.len() < (offsets[c] as int));
    } else {
        lemma_offsets_monotone(s, toks, offsets, b, c);
    }
}

/// L-span-nesting: a group inside another lies within its span.
pub proof fn lemma_span_nesting(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    c: int,
    a: int,
    b: int,
    d: int,
)
    requires
        decomposes_at(s, toks, offsets),
        0 <= c <= a <= b <= d < toks.len(),
    ensures
        span_start(offsets, c) <= span_start(offsets, a),
        span_end(offsets, toks, b) <= span_end(offsets, toks, d),
{
    assert(toks[a]@.len() > 0);
    assert(toks[b]@.len() > 0);
    assert(toks[d]@.len() > 0);
    if c == a {
        assert(span_start(offsets, c) == span_start(offsets, a));
    } else {
        lemma_offsets_monotone(s, toks, offsets, c, a);
    }
    if b == d {
        assert(span_end(offsets, toks, b) == span_end(offsets, toks, d));
    } else {
        lemma_offsets_monotone(s, toks, offsets, b, d);
        assert(span_end(offsets, toks, b) < (offsets[d] as int));
        assert((offsets[d] as int) < span_end(offsets, toks, d));
    }
}

/// A byte inside the span of `a..=j` lies in one of its tokens or gaps.
pub proof fn lemma_span_member(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    j: int,
    i: int,
)
    requires
        decomposes_at(s, toks, offsets),
        0 <= a <= j < toks.len(),
        span_start(offsets, a) <= i,
        i < span_end(offsets, toks, j),
    ensures
        span_member(s, toks, offsets, a, j, i),
    decreases j - a,
{
    if j == a {
        assert(in_token(offsets, toks, a, i));
        assert(a <= a && a <= j && in_token(offsets, toks, a, i));
    } else if i >= (offsets[j] as int) {
        assert(in_token(offsets, toks, j, i));
        assert(a <= j && j <= j && in_token(offsets, toks, j, i));
    } else {
        let previous_end = (offsets[j - 1] as int) + toks[j - 1]@.len();
        if i >= previous_end {
            assert(trivia(s, previous_end, offsets[j] as int, false));
            assert(in_gap_before(s, toks, offsets, j, i));
            assert(a < j && j <= j && in_gap_before(s, toks, offsets, j, i));
        } else {
            assert(span_start(offsets, a) <= i);
            assert(i < span_end(offsets, toks, j - 1));
            lemma_span_member(s, toks, offsets, a, j - 1, i);
        }
    }
}

/// L-span-partition: every byte of the span is a token or permitted trivia.
pub proof fn lemma_span_partition(
    s: Seq<u8>,
    toks: Seq<&[u8]>,
    offsets: Seq<usize>,
    a: int,
    b: int,
)
    requires
        decomposes_at(s, toks, offsets),
        0 <= a <= b < toks.len(),
    ensures
        span_partition(s, toks, offsets, a, b),
{
    assert forall|i: int| span_contains(offsets, toks, a, b, i) implies span_member(
        s,
        toks,
        offsets,
        a,
        b,
        i,
    ) by {
        lemma_span_member(s, toks, offsets, a, b, i);
    };
}

/// The baseline's package group is tokens 0..=1, spanning `[0, 13)`.
pub proof fn witness_baseline_package_span(toks: Seq<&[u8]>)
    requires
        toks.len() == baseline_tokens().len(),
        forall|j: int| 0 <= j < toks.len() ==> #[trigger] toks[j]@ =~= baseline_tokens()[j],
    ensures
        decomposes_at(baseline_src(), toks, baseline_offsets()),
        span_bounded_at(baseline_src(), toks, baseline_offsets(), 0, 1),
        span_start(baseline_offsets(), 0) == 0,
        span_end(baseline_offsets(), toks, 1) == 13,
{
    lemma_baseline_accepts();
    lemma_decomposes_seq_to_slices(baseline_src(), toks, baseline_tokens(), baseline_offsets());
    assert(baseline_offsets()[0] == 0usize) by (compute);
    assert(baseline_offsets()[1] == 8usize) by (compute);
    assert(toks[1]@ =~= baseline_tokens()[1]);
    assert(baseline_tokens()[1].len() == 5) by (compute);
    assert(toks[1]@.len() == 5);
    assert(baseline_src().len() == 146) by (compute);
    lemma_span_bounds(baseline_src(), toks, baseline_offsets(), 0, 1);
    assert(span_start(baseline_offsets(), 0) == 0);
    assert(span_end(baseline_offsets(), toks, 1) == 13);
}

/// The baseline's rule group 8..=17 spans `[55, 145)` and contains the atom
/// group 11..=13 spanning `[70, 115)`.
#[verifier::rlimit(240)]
pub proof fn witness_baseline_rule_nesting(toks: Seq<&[u8]>)
    requires
        toks.len() == baseline_tokens().len(),
        forall|j: int| 0 <= j < toks.len() ==> #[trigger] toks[j]@ =~= baseline_tokens()[j],
    ensures
        decomposes_at(baseline_src(), toks, baseline_offsets()),
        span_start(baseline_offsets(), 8) == 55,
        span_end(baseline_offsets(), toks, 17) == 145,
        span_start(baseline_offsets(), 11) == 70,
        span_end(baseline_offsets(), toks, 13) == 115,
        span_start(baseline_offsets(), 8) <= span_start(baseline_offsets(), 11),
        span_end(baseline_offsets(), toks, 13) <= span_end(baseline_offsets(), toks, 17),
{
    lemma_baseline_accepts();
    lemma_decomposes_seq_to_slices(baseline_src(), toks, baseline_tokens(), baseline_offsets());
    assert(baseline_offsets()[8] == 55usize) by (compute);
    assert(baseline_offsets()[11] == 70usize) by (compute);
    assert(baseline_offsets()[13] == 94usize) by (compute);
    assert(baseline_offsets()[17] == 144usize) by (compute);
    assert(toks[13]@ =~= baseline_tokens()[13]);
    assert(toks[17]@ =~= baseline_tokens()[17]);
    assert(baseline_tokens()[13].len() == 21) by (compute);
    assert(baseline_tokens()[17].len() == 1) by (compute);
    assert(toks[13]@.len() == 21);
    assert(toks[17]@.len() == 1);
    lemma_span_nesting(baseline_src(), toks, baseline_offsets(), 8, 11, 13, 17);
    assert(span_start(baseline_offsets(), 8) == 55);
    assert(span_end(baseline_offsets(), toks, 17) == 145);
    assert(span_start(baseline_offsets(), 11) == 70);
    assert(span_end(baseline_offsets(), toks, 13) == 115);
}

/// The baseline's sibling atoms 11..=13 and 14..=16 span `[70, 115)` and
/// `[120, 143)`, in that order.
pub proof fn witness_baseline_sibling_atoms(toks: Seq<&[u8]>)
    requires
        toks.len() == baseline_tokens().len(),
        forall|j: int| 0 <= j < toks.len() ==> #[trigger] toks[j]@ =~= baseline_tokens()[j],
    ensures
        decomposes_at(baseline_src(), toks, baseline_offsets()),
        span_end(baseline_offsets(), toks, 13) == 115,
        span_start(baseline_offsets(), 14) == 120,
        span_end(baseline_offsets(), toks, 16) == 143,
        span_end(baseline_offsets(), toks, 13) < span_start(baseline_offsets(), 14),
{
    lemma_baseline_accepts();
    lemma_decomposes_seq_to_slices(baseline_src(), toks, baseline_tokens(), baseline_offsets());
    assert(baseline_offsets()[13] == 94usize) by (compute);
    assert(baseline_offsets()[14] == 120usize) by (compute);
    assert(baseline_offsets()[16] == 136usize) by (compute);
    assert(toks[13]@ =~= baseline_tokens()[13]);
    assert(toks[16]@ =~= baseline_tokens()[16]);
    assert(baseline_tokens()[13].len() == 21) by (compute);
    assert(baseline_tokens()[16].len() == 7) by (compute);
    assert(toks[13]@.len() == 21);
    assert(toks[16]@.len() == 7);
    lemma_span_order(baseline_src(), toks, baseline_offsets(), 11, 13, 14, 16);
    assert(span_end(baseline_offsets(), toks, 13) == 115);
    assert(span_start(baseline_offsets(), 14) == 120);
    assert(span_end(baseline_offsets(), toks, 16) == 143);
}

} // verus!
