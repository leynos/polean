//! The Verus proof entry point for the tenant-write specification companion.
//!
//! This development is a **separate mathematical specification** of the same
//! contract Lean checks: recursive Boolean folds, quantified rule meaning, and
//! exact request abstraction over ghost types.
//!
//! It does not verify Lean, does not import the Lean modules, and is not accepted
//! by Lean. A green run here corroborates the contract; it cannot repair a red
//! Lean run, and neither language is evidence for the other. The types are
//! hand-authored rather than imported from the production encoder, so the two
//! languages cannot silently share one enum and one wrong table.
//!
//! There is no production Rust evaluator, request decoder, or runtime library
//! here. Every item is ghost code.

#[path = "policy_semantics_spec.rs"]
mod spec;
#[path = "policy_semantics_lemmas.rs"]
mod lemmas;
#[path = "policy_semantics_witnesses.rs"]
mod witnesses;

fn main() {}
