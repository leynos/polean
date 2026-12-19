//! The canonical-token recognizer: admission's second conjunct.
//!
//! The profile walk decides what the AST means; it cannot see what the AST
//! discards. A comment, a redundant parenthesis, a `;` separator, or an escaped
//! spelling of a registered atom is invisible by the time the walk runs, so the
//! recognizer compares the source's bytes with the tokens the walk's result
//! must have been written as.
//!
//! The kernel in the private `kernel` module is the verified part:
//! [`recognize`] takes tokens as byte slices and returns one start offset per
//! token, or the byte offset where recognition stopped. [`confirm`] is an
//! independent witness over those offsets, and [`classify`] turns a refusal
//! offset into a production [`Rejection`](crate::frontend::diagnostic::Rejection)
//! on a [`SpanBasis::Recognizer`](crate::frontend::span::SpanBasis::Recognizer)
//! basis. This module knows no profile and produces no IR, so a source it
//! accepts is still admitted only by the walk's own result.

mod classify;
mod kernel;
mod span_checks;
mod spans;
mod witness;

pub use classify::classify;
pub use kernel::{METADATA, baseline_is_recognised, recognize};
pub(crate) use spans::{Group, Refusal, recognize_with_spans};
pub use witness::{WitnessFault, confirm};

#[cfg(test)]
mod spans_tests;
