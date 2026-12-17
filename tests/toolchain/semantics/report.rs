//! The outcome of building the library and running the fixed checks.
//!
//! A [`Report`] carries the reason a build or check is not an accepted silent
//! success, together with both captured streams. The constructors here turn a
//! bounded outcome into a report: a failed build, a build that reported success
//! but wrote no artefact, and a check classified by the silent-success contract.

use std::path::Path;

use super::{
    bounded::Bounded,
    observation::{self, Rejection},
};

/// Classify one compilation against the silent-success contract.
///
/// A run is accepted only when it exited zero, wrote nothing to either stream,
/// did not overflow a cap, and wrote the object file it was asked for. Any one
/// of a failed exit, an unexpected byte, a truncated stream or an absent
/// artefact means the run is not fresh evidence, and the four are distinguished
/// so a diagnostic can name the right one.
pub(super) fn classify_compile(outcome: &Bounded, olean_present: bool) -> Result<(), Rejection> {
    if outcome.overflowed {
        return Err(Rejection::StdoutNotEmpty);
    }
    observation::accept_silent_success(outcome.success, &outcome.stdout, &outcome.stderr)?;
    if olean_present {
        Ok(())
    } else {
        Err(Rejection::Failed)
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
            Rejection::StdoutNotEmpty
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
    Report {
        outcome: classify_compile(outcome, olean_present),
        stdout: outcome.stdout.clone(),
        stderr: absence_note(outcome, olean, olean_present),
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
#[path = "report_tests.rs"]
mod tests;
