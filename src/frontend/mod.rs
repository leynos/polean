//! Polean's frontend and the admission of `polean.tenant-write.v0` sources.
//!
//! The frontend is the trusted boundary that turns policy bytes into Polean's
//! own types. It is promoted layer by layer from the 1.2.2 admission
//! feasibility spike:
//!
//! - [`span`] holds the half-open byte range a diagnostic reports and what that range rests on;
//! - [`diagnostic`] holds the closed stages, dispositions, reason codes, and the text-free
//!   [`Rejection`] value;
//! - [`ast`] holds the closed Polean tree for the pinned frontend's AST JSON and its decoder;
//! - [`recognizer`] holds the verified canonical-token kernel, its independent witness, and the
//!   refusal classifier;
//! - [`tenant_write`] holds the frozen `polean.tenant-write.v0` profile walk, the canonical
//!   renderer, and `tenant_write::admit`;
//! - `regorus` is the private seam that turns a policy source into that AST JSON with the pinned
//!   frontend.
//!
//! Admission establishes profile membership only. It is not a proof that a
//! model claim holds, that translation or policy equivalence is correct, that
//! any runtime agrees with the model, or that tenant isolation holds in any
//! system.

#[doc(hidden)]
pub mod ast;
pub mod diagnostic;
pub mod recognizer;
mod regorus;
pub mod span;
pub mod tenant_write;

#[cfg(test)]
mod diagnostic_tests;
#[cfg(test)]
mod regorus_tests;
#[cfg(test)]
mod span_tests;

use self::{
    diagnostic::{ReasonCode, Rejection},
    regorus::{AstProvider, FrontendFault, Pinned},
    span::{ByteSpan, SpanBasis},
};
use crate::source::PolicySource;

/// Parse `source` with the pinned frontend and decode its AST under the closed
/// tables.
///
/// This is not admission: no profile decision is made.
///
/// # Errors
///
/// Returns a rejection when the pinned frontend refuses the source, cannot
/// serialize its AST, or its AST JSON fails the closed decoder.
///
/// # Examples
///
/// ```
/// use polean::{frontend::parse_module, source::PolicySource};
///
/// let source = PolicySource::from_bytes(
///     b"package authz\n\nimport rego.v1\n\ndefault allow := false\n".to_vec(),
/// )
/// .expect("the source ingests");
/// let module = parse_module(&source).expect("the source parses and decodes");
/// assert_eq!(module.rules.len(), 1, "the default rule is kept");
/// ```
pub fn parse_module(source: &PolicySource) -> Result<ast::Module, Rejection> {
    parse_module_with(&Pinned, source)
}

/// Parse and decode `source` with the given frontend provider.
///
/// # Errors
///
/// Returns a rejection from the provider or from the closed decoder.
pub(crate) fn parse_module_with(
    provider: &impl AstProvider,
    source: &PolicySource,
) -> Result<ast::Module, Rejection> {
    let ast_json = provider
        .ast_json(source)
        .map_err(|fault| frontend_rejection(fault, source))?;
    ast::decode(source, &ast_json).map_err(decode_rejection)
}

/// Map a frontend refusal to a whole-source rejection.
fn frontend_rejection(fault: FrontendFault, source: &PolicySource) -> Rejection {
    let code = match fault {
        FrontendFault::Syntax => ReasonCode::ParseSyntax,
        FrontendFault::Number => ReasonCode::ParseNumber,
        FrontendFault::Serialize => ReasonCode::AstSerialize,
    };
    Rejection::new(
        code,
        ByteSpan::whole(source.as_str()),
        SpanBasis::WholeSource,
    )
}

/// Map a decoder fault to a rejection.
const fn decode_rejection(fault: ast::Fault) -> Rejection {
    Rejection::new(fault.code(), fault.span(), fault.basis())
}
