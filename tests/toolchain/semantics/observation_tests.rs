//! Finite and property tests for [`super::accept_silent_success`].
//!
//! The finite table names each distinguishable observation the boundary must
//! make. The properties extend it over arbitrary byte sequences: a successful
//! empty observation is always accepted, and appending any non-empty byte
//! vector to either stream of an otherwise successful run is always rejected.
//! Together they catch the mutants a table alone would miss — ignoring a stream,
//! trimming it, or decoding it lossily into acceptance.

use googletest::prelude::{assert_that, eq};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::rstest;

use super::{Rejection, accept_silent_success};

/// The boundary distinguishes the outcomes the matrix names.
///
/// The cases are the observation table: silent success, a non-zero exit with
/// either stream empty, a non-empty stream of each kind, both streams at once,
/// and a failed exit that also wrote bytes.
#[rstest]
#[case::silent_success(true, &[] as &[u8], &[] as &[u8], Ok(()))]
#[case::failed_exit(false, &[], &[], Err(Rejection::Failed))]
#[case::stdout_bytes(true, b"ok", &[], Err(Rejection::StdoutNotEmpty))]
#[case::stderr_bytes(true, &[], b"warn", Err(Rejection::StderrNotEmpty))]
#[case::failed_with_stdout(false, b"boom", &[], Err(Rejection::Failed))]
#[case::failed_with_stderr(false, &[], b"boom", Err(Rejection::Failed))]
#[case::both_streams(true, b"a", b"b", Err(Rejection::StdoutNotEmpty))]
fn the_observation_matrix(
    #[case] success: bool,
    #[case] stdout: &[u8],
    #[case] stderr: &[u8],
    #[case] expected: Result<(), Rejection>,
) {
    assert_eq!(accept_silent_success(success, stdout, stderr), expected);
}

/// A whitespace-only stream is not empty, and is rejected.
#[test]
fn whitespace_only_stdout_is_rejected() {
    assert_eq!(
        accept_silent_success(true, b"   \n\t", b""),
        Err(Rejection::StdoutNotEmpty)
    );
}

/// Bytes that are not valid UTF-8 are still bytes, and are rejected.
#[test]
fn invalid_utf8_stdout_is_rejected() {
    assert_eq!(
        accept_silent_success(true, &[0xff, 0xfe, 0x00], b""),
        Err(Rejection::StdoutNotEmpty)
    );
}

/// A whitespace-only standard error is rejected, in the same way as stdout.
#[test]
fn whitespace_only_stderr_is_rejected() {
    assert_eq!(
        accept_silent_success(true, b"", b"\n"),
        Err(Rejection::StderrNotEmpty)
    );
}

/// A single byte of either stream is rejected, so trimming cannot pass.
#[test]
fn a_single_byte_is_rejected() {
    assert_eq!(
        accept_silent_success(true, b" ", b""),
        Err(Rejection::StdoutNotEmpty)
    );
    assert_eq!(
        accept_silent_success(true, b"", b" "),
        Err(Rejection::StderrNotEmpty)
    );
}

/// The rejection label is stable, so evidence can quote it.
#[test]
fn rejection_labels_are_distinct() {
    assert_that!(Rejection::Failed.label(), eq("non-zero exit"));
    assert_that!(Rejection::StdoutNotEmpty.label(), eq("non-empty stdout"));
    assert_that!(Rejection::StderrNotEmpty.label(), eq("non-empty stderr"));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        .. ProptestConfig::default()
    })]

    /// Any non-empty standard output makes an otherwise successful run fail.
    #[test]
    fn appending_stdout_bytes_is_rejected(stdout in proptest::collection::vec(any::<u8>(), 1..=4096)) {
        prop_assert_eq!(
            accept_silent_success(true, &stdout, b""),
            Err(Rejection::StdoutNotEmpty)
        );
    }

    /// Any non-empty standard error makes an otherwise successful run fail.
    #[test]
    fn appending_stderr_bytes_is_rejected(stderr in proptest::collection::vec(any::<u8>(), 1..=4096)) {
        prop_assert_eq!(
            accept_silent_success(true, b"", &stderr),
            Err(Rejection::StderrNotEmpty)
        );
    }

    /// A failed exit is rejected whatever the streams hold.
    #[test]
    fn a_failed_exit_is_rejected_for_any_streams(
        stdout in proptest::collection::vec(any::<u8>(), 0..=4096),
        stderr in proptest::collection::vec(any::<u8>(), 0..=4096),
    ) {
        prop_assert_eq!(
            accept_silent_success(false, &stdout, &stderr),
            Err(Rejection::Failed)
        );
    }
}
