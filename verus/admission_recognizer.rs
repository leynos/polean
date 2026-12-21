//! The Verus proof entry point for the admission recognizer kernel and spans.
//!
//! The kernel, the token checks, and the span module are written once, in
//! `src/frontend/recognizer/`, and pulled in here with `#[path]`. Cargo compiles
//! the same files as library code, so the executed kernel and span wrapper and
//! the verified ones cannot drift. The specification is
//! `verus/admission_spec.rs`, and the lemma files are
//! `verus/admission_lemmas.rs` and `verus/admission_spans.rs`, whose child
//! modules `spec`, `lemmas`, and `witnesses` hold the span proof.
//!
//! Run `make verus` after `make install-verus`. The proof is an on-demand
//! target: it is not part of `make all` or the pull-request gate.

#[path = "../src/frontend/recognizer/kernel/mod.rs"]
mod kernel;

#[path = "../src/frontend/recognizer/span_checks.rs"]
mod span_checks;

#[path = "../src/frontend/recognizer/spans.rs"]
mod spans;

#[path = "admission_spans.rs"]
mod admission_spans;

use kernel::recognize;

fn main() {}
