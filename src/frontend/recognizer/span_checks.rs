//! Run-time checks for the token and flag lists passed to the verified span
//! wrapper.
//!
//! The wrapper refuses a malformed token or flag list before running the
//! kernel: the two lists must have equal length, and every token must be
//! non-empty, printable ASCII, and free of `#`. These checks are executable
//! code compiled by Cargo and verified by Verus through `#[path]`, like the
//! kernel and span modules they serve.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::admission_spans::*;

verus! {

/// Whether `token` is non-empty and every byte is printable ASCII and not `#`.
pub(super) fn check_token(token: &[u8]) -> (r: bool)
    ensures
        r ==> token_permitted(token),
{
    if token.is_empty() {
        return false;
    }
    proof {
        assert(token@.len() == token.len() as int);
        assert(token@.len() > 0);
    }
    let mut i = 0;
    while i < token.len()
        invariant
            i <= token@.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] permitted_token_byte(token@[k]),
        decreases token@.len() - i,
    {
        let byte = *vstd::slice::slice_index_get(token, i);
        let permitted = (0x20..=0x7e).contains(&byte) && byte != b'#';
        if !permitted {
            return false;
        }
        proof {
            assert(permitted_token_byte(byte));
            assert(byte == token@[i as int]);
        }
        i += 1;
    }
    proof {
        assert forall|k: int| 0 <= k < token@.len() implies permitted_token_byte(token@[k]) by {
            assert(0 <= k < i);
        };
        assert(token_permitted(token));
    }
    true
}

/// Check that `toks` and `needs_newline` have equal length and every token is
/// permitted.
pub(super) fn check_tokens(toks: &[&[u8]], needs_newline: &[bool]) -> (r: bool)
    ensures
        r ==> {
            &&& toks@.len() == needs_newline@.len()
            &&& tokens_permitted(toks@)
        },
{
    if toks.len() != needs_newline.len() {
        return false;
    }
    proof {
        assert(toks.len() as int == toks@.len());
        assert(needs_newline.len() as int == needs_newline@.len());
    }
    let mut j = 0;
    while j < toks.len()
        invariant
            j <= toks@.len(),
            forall|k: int| 0 <= k < j ==> #[trigger] token_permitted(toks@[k]),
        decreases toks@.len() - j,
    {
        let token = *vstd::slice::slice_index_get(toks, j);
        proof {
            assert(token == toks@[j as int]);
            assert(token@ == toks@[j as int]@);
        }
        if !check_token(token) {
            return false;
        }
        proof {
            assert(token_permitted(token));
            assert(token_permitted(toks@[j as int]));
            assert forall|k: int| 0 <= k < j + 1 implies #[trigger] token_permitted(toks@[k]) by {
                if k < j {
                } else {
                    assert(k == j as int);
                }
            };
        }
        j += 1;
    }
    proof {
        assert(tokens_permitted(toks@));
    }
    true
}

} // verus!
