//! Finite table tests for [`super::classify_compile`].
//!
//! The classification is the whole silent-success contract in one function, so
//! the table names every distinguishable observation it must make: a supported
//! rejection kind, each against a present and an absent object file. The cases
//! are chosen so each pair of axes — exit status, each stream, the cap, and the
//! artefact — is exercised on its own.

use std::path::Path;

use rstest::rstest;

use super::{Classification, absence_note, classify_compile};
use crate::semantics::{bounded::Bounded, observation::Rejection};

/// One bounded outcome with the given streams, exit status and cap state.
fn outcome(success: bool, stdout: &[u8], stderr: &[u8], overflowed: bool) -> Bounded {
    Bounded {
        success,
        stdout: stdout.to_vec(),
        stderr: stderr.to_vec(),
        overflowed,
    }
}

/// A quiet, zero-exit compile with its object file is the only accepted case.
///
/// Each row is `(success, stdout, stderr, overflowed, artefact)` and the second
/// case is the expected classification. Grouping the row keeps the case arity
/// under the repository's four-argument limit while every axis stays named.
#[rstest]
#[case::accepted((true, b"" as &[u8], b"" as &[u8], false, true), Ok(()))]
#[case::absent_artefact(
    (true, b"" as &[u8], b"" as &[u8], false, false),
    Err(Rejection::Failed)
)]
#[case::failed_exit(
    (false, b"" as &[u8], b"" as &[u8], false, true),
    Err(Rejection::Failed)
)]
#[case::stdout_bytes(
    (true, b"ok" as &[u8], b"" as &[u8], false, true),
    Err(Rejection::StdoutNotEmpty)
)]
#[case::stderr_bytes(
    (true, b"" as &[u8], b"warn" as &[u8], false, true),
    Err(Rejection::StderrNotEmpty)
)]
#[case::overflowed(
    (true, b"" as &[u8], b"" as &[u8], true, true),
    Err(Rejection::Overflowed)
)]
#[case::overflowed_absent(
    (true, b"" as &[u8], b"" as &[u8], true, false),
    Err(Rejection::Overflowed)
)]
fn the_compile_matrix(
    #[case] row: (bool, &[u8], &[u8], bool, bool),
    #[case] expected: Result<(), Rejection>,
) {
    let (success, stdout, stderr, overflowed, artefact) = row;
    assert_eq!(
        classify_compile(&outcome(success, stdout, stderr, overflowed), artefact).outcome(),
        expected
    );
}

/// Classification reports the artefact state alongside the rejection.
#[test]
fn a_missing_artefact_is_reported_alongside_the_rejection() {
    assert_eq!(
        classify_compile(&outcome(true, &[], &[], false), false),
        Classification {
            rejection: Some(Rejection::Failed),
            artefact_present: false,
        }
    );
}

/// An overflow is a failure even if the run also exited zero and wrote nothing:
/// the truncated bytes were not observed in full.
#[test]
fn an_overflow_outranks_a_clean_exit() {
    assert_eq!(
        classify_compile(&outcome(true, &[], &[], true), true).outcome(),
        Err(Rejection::Overflowed)
    );
}

/// An absent artefact after a failed exit must not be described as a success.
#[test]
fn a_failed_compile_without_an_artefact_does_not_claim_success() {
    let olean = Path::new("Polean/TenantWrite/Model.olean");
    let note = absence_note(&outcome(false, b"", b"error", false), olean, false);
    let text = String::from_utf8_lossy(&note);
    assert!(text.contains("the compile failed and"), "{text}");
    assert!(!text.contains("reported success"), "{text}");
}

/// A clean exit with no artefact names the silent build as the fault.
#[test]
fn a_clean_compile_without_an_artefact_names_the_silent_build() {
    let olean = Path::new("Polean/TenantWrite/Model.olean");
    let note = absence_note(&outcome(true, b"", b"", false), olean, false);
    let text = String::from_utf8_lossy(&note);
    assert!(text.contains("reported success"), "{text}");
    assert!(text.contains("it built nothing"), "{text}");
}
