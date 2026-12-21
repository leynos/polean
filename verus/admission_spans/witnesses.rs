//! Baseline witnesses for the verified span derivation.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::super::kernel::lemmas::*;
#[cfg(verus_keep_ghost)]
use super::super::kernel::spec::*;
#[cfg(verus_keep_ghost)]
use super::lemmas::*;
#[cfg(verus_keep_ghost)]
use super::spec::*;

verus! {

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
