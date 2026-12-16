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
//! The shared build lives in `OnceLock`, so the clean root check and the three
//! behavioural scenarios compile the package once per process rather than once
//! per assertion. Each negative fixture builds its own disposable copy.

mod bdd;

use std::sync::OnceLock;

use rstest::rstest;

use crate::semantics::{
    controls,
    package::{Package, Report},
};

/// The clean package's report, built once and shared.
///
/// The `Result` is stored, so a failed preparation is reported to every test
/// that asks rather than retried into a different outcome.
fn clean() -> Result<&'static Report, String> {
    static REPORT: OnceLock<Result<Report, String>> = OnceLock::new();
    REPORT
        .get_or_init(|| {
            let package = Package::prepare()?;
            package.check()
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The clean package builds and its fixed checks pass silently.
#[test]
#[ignore = "needs make tools; run make lean-semantics"]
fn clean_root_check() -> Result<(), String> {
    let report = clean()?;
    match report.outcome {
        Ok(()) => Ok(()),
        Err(rejection) => Err(format!(
            "the clean fixed checks did not pass ({}):\n{}",
            rejection.label(),
            report.diagnostics()
        )),
    }
}

/// The build writes a fresh object file, not a reused one.
///
/// The report carries the build's outcome, so a success with no artefact is
/// already a failure there; this asserts the artefact independently of the
/// stream contract, because a build that wrote nothing would otherwise be
/// accepted by an empty stream alone.
#[test]
#[ignore = "needs make tools; run make lean-semantics"]
fn fresh_artefact_is_written() -> Result<(), String> {
    let package = Package::prepare()?;
    let report = package.build()?;
    report.outcome.map_err(|rejection| {
        format!(
            "the fresh build did not succeed ({}):\n{}",
            rejection.label(),
            report.diagnostics()
        )
    })?;
    if crate::support::path_exists(&package.olean())? {
        return Ok(());
    }
    Err(format!(
        "the build reported success but {} is absent",
        package.olean().display()
    ))
}

/// Each semantic control is rejected for its own declared reason.
///
/// The three controls run as three test cases, so a single surviving mutant
/// names itself rather than hiding among the others.
#[rstest]
#[case::head_atom_dropped(&controls::SEMANTIC[0])]
#[case::unlocked_becomes_locked(&controls::SEMANTIC[1])]
#[case::empty_policy_allows(&controls::SEMANTIC[2])]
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
