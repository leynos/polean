//! The seeded kernel faults the witness must catch.
//!
//! Each fault is a real function with the kernel's signature that omits one
//! rule, or takes the same shortcut a kernel without that rule would take. The
//! harness runs it on a source it accepts and asks the witness about the real
//! source, so a witness that merely repeats the kernel's loop cannot catch
//! them.

use polean::frontend::{
    recognizer::{METADATA, WitnessFault, confirm, recognize},
    tenant_write::Tokens,
};

use super::tests::{one_literal, same_tenant_ir, tokens_for};

/// The source, tokens, and line-feed flags a seeded kernel runs on.
#[derive(Clone, Copy)]
struct Candidate<'a> {
    /// The submitted source bytes.
    source: &'a [u8],
    /// The canonical tokens the kernel must locate.
    tokens: &'a [&'a [u8]],
    /// The line-feed requirement before each token.
    flags: &'a [bool],
}

/// The kernel signature the harness injects.
type Kernel = for<'a> fn(Candidate<'a>) -> Result<Vec<usize>, usize>;

/// A seeded kernel, named for the rule it omits.
#[derive(Clone, Copy)]
struct Faulty(Kernel);

/// Source text wrapped so the harness does not pass bare strings around.
struct Text(String);

/// The source, tokens, and flags for one seeded-kernel test.
struct RefusalCase {
    /// The submitted source text.
    source: Text,
    /// The canonical tokens in order.
    tokens: Vec<&'static [u8]>,
    /// The line-feed requirement before each token.
    flags: Vec<bool>,
}

impl RefusalCase {
    /// Build a case from the canonical tokens of one policy.
    fn from_tokens(tokens: &Tokens, source: Text) -> Self {
        Self {
            source,
            tokens: tokens.bytes(),
            flags: tokens.needs_newline().to_vec(),
        }
    }

    /// Run `kernel` and require the witness to refuse its offsets.
    fn fault(&self, kernel: Faulty) -> WitnessFault {
        let input = Candidate {
            source: self.source.0.as_bytes(),
            tokens: &self.tokens,
            flags: &self.flags,
        };
        let offsets = match (kernel.0)(input) {
            Ok(offsets) => offsets,
            Err(at) => panic!("the faulty kernel must recognise the source, stopped at {at}"),
        };
        match confirm(input.source, input.tokens, input.flags, &offsets) {
            Ok(()) => panic!("the witness accepted offsets from a faulty kernel"),
            Err(fault) => fault,
        }
    }
}

/// Offset-preserving rewrites for the seeded kernels.
struct Raw<'a>(&'a [u8]);

impl Raw<'_> {
    /// Mask the last byte of each reserved marker.
    fn without_metadata(self) -> Vec<u8> {
        let mut masked = self.0.to_vec();
        let ends = masked.iter_mut().skip(METADATA.len().saturating_sub(1));
        for (window, last) in self.0.windows(METADATA.len()).zip(ends) {
            if window == METADATA {
                *last = b'X';
            }
        }
        masked
    }

    /// Blank from each hash to the next whitespace.
    fn short_comments(self) -> Vec<u8> {
        let mut blanked = self.0.to_vec();
        for word in blanked.split_mut(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r')) {
            for byte in word.iter_mut().skip_while(|byte| **byte != b'#') {
                *byte = b' ';
            }
        }
        blanked
    }

    /// Keep CRLF intact, even when preceded by a bare carriage return.
    fn without_bare_carriage_returns(self) -> Vec<u8> {
        let mut rewritten = self.0.to_vec();
        for (at, byte) in rewritten.iter_mut().enumerate() {
            if *byte == b'\r' && self.0.get(at.saturating_add(1)) != Some(&b'\n') {
                *byte = b'\n';
            }
        }
        rewritten
    }
}

/// A kernel that does not scan comment bodies for `METADATA`.
fn skips_the_metadata_rule(input: Candidate<'_>) -> Result<Vec<usize>, usize> {
    recognize(
        &Raw(input.source).without_metadata(),
        input.tokens,
        input.flags,
    )
}

/// A kernel that treats a comment as ending at the next whitespace, so a token
/// may follow a comment on the same line.
fn lets_a_token_follow_a_comment(input: Candidate<'_>) -> Result<Vec<usize>, usize> {
    recognize(
        &Raw(input.source).short_comments(),
        input.tokens,
        input.flags,
    )
}

/// A kernel without the non-empty-gap rule: it searches for each token at or
/// after the cursor, so two adjacent tokens are accepted.
fn accepts_empty_trivia(input: Candidate<'_>) -> Result<Vec<usize>, usize> {
    let mut at = 0_usize;
    let mut offsets = Vec::with_capacity(input.tokens.len());
    for (index, token) in input.tokens.iter().enumerate() {
        if token.is_empty() {
            return Err(at);
        }
        let tail = input.source.get(at..).unwrap_or_default();
        let start = tail
            .windows(token.len())
            .position(|bytes| bytes == *token)
            .ok_or(at)?;
        let offset = at.saturating_add(start);
        if input.flags.get(index).copied().unwrap_or(false)
            && !input
                .source
                .get(at..offset)
                .unwrap_or_default()
                .contains(&b'\n')
        {
            return Err(offset);
        }
        offsets.push(offset);
        at = offset.saturating_add(token.len());
    }
    Ok(offsets)
}

/// A kernel that treats a bare carriage return as a line feed.
fn accepts_a_bare_carriage_return(input: Candidate<'_>) -> Result<Vec<usize>, usize> {
    recognize(
        &Raw(input.source).without_bare_carriage_returns(),
        input.tokens,
        input.flags,
    )
}

#[test]
fn a_kernel_that_skips_the_metadata_rule_is_caught() {
    let case = RefusalCase::from_tokens(
        &tokens_for(&same_tenant_ir()),
        Text(one_literal("# METADATA note")),
    );
    let fault = case.fault(Faulty(skips_the_metadata_rule));
    assert_eq!(
        fault,
        WitnessFault::MetadataComment,
        "the witness must name the metadata rule"
    );
}

#[test]
fn a_kernel_that_lets_a_token_follow_a_comment_is_caught() {
    let source = "package #c authz\nimport rego.v1\n\ndefault allow := false\n\nallow if {\n    \
                  input.subject.tenant == input.resource.tenant\n}\n";
    let case = RefusalCase::from_tokens(&tokens_for(&same_tenant_ir()), Text(source.to_owned()));
    let fault = case.fault(Faulty(lets_a_token_follow_a_comment));
    assert_eq!(
        fault,
        WitnessFault::CommentLineFeed,
        "the witness must name the comment rule, got: {fault}"
    );
}

#[test]
fn a_kernel_that_accepts_empty_trivia_is_caught() {
    let case = RefusalCase {
        source: Text("packageauthz".to_owned()),
        tokens: vec![&b"package"[..], &b"authz"[..]],
        flags: vec![false, false],
    };
    let fault = case.fault(Faulty(accepts_empty_trivia));
    assert_eq!(
        fault,
        WitnessFault::EmptyGap,
        "the witness must name the empty gap, got: {fault}"
    );
}

#[test]
fn a_kernel_that_accepts_a_bare_carriage_return_is_caught() {
    let source = one_literal("# admission test").replacen("package ", "package\r ", 1);
    let case = RefusalCase::from_tokens(&tokens_for(&same_tenant_ir()), Text(source));
    let fault = case.fault(Faulty(accepts_a_bare_carriage_return));
    assert_eq!(
        fault,
        WitnessFault::GapByte,
        "the witness must name the bare carriage return, got: {fault}"
    );
}

#[test]
fn witness_distinguishes_invalid_placements() {
    use WitnessFault as F;

    let tokens: &[&[u8]] = &[b"a", b"b"];
    let flags = &[false, true];
    let offsets = &[0, 2];
    let source = b"a\nb";
    assert_eq!(confirm(source, tokens, flags, offsets), Ok(()));
    assert_eq!(confirm(source, tokens, &[], offsets), Err(F::Shape));
    assert_eq!(confirm(source, tokens, flags, &[0]), Err(F::Shape));
    assert_eq!(
        confirm(source, &[b"a", b""], flags, offsets),
        Err(F::EmptyToken)
    );
    assert_eq!(confirm(source, tokens, flags, &[0, 0]), Err(F::Overlap));
    assert_eq!(confirm(source, tokens, flags, &[0, 4]), Err(F::GapRange));
    assert_eq!(
        confirm(b"a b", tokens, flags, offsets),
        Err(F::MissingLineFeed)
    );
    assert_eq!(
        confirm(b"a#\0\nb", tokens, flags, &[0, 4]),
        Err(F::CommentByte)
    );
    assert_eq!(
        confirm(b"a\nc", tokens, flags, offsets),
        Err(F::TokenMismatch)
    );
}
