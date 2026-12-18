//! The 1.2.2 complete-module admission feasibility spike.
//!
//! One integration binary holds every module so that the pinned frontend is
//! linked once and so that modules used by a single test do not become
//! `dead_code` under the denied-`allow` lint policy. Nothing here is shipped:
//! the spike demonstrates whether the pinned frontend can enforce complete,
//! fail-closed admission of `polean.tenant-write.v0`, and 2.1.2 deletes or
//! promotes it.
//!
//! EP-M1 commits the fixture corpus, its manifest, and the observation of what
//! Regorus itself does with every fixture. EP-M2 promotes the closed decoder
//! and re-points the harnesses at `polean::frontend`; EP-M3 turns the
//! canonical-token recognizer into the production one. `compile_fail` guards
//! the completeness promise those walks are built on.

mod admission;
mod ast_mutations;
mod ast_tests;
mod bdd;
mod compile_fail;
mod corpus;
mod frontend;
mod inventory;
mod observations;
mod properties;
mod recognizer;
mod support;
