//! Finite table tests for [`super::classify_compile`].
//!
//! The classification is the whole silent-success contract in one function, so
//! the table names every distinguishable observation it must make: a supported
//! rejection kind, each against a present and an absent object file. The cases
//! are chosen so each pair of axes — exit status, each stream, the cap, and the
//! artefact — is exercised on its own.

use rstest::rstest;

use super::classify_compile;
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
#[rstest]
#[case::accepted(true, &[] as &[u8], &[] as &[u8], false, true, Ok(()))]
#[case::absent_artefact(true, &[], &[], false, false, Err(Rejection::Failed))]
#[case::failed_exit(false, &[], &[], false, true, Err(Rejection::Failed))]
#[case::stdout_bytes(true, b"ok", &[], false, true, Err(Rejection::StdoutNotEmpty))]
#[case::stderr_bytes(true, &[], b"warn", false, true, Err(Rejection::StderrNotEmpty))]
#[case::overflowed(true, &[], &[], true, true, Err(Rejection::StdoutNotEmpty))]
#[case::overflowed_absent(true, &[], &[], true, false, Err(Rejection::StdoutNotEmpty))]
fn the_compile_matrix(
    #[case] success: bool,
    #[case] stdout: &[u8],
    #[case] stderr: &[u8],
    #[case] overflowed: bool,
    #[case] artefact: bool,
    #[case] expected: Result<(), Rejection>,
) {
    let observed = outcome(success, stdout, stderr, overflowed);
    assert_eq!(classify_compile(&observed, artefact), expected);
}

/// An overflow is a failure even if the run also exited zero and wrote nothing:
/// the truncated bytes were not observed in full.
#[test]
fn an_overflow_outranks_a_clean_exit() {
    let observed = outcome(true, &[], &[], true);
    assert_eq!(
        classify_compile(&observed, true),
        Err(Rejection::StdoutNotEmpty)
    );
}
