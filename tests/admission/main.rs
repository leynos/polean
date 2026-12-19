//! The 1.2.2 admission fixture corpus and its test harness.
//!
//! One integration binary holds every module so that the pinned frontend is
//! linked once and so that modules used by a single test do not become
//! `dead_code` under the denied-`allow` lint policy. The harness exercises
//! production admission in `polean::frontend::tenant_write` against the
//! committed corpus, the property generator, the mutation sweep, and the
//! behaviour scenarios.
//!
//! `compile_fail` guards the completeness promise the closed decoder is built
//! on.

mod ast_mutations;
mod ast_tests;
mod bdd;
mod compile_fail;
mod corpus;
mod frontend;
mod inventory;
mod layering;
mod observations;
mod properties;
mod recognizer;
mod source_map;
mod support;
