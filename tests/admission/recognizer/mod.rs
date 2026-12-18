//! The spike harness around the production canonical-token recognizer.
//!
//! The verified kernel, the independent witness, and the refusal classifier
//! live in `polean::frontend::recognizer`. This module keeps the spike's token
//! renderer and lexer cross-check, and wraps the production items in the two
//! shapes the remaining spike harness expects: [`check`] still turns a
//! rendering failure into [`Refusal::Harness`], and [`rejection`] adapts the
//! production [`Rejection`] into the harness's own rejection type.

use crate::{admission::Rejection, corpus::Profile};

#[cfg(test)]
mod faults;
mod lexer;
mod render;
#[cfg(test)]
mod tests;

pub use lexer::cross_check;
pub use render::{Tokens, canonical_tokens};

/// Why the recognizer did not accept an admitted module.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// Recognition stopped at this byte offset.
    Offset(usize),
    /// The profile or the rule list cannot be rendered. Admission fails closed.
    Harness(String),
}

/// Recognize one admitted rule list in the source it came from.
///
/// # Errors
///
/// Returns [`Refusal::Offset`] when the source is not the canonical token
/// sequence, or [`Refusal::Harness`] when the rule list cannot be rendered.
pub fn check(profile: &Profile, source: &str, ir: &[Vec<String>]) -> Result<Vec<usize>, Refusal> {
    let tokens = canonical_tokens(profile, ir).map_err(Refusal::Harness)?;
    let bytes = tokens.bytes();
    polean::frontend::recognizer::recognize(source.as_bytes(), &bytes, &tokens.needs_newline)
        .map_err(Refusal::Offset)
}

/// The rejection a recognizer refusal reports in the spike harness.
#[must_use]
pub fn rejection(source: &str, offset: usize) -> Rejection {
    Rejection::from_production(polean::frontend::recognizer::classify(source, offset))
}
