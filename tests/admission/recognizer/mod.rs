//! The canonical-token recognizer harness.
//!
//! The verified kernel, the independent witness, and the refusal classifier
//! live in `polean::frontend::recognizer`. This module keeps the pinned
//! frontend's lexer cross-check (O7) and the tests over the production
//! recognizer and classifier.

mod lexer;

#[cfg(test)]
mod faults;
#[cfg(test)]
mod tests;

pub use lexer::cross_check;
