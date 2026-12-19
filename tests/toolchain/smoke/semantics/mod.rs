//! Provisioned observations of the pinned Lean tenant-write semantics.
//!
//! These are the real-tool tests selected by `make lean-semantics` and by `make
//! toolchain-smoke`'s `smoke::` filter. Each builds a fresh copy of the trusted
//! Lean package under `target/`, compiles the fixed checks with the absolute
//! pinned `lean`, and reads the result through the private observation boundary.
//!
//! A passing run is evidence about this build of the library, the pinned kernel
//! and the fixed fixtures. It is not evidence about Rego, a policy runtime, or
//! the authenticity of a request's attributes, and it is not a source-to-model
//! correspondence.
//!
//! The focused lane is eight tests: one clean root check, three behavioural
//! scenarios, three parameterized semantic controls, and one admitted-proof
//! axiom control. Each test builds its own package copy; the behavioural
//! scenarios receive the clean package's report through an explicit fixture
//! rather than a process-global cache, and each negative fixture builds its own
//! disposable copy.

mod bdd;

use rstest::rstest;

use crate::semantics::{controls, package::Package};

/// The clean package builds and its fixed checks pass silently.
#[test]
#[ignore = "needs make tools; run make lean-semantics"]
fn clean_root_check() -> Result<(), String> {
    let package = Package::prepare()?;
    let report = package.check()?;
    match report.outcome {
        Ok(()) => {
            // The object file is required independently of the stream contract:
            // a build that reported success but wrote nothing would otherwise be
            // accepted by an empty stream alone.
            if crate::support::path_exists(&package.olean())? {
                return Ok(());
            }
            Err(format!(
                "the fresh build did not write {}",
                package.olean().display()
            ))
        }
        Err(rejection) => Err(format!(
            "the clean fixed checks did not pass ({}):\n{}",
            rejection.label(),
            report.diagnostics()
        )),
    }
}

/// Each semantic control is rejected for its own declared reason.
///
/// The three controls run as three test cases, so a single surviving mutant
/// names itself rather than hiding among the others.
#[rstest]
#[case::head_atom_dropped(&controls::HEAD_DROPPED)]
#[case::unlocked_cobug_both_evaluators(&controls::UNLOCKED_COBUG)]
#[case::empty_policy_allows(&controls::EMPTY_POLICY_ALLOWS)]
#[ignore = "needs make tools; run make lean-semantics"]
fn semantic_control_is_rejected(#[case] control: &controls::Control) -> Result<(), String> {
    let outcome = controls::run(control)?;
    controls::require_killed(&outcome)
}

/// An admitted proof is rejected at the axiom guard, not merely warned about.
///
/// `sorry` makes the guard's expected "does not depend on any axioms" line
/// report `sorryAx`, so the guard mismatch is the sensitivity evidence; the
/// compiler's unused-declaration warning alone would not be.
#[test]
#[ignore = "needs make tools; run make lean-semantics"]
fn admitted_proof_is_rejected() -> Result<(), String> {
    let outcome = controls::run(&controls::ADMITTED_PROOF)?;
    controls::require_killed(&outcome)
}
