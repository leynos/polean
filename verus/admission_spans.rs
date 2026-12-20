//! The proof modules for the verified span derivation.
//!
//! The specification defines group validity, span bounds, sibling order,
//! nesting, and the span partition. The five span lemmas lift the kernel's
//! decomposition predicate to the byte spans of token groups, and the witness
//! lemmas instantiate the concrete baseline ranges. The executable span
//! arithmetic and the wrapper contract are proved in
//! `src/frontend/recognizer/spans.rs`.
//!
//! The proof is split into child modules so each stays below the repository's
//! Rust module length limit: `spec` holds the specifications, `lemmas` the
//! general lemmas, and `witnesses` the concrete baseline witnesses.

// The proof root includes this file with `#[path = "admission_spans.rs"]`,
// which resolves child module paths against `verus/`, so each path is spelled
// out here.
#[path = "admission_spans/spec.rs"]
mod spec;
#[path = "admission_spans/lemmas.rs"]
mod lemmas;
#[path = "admission_spans/witnesses.rs"]
mod witnesses;

#[cfg(verus_keep_ghost)]
pub use self::lemmas::*;
#[cfg(verus_keep_ghost)]
pub use self::spec::*;
#[cfg(verus_keep_ghost)]
pub use self::witnesses::*;
