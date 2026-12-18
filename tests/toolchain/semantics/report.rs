//! The outcome of building the library and running the fixed checks.
//!
//! A [`Report`] carries the reason a build or check is not an accepted silent
//! success, together with both captured streams. The constructors here turn a
//! bounded outcome into a report: a failed build, a build that reported success
//! but wrote no artefact, and a check classified by the silent-success contract.
//!
//! Classification and message formatting are separate: [`classify_compile`]
//! returns only the rejection and the artefact state, and [`absence_note`]
//! turns those facts into the diagnostic text a report carries.

use std::path::Path;

use super::{
    bounded::Bounded,
    observation::{self, Rejection},
};

/// What classifying one compilation established, before any text is built.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Classification {
    /// Why the run is not a silent success with its artefact, if it is not.
    pub rejection: Option<Rejection>,
    /// Whether the object file the compilation was asked to write exists.
    pub artefact_present: bool,
}

impl Classification {
    /// The rejection as the report's outcome.
    pub(super) const fn outcome(&self) -> Result<(), Rejection> {
        match self.rejection {
            Some(rejection) => Err(rejection),
            None => Ok(()),
        }
    }
}

/// Classify one compilation against the silent-success contract.
///
/// A run is accepted only when it exited zero, wrote nothing to either stream,
/// did not overflow a cap, and wrote the object file it was asked for. Any one
/// of a failed exit, an unexpected byte, a truncated stream or an absent
/// artefact means the run is not fresh evidence, and each is distinguished so
/// a diagnostic can name the right one. Building that diagnostic text is
/// [`absence_note`]'s work, not this function's.
pub(super) fn classify_compile(outcome: &Bounded, olean_present: bool) -> Classification {
    let rejection = if outcome.overflowed {
        Some(Rejection::Overflowed)
    } else {
        observation::accept_silent_success(outcome.success, &outcome.stdout, &outcome.stderr)
            .err()
            .or_else(|| (!olean_present).then_some(Rejection::Failed))
    };
    Classification {
        rejection,
        artefact_present: olean_present,
    }
}

/// The observed outcome of building the library and running the fixed checks.
pub struct Report {
    /// Why the build or check is not an accepted silent success, if it is not.
    pub outcome: Result<(), Rejection>,
    /// Standard output of the check, or of the build when the build failed.
    pub stdout: Vec<u8>,
    /// Standard error of the check, or of the build when the build failed.
    pub stderr: Vec<u8>,
}

impl Report {
    /// An accepted report carrying `outcome`'s diagnostic bytes.
    pub(super) fn accepted(outcome: &Bounded) -> Self {
        Self {
            outcome: Ok(()),
            stdout: outcome.stdout.clone(),
            stderr: outcome.stderr.clone(),
        }
    }

    /// The combined streams as text, for the evidence ledger.
    #[must_use]
    pub fn diagnostics(&self) -> String {
        format!(
            "stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&self.stdout),
            String::from_utf8_lossy(&self.stderr)
        )
    }
}

/// Report a failed build as the reason the checks could not run.
pub(super) fn report_from_build(outcome: &Bounded) -> Report {
    Report {
        outcome: Err(if outcome.overflowed {
            Rejection::Overflowed
        } else {
            Rejection::Failed
        }),
        stdout: outcome.stdout.clone(),
        stderr: outcome.stderr.clone(),
    }
}

/// Report one compilation, requiring its artefact as well as silent success.
///
/// This is the contract the fixtures compilation also obeys: a zero exit that
/// wrote to a stream, overflowed, or left no object file is not fresh evidence,
/// and the report names which of those held.
pub(super) fn report_fresh_compile(outcome: &Bounded, olean: &Path, olean_present: bool) -> Report {
    let classification = classify_compile(outcome, olean_present);
    Report {
        outcome: classification.outcome(),
        stdout: outcome.stdout.clone(),
        stderr: absence_note(outcome, olean, classification.artefact_present),
    }
}

/// Standard error, with a note naming an absent artefact when there is one.
fn absence_note(outcome: &Bounded, olean: &Path, olean_present: bool) -> Vec<u8> {
    let captured = String::from_utf8_lossy(&outcome.stderr);
    if olean_present {
        return outcome.stderr.clone();
    }
    let reason = if outcome.success {
        format!(
            "the compile reported success but {} is absent; it built nothing",
            olean.display()
        )
    } else {
        format!(
            "the compile failed and {} is absent; it built nothing",
            olean.display()
        )
    };
    format!("{captured}\n{reason}").into_bytes()
}

#[cfg(test)]
mod tests {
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
}
