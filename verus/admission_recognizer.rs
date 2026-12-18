//! The Verus proof entry point for the admission recognizer kernel.
//!
//! The kernel is written once, in `src/frontend/recognizer/kernel/`, and
//! pulled in here with `#[path]`. Cargo compiles the same files as library
//! code, so the executed kernel and the verified kernel cannot drift. The
//! specification is `verus/admission_spec.rs` and the proofs are
//! `verus/admission_lemmas.rs`; both are declared inside the kernel module.
//!
//! Run `make verus` after `make install-verus`. The proof is an on-demand
//! target: it is not part of `make all` or the pull-request gate.

#[path = "../src/frontend/recognizer/kernel/mod.rs"]
mod kernel;

fn main() {}