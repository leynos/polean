//! General lemmas for the verified span derivation.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::super::kernel::spec::*;
#[cfg(verus_keep_ghost)]
use super::spec::*;

verus! {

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

} // verus!
