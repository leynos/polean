//! Admission for the frozen `polean.tenant-write.v0` profile.
//!
//! Admission is the conjunction of the closed decoder, the profile walk, and
//! the verified canonical-token recognizer. [`admit`] runs the pinned frontend
//! through `crate::frontend::parse_module_with`, decides whether the decoded
//! module is the profile's module, renders the policy it built as canonical
//! tokens, and requires the source to be those tokens separated only by
//! permitted trivia.
//!
//! An [`Admitted`] value says only that a source passed admission in this
//! process and holds the policy the walk built. It holds no source bytes and is
//! not bound to its source. Admission establishes profile membership, and
//! nothing about translated semantics, any runtime, or tenant isolation.

mod atoms;
mod body;
mod render;
mod tokens;
mod walk;

#[cfg(test)]
mod atoms_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod pipeline_tests;
#[cfg(test)]
mod walk_tests;

pub use render::{Tokens, canonical_tokens};

use crate::{
    frontend::{
        diagnostic::Rejection,
        parse_module_with,
        recognizer::{self, classify},
        regorus::{AstProvider, Pinned},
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admitted {
    /// The policy the walk built.
    policy: Policy,
}

impl Admitted {
    /// Wrap a policy the pipeline has already admitted.
    const fn new(policy: Policy) -> Self { Self { policy } }

    /// The admitted policy.
    #[must_use]
    pub const fn policy(&self) -> &Policy { &self.policy }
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
    let tokens = canonical_tokens(&policy);
    let bytes = tokens.bytes();
    recognizer::recognize(source.as_bytes(), &bytes, tokens.needs_newline())
        .map(|_| Admitted::new(policy))
        .map_err(|offset| classify(source.as_str(), offset))
}
