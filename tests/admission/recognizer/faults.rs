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

/// A byte offset into a source or comment.
#[derive(Clone, Copy)]
struct Cursor(usize);

/// Read-only source bytes for the seeded kernels' byte rewrites.
#[derive(Clone, Copy)]
struct Raw<'a>(&'a [u8]);

impl Raw<'_> {
    /// The source offsets where the reserved metadata marker starts.
    fn metadata_starts(self) -> Vec<usize> {
        let mut starts = Vec::new();
        for start in 0..self.0.len() {
            let end = start.saturating_add(METADATA.len());
            if self.0.get(start..end) == Some(METADATA) {
                starts.push(start);
            }
        }
        starts
    }

    /// A kernel that does not scan comment bodies for `METADATA`.
    fn without_metadata(self) -> Vec<u8> {
        let mut masked = self.0.to_vec();
        for start in self.metadata_starts() {
            Mutable(&mut masked).mask_metadata_last_byte(Cursor(start));
        }
        masked
    }

    /// Blank every comment up to its next whitespace, keeping every offset.
    fn short_comments(self) -> Vec<u8> {
        let mut blanked = self.0.to_vec();
        let mut at = Cursor(0);
        while let Some(&byte) = blanked.get(at.0) {
            at = if byte == b'#' {
                Mutable(&mut blanked).blank_to_whitespace(at)
            } else {
                Cursor(at.0.saturating_add(1))
            };
        }
        blanked
    }

    /// Rewrite every bare carriage return as a line feed, keeping every offset.
    fn without_bare_carriage_returns(self) -> Vec<u8> {
        let mut rewritten = self.0.to_vec();
        for at in 0..rewritten.len() {
            Mutable(&mut rewritten).rewrite_bare_carriage_return(Cursor(at));
        }
        rewritten
    }
}

/// Mutable source bytes for the seeded kernels' byte rewrites.
struct Mutable<'a>(&'a mut [u8]);

impl Mutable<'_> {
    /// Replace the last byte of a metadata marker at `start` with `X`.
    fn mask_metadata_last_byte(self, start: Cursor) {
        if let Some(slot) = start
            .0
            .checked_add(METADATA.len())
            .and_then(|end| end.checked_sub(1))
            .and_then(|last| self.0.get_mut(last))
        {
            *slot = b'X';
        }
    }

    /// Blank from `hash` to the next whitespace, returning that offset.
    fn blank_to_whitespace(self, hash: Cursor) -> Cursor {
        let mut at = hash.0;
        while let Some(&byte) = self.0.get(at) {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                return Cursor(at);
            }
            if let Some(slot) = self.0.get_mut(at) {
                *slot = b' ';
            }
            at = at.saturating_add(1);
        }
        Cursor(at)
    }

    /// Replace a bare carriage return at `at` with a line feed, keeping offsets.
    fn rewrite_bare_carriage_return(self, at: Cursor) {
        let pos = at.0;
        let bare =
            self.0.get(pos) == Some(&b'\r') && self.0.get(pos.saturating_add(1)) != Some(&b'\n');
        if !bare {
            return;
        }
        if let Some(slot) = self.0.get_mut(pos) {
            *slot = b'\n';
        }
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
        let tail = input.source.get(at..).unwrap_or_default();
        let mut found = None;
        for start in 0..tail.len() {
            let end = start.saturating_add(token.len());
            if tail.get(start..end) == Some(*token) {
                found = Some(at.saturating_add(start));
                break;
            }
        }
        let Some(offset) = found else {
            return Err(at);
        };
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
