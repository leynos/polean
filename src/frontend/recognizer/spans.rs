//! The verified span derivation for an admitted source.
//!
//! The kernel in [`super::kernel`] proves that an accepted source is exactly
//! the canonical tokens separated by permitted trivia and reports each token's
//! start offset. This module turns those offsets into the byte spans of token
//! groups: the package clause, the import, the default rule, each rule, and
//! each atom. It is written inside `verus!`, so the executable span arithmetic
//! and the wrapper that calls the kernel are the code Verus verifies.
//!
//! Two contracts matter. [`spans`] is pure arithmetic over offsets and tokens:
//! it returns `Some` exactly when the token lists have equal length and every
//! group names an in-bounds token range whose end fits a `usize`, and on `Some`
//! each result pair is the group's span. [`recognize_with_spans`] checks the
//! token list's shape and bytes at run time, runs the kernel, derives the
//! spans, and is proved to return only spans that are bounded in the source,
//! ordered for sibling groups, nested for containing groups, and composed of
//! the group's tokens and the trivia between them. The same call carries the
//! existing no-metadata and no-hidden-byte conclusions, so those consequences
//! hold of the shipped admission path rather than only of an unused lemma.
//!
//! The module knows no profile and no IR. It says nothing about whether the
//! tokens mean what Polean's IR says, and nothing about any runtime.

use vstd::prelude::*;

// The specification, the lemmas, and the span lemmas exist only for the
// verifier. Under plain `rustc` the `verus!` macro erases every ghost item, so
// compiling the imports would leave them unused and `-D warnings` would fail.
#[cfg(verus_keep_ghost)]
use super::admission_spans::*;
#[cfg(verus_keep_ghost)]
use super::kernel::lemmas::*;
#[cfg(verus_keep_ghost)]
use super::kernel::spec::*;
use super::{recognize, span_checks::check_tokens};

/// The token offsets and the derived span pairs of the supplied groups.
pub(super) type RecognizedSpans = (Vec<usize>, Vec<(usize, usize)>);

verus! {

broadcast use vstd::seq::group_seq_axioms;

/// A group of consecutive canonical tokens whose span is one construct.
///
/// The indices are inclusive: a package clause is tokens `0..=1`, a rule is
/// its header and body through the closing brace, and an atom is its three
/// tokens. A group names token indices only; it holds no source text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    /// The index of the group's first token.
    pub first: usize,
    /// The index of the group's last token, inclusive.
    pub last: usize,
}

/// Derive the span of each token group from the kernel's token offsets.
///
/// The arithmetic is pure: it returns `Some` if and only if `offsets` and
/// `toks` have equal length and every group satisfies `first <= last < |toks|`
/// with `offsets[last] + |toks[last]|` not overflowing. On `Some`, the result
/// has one pair per group and each pair is the group's specification
/// [`span_of`].
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the verified span loop and its proof blocks are one assurance unit"
)]
pub fn spans(offsets: &[usize], toks: &[&[u8]], groups: &[Group]) -> (r: Option<Vec<(usize, usize)>>)
    ensures
        r is Some <==> groups_fit(offsets@, toks@, groups@),
        r is Some ==> pairs_correct(offsets@, toks@, groups@, r->Some_0@),
{
    if offsets.len() != toks.len() {
        proof {
            assert(offsets@.len() == offsets.len() as int);
            assert(toks@.len() == toks.len() as int);
            assert(offsets@.len() != toks@.len());
            assert(!groups_fit(offsets@, toks@, groups@));
        }
        return None;
    }
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut index = 0;
    while index < groups.len()
        invariant
            index <= groups@.len(),
            out@.len() == index,
            offsets@.len() == toks@.len(),
            forall|g: int| 0 <= g < index ==> {
                &&& group_fits(offsets@, toks@, groups@[g])
                &&& out@[g].0 as int == span_start(offsets@, groups@[g].first as int)
                &&& out@[g].1 as int == span_end(offsets@, toks@, groups@[g].last as int)
            },
        decreases groups@.len() - index,
    {
        let group = *vstd::slice::slice_index_get(groups, index);
        proof {
            assert(group == groups@[index as int]);
        }
        let indices_fit = group.first < offsets.len()
            && group.last < offsets.len()
            && group.last < toks.len();
        if !indices_fit {
            proof {
                assert(
                    group.first >= offsets.len()
                        || group.last >= offsets.len()
                        || group.last >= toks.len()
                );
                assert(!group_fits(offsets@, toks@, groups@[index as int]));
                assert(!groups_fit(offsets@, toks@, groups@));
            }
            return None;
        }
        if group.first > group.last {
            proof {
                assert(!group_fits(offsets@, toks@, groups@[index as int]));
                assert(!groups_fit(offsets@, toks@, groups@));
            }
            return None;
        }
        proof {
            assert(group.last < toks@.len());
            assert(group.last < offsets@.len());
            assert(group.first <= group.last);
            assert(group.first < toks@.len());
            assert(group.first < offsets@.len());
        }
        let start = *vstd::slice::slice_index_get(offsets, group.first);
        let base = *vstd::slice::slice_index_get(offsets, group.last);
        let token = *vstd::slice::slice_index_get(toks, group.last);
        proof {
            assert(start == offsets@[group.first as int]);
            assert(base == offsets@[group.last as int]);
            assert(token == toks@[group.last as int]);
            assert(token@ == toks@[group.last as int]@);
            assert(token.len() == token@.len());
            assert(token.len() == toks@[group.last as int]@.len());
        }
        let Some(end) = base.checked_add(token.len()) else {
            proof {
                assert(base as int + token.len() as int > usize::MAX as int);
                assert(base as int == offsets@[group.last as int] as int);
                assert(token.len() as int == toks@[group.last as int]@.len());
                assert(!group_fits(offsets@, toks@, group));
                assert(!group_fits(offsets@, toks@, groups@[index as int]));
                assert(!groups_fit(offsets@, toks@, groups@));
            }
            return None;
        };
        proof {
            assert(end as int == base as int + token.len() as int);
            assert(end as int == span_end(offsets@, toks@, group.last as int));
            assert(group_fits(offsets@, toks@, group));
        }
        out.push((start, end));
        proof {
            assert(out@[index as int] == (start, end));
            assert(out@[index as int].0 as int == span_start(
                offsets@,
                groups@[index as int].first as int,
            ));
            assert(out@[index as int].1 as int == span_end(
                offsets@,
                toks@,
                groups@[index as int].last as int,
            ));
            assert forall|g: int| 0 <= g < index + 1 implies {
                &&& group_fits(offsets@, toks@, groups@[g])
                &&& out@[g].0 as int == span_start(offsets@, groups@[g].first as int)
                &&& out@[g].1 as int == span_end(offsets@, toks@, groups@[g].last as int)
            } by {
                if g < index {
                    let prior = out@.subrange(0, index as int);
                    assert(prior.len() == index as int);
                    assert(prior[g] == out@[g]);
                } else {
                    assert(g == index as int);
                }
            };
        }
        index += 1;
    }
    proof {
        assert(groups_fit(offsets@, toks@, groups@));
        assert(pairs_correct(offsets@, toks@, groups@, out@));
    }
    Some(out)
}

/// Why [`recognize_with_spans`] refused a source.
///
/// `Offset` is the kernel's refusal offset and goes to the classifier;
/// `Malformed` means the token list, flag list, or group list could not be
/// trusted, which the pipeline maps to `internal.inconsistency`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The kernel refused at this byte offset.
    Offset(usize),
    /// The token, flag, or group lists were malformed.
    Malformed,
}

/// Check the token list, run the kernel, and derive the group spans.
///
/// The wrapper checks at run time that `toks` and `needs_newline` have equal
/// length and that every token is non-empty, printable ASCII, and free of `#`.
/// If it returns `Ok`, the offsets decompose `src` into `toks`, every returned
/// span is bounded in `src`, sibling groups are ordered, nested groups are
/// nested, every span partitions into its tokens and permitted trivia, no byte
/// begins a metadata annotation, and every byte of the source is permitted.
///
/// # Errors
///
/// Returns [`Refusal::Offset`] with the kernel's stop offset, or
/// [`Refusal::Malformed`] for a malformed token, flag, or group list.
#[expect(
    clippy::too_many_lines,
    reason = "the verified wrapper, its proof obligations, and its dispatch are one assurance unit"
)]
pub fn recognize_with_spans(
    src: &[u8],
    toks: &[&[u8]],
    needs_newline: &[bool],
    groups: &[Group],
) -> (r: Result<RecognizedSpans, Refusal>)
    ensures
        match r {
            Ok((offsets, pairs)) => {
                &&& decomposes_at(src@, toks@, offsets@)
                &&& pairs@.len() == groups@.len()
                &&& forall|g: int| 0 <= g < groups@.len() ==> {
                    &&& group_fits(offsets@, toks@, groups@[g])
                    &&& pairs@[g].0 as int == span_start(offsets@, groups@[g].first as int)
                    &&& pairs@[g].1 as int == span_end(
                        offsets@,
                        toks@,
                        groups@[g].last as int,
                    )
                    &&& span_bounded_at(
                        src@,
                        toks@,
                        offsets@,
                        groups@[g].first as int,
                        groups@[g].last as int,
                    )
                    &&& span_partition(
                        src@,
                        toks@,
                        offsets@,
                        groups@[g].first as int,
                        groups@[g].last as int,
                    )
                }
                &&& forall|g1: int, g2: int| 0 <= g1 < groups@.len() && 0 <= g2
                    < groups@.len() ==> span_ordered(toks@, offsets@, groups@[g1], groups@[g2])
                &&& forall|g1: int, g2: int| 0 <= g1 < groups@.len() && 0 <= g2
                    < groups@.len() ==> span_nested(toks@, offsets@, groups@[g2], groups@[g1])
                &&& no_metadata_annotation(src@)
                &&& permitted_range(src@, 0, src@.len() as int)
            },
            Err(_) => true,
        },
{
    if !check_tokens(toks, needs_newline) {
        return Err(Refusal::Malformed);
    }
    proof {
        assert(toks@.len() == needs_newline@.len());
        assert(tokens_permitted(toks@));
        assert(toks.len() as int == toks@.len());
        assert(needs_newline.len() as int == needs_newline@.len());
        assert forall|k: int| 0 <= k < toks@.len() implies #[trigger] toks@[k]@.len() > 0 by {
            assert(token_permitted(toks@[k]));
        };
    }
    match recognize(src, toks, needs_newline) {
        Err(stop) => Err(Refusal::Offset(stop)),
        Ok(offsets) => {
            proof {
                assert(decomposes_at(src@, toks@, offsets@));
                assert(offsets@.len() == toks@.len());
            }
            let Some(pairs) = spans(&offsets, toks, groups) else {
                return Err(Refusal::Malformed);
            };
            proof {
                assert(pairs_correct(offsets@, toks@, groups@, pairs@));
                assert forall|k: int, i: int| 0 <= k < toks@.len() && 0 <= i < toks@[k]@.len()
                    implies 0x20 <= toks@[k]@[i] && toks@[k]@[i] <= 0x7e && toks@[k]@[i]
                    != b'#' by {
                    assert(token_permitted(toks@[k]));
                    assert(permitted_token_byte(toks@[k]@[i]));
                };
                lemma_no_metadata_outside_tokens(src@, toks@, offsets@);
                lemma_no_hidden_bytes(src@, toks@, offsets@);
                assert forall|g: int| 0 <= g < groups@.len() implies span_bounded_at(
                    src@,
                    toks@,
                    offsets@,
                    groups@[g].first as int,
                    groups@[g].last as int,
                ) && span_partition(
                    src@,
                    toks@,
                    offsets@,
                    groups@[g].first as int,
                    groups@[g].last as int,
                ) by {
                    assert(group_fits(offsets@, toks@, groups@[g]));
                    assert(0 <= (groups@[g].first as int));
                    assert((groups@[g].first as int) <= (groups@[g].last as int));
                    assert((groups@[g].last as int) < toks@.len());
                    lemma_span_bounds(
                        src@,
                        toks@,
                        offsets@,
                        groups@[g].first as int,
                        groups@[g].last as int,
                    );
                    lemma_span_partition(
                        src@,
                        toks@,
                        offsets@,
                        groups@[g].first as int,
                        groups@[g].last as int,
                    );
                };
                assert forall|g1: int, g2: int| 0 <= g1 < groups@.len() && 0 <= g2
                    < groups@.len() implies span_ordered(
                    toks@,
                    offsets@,
                    groups@[g1],
                    groups@[g2],
                ) by {
                    assert(group_fits(offsets@, toks@, groups@[g1]));
                    assert(group_fits(offsets@, toks@, groups@[g2]));
                    if groups@[g1].last < groups@[g2].first {
                        lemma_span_order(
                            src@,
                            toks@,
                            offsets@,
                            groups@[g1].first as int,
                            groups@[g1].last as int,
                            groups@[g2].first as int,
                            groups@[g2].last as int,
                        );
                    }
                };
                assert forall|g1: int, g2: int| 0 <= g1 < groups@.len() && 0 <= g2
                    < groups@.len() implies span_nested(
                    toks@,
                    offsets@,
                    groups@[g2],
                    groups@[g1],
                ) by {
                    assert(group_fits(offsets@, toks@, groups@[g1]));
                    assert(group_fits(offsets@, toks@, groups@[g2]));
                    if groups@[g2].first <= groups@[g1].first
                        && groups@[g1].last <= groups@[g2].last
                    {
                        lemma_span_nesting(
                            src@,
                            toks@,
                            offsets@,
                            groups@[g2].first as int,
                            groups@[g1].first as int,
                            groups@[g1].last as int,
                            groups@[g2].last as int,
                        );
                    }
                };
                assert(no_metadata_annotation(src@));
                assert(permitted_range(src@, 0, src@.len() as int));
            }
            Ok((offsets, pairs))
        },
    }
}

} // verus!
