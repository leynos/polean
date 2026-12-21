//! Admission for the frozen `polean.tenant-write.v0` profile.
//!
//! Admission is the conjunction of the closed decoder, the profile walk, and
//! the verified canonical-token recognizer. [`admit`] runs the pinned frontend
//! through `crate::frontend::parse_module_with`, decides whether the decoded
//! module is the profile's module, renders the policy it built as canonical
//! tokens, and requires the source to be those tokens separated only by
//! permitted trivia.
//!
//! An [`Admitted`] value holds the policy the walk built and a [`SourceMap`] of
//! byte spans derived from the verified recognizer's token offsets. It holds no
//! source bytes and is not bound to its source. Admission establishes profile
//! membership, and nothing about translated semantics, any runtime, or tenant
//! isolation.

mod atoms;
mod body;
mod render;
mod source_map;
mod tokens;
mod walk;

#[cfg(test)]
mod atoms_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod pipeline_tests;
#[cfg(test)]
mod walk_tests;

pub use render::{Tokens, canonical_tokens};
pub use source_map::{RuleMap, SourceMap};

use crate::{
    frontend::{
        diagnostic::{ReasonCode, Rejection},
        parse_module_with,
        recognizer::{self, Refusal, classify, recognize_with_spans},
        regorus::{AstProvider, Pinned},
        span::{ByteSpan, SpanBasis},
    },
    ir::Policy,
    source::PolicySource,
};

/// A policy that passed admission in this process.
///
/// The only constructor is [`admit`] (and the crate-private seam it uses), so a
/// value cannot be minted from an invented AST. It is not bound to its source,
/// and it is not evidence that a requirement holds, that translation is
/// correct, or that any runtime agrees with the model.
///
/// ```compile_fail,E0451
/// use polean::frontend::tenant_write::Admitted;
/// fn forge(value: Admitted) -> Admitted {
///     let (policy, source_map) = value.into_parts();
///     Admitted { policy, source_map }
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admitted {
    /// The policy the walk built.
    policy: Policy,
    /// The source spans the verified recognizer derived for the policy.
    source_map: SourceMap,
}

impl Admitted {
    /// Wrap a policy the pipeline has already admitted and its source map.
    const fn new(policy: Policy, source_map: SourceMap) -> Self { Self { policy, source_map } }

    /// The admitted policy.
    #[must_use]
    pub const fn policy(&self) -> &Policy { &self.policy }

    /// The source map of the admitted policy.
    #[must_use]
    pub const fn source_map(&self) -> &SourceMap { &self.source_map }

    /// Consume the value into its policy and source map.
    #[must_use]
    pub fn into_parts(self) -> (Policy, SourceMap) { (self.policy, self.source_map) }
}

/// Decide whether `source` belongs to `polean.tenant-write.v0`.
///
/// # Errors
///
/// Returns the first [`Rejection`] from the pinned frontend, the closed
/// decoder, the profile walk, or the recognizer. The rejection contains only a
/// code, a span, and the span's basis, never source text.
///
/// # Examples
///
/// ```
/// use polean::{frontend::tenant_write::admit, source::PolicySource};
///
/// let source = PolicySource::from_bytes(
///     b"package authz\n\nimport rego.v1\n\ndefault allow := false\n\nallow if {\n\tinput.action == \"write\"\n}\n"
///         .to_vec(),
/// )
/// .expect("the source ingests");
/// let admitted = admit(&source).expect("the source is admitted");
/// assert_eq!(admitted.policy().rules().len(), 1, "one rule is admitted");
/// ```
pub fn admit(source: &PolicySource) -> Result<Admitted, Rejection> { admit_with(&Pinned, source) }

/// Run the admission pipeline with the given frontend provider.
///
/// # Errors
///
/// Returns the first [`Rejection`] from the provider, the decoder, the walk, or
/// the recognizer.
pub(crate) fn admit_with(
    provider: &impl AstProvider,
    source: &PolicySource,
) -> Result<Admitted, Rejection> {
    let module = parse_module_with(provider, source)?;
    let policy = walk::map(source.as_str(), &module)?;
    let layout = render::canonical_layout(&policy);
    let bytes = layout.tokens.bytes();
    let input = RecognizerInput {
        tokens: &bytes,
        needs_newline: layout.tokens.needs_newline(),
        groups: &layout.groups,
    };
    finish_admission(source, policy, input)
}

/// The rendered lists the verified recognizer consumes.
#[derive(Clone, Copy)]
struct RecognizerInput<'a> {
    /// The canonical token bytes, in order.
    tokens: &'a [&'a [u8]],
    /// Whether the gap before each token must contain a line feed.
    needs_newline: &'a [bool],
    /// The token groups whose spans are derived.
    groups: &'a [recognizer::Group],
}

/// Run the recognizer and source-map construction for a walked policy.
fn finish_admission(
    source: &PolicySource,
    policy: Policy,
    input: RecognizerInput<'_>,
) -> Result<Admitted, Rejection> {
    match recognize_with_spans(
        source.as_bytes(),
        input.tokens,
        input.needs_newline,
        input.groups,
    ) {
        Ok((_, pairs)) => source_map::build(source.as_str(), &policy, &pairs)
            .map(|map| Admitted::new(policy, map))
            .ok_or_else(|| internal_rejection(source)),
        Err(Refusal::Offset(offset)) => Err(classify(source.as_str(), offset)),
        Err(Refusal::Malformed) => Err(internal_rejection(source)),
    }
}

/// The rejection for a failure that indicates a defect in Polean rather than
/// a property of the source.
fn internal_rejection(source: &PolicySource) -> Rejection {
    Rejection::new(
        ReasonCode::InternalInconsistency,
        ByteSpan::whole(source.as_str()),
        SpanBasis::WholeSource,
    )
}
