//! The private observation boundary for a pinned Lean check.
//!
//! A direct compiler check succeeds only with a successful exit **and** empty
//! standard output **and** empty standard error. Lake's build chatter and Lean's
//! voluntary diagnostics are therefore not accepted as proof that a check ran:
//! an unexpected byte either stream is a failure, not something to trim,
//! decode lossily or ignore.
//!
//! The contract is a plain function over raw bytes so the ordinary unit and
//! property tests can exercise it without starting a compiler. The real-tool
//! runner in `smoke::semantics` supplies the bytes; nothing here starts a
//! process, so this module runs under `make test` on any host.

/// Why an observation of a pinned Lean run is not accepted as a silent success.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// The process did not exit successfully.
    Failed,
    /// The process wrote to standard output.
    StdoutNotEmpty,
    /// The process wrote to standard error.
    StderrNotEmpty,
    /// A stream exceeded its cap, so its bytes were not observed in full.
    Overflowed,
}

impl Rejection {
    /// A short label for the diagnostic and the evidence ledger.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Failed => "non-zero exit",
            Self::StdoutNotEmpty => "non-empty stdout",
            Self::StderrNotEmpty => "non-empty stderr",
            Self::Overflowed => "stream cap overflow",
        }
    }
}

/// Accept a run only when it exited successfully and wrote nothing.
///
/// The order of the checks is part of the contract: a failed exit is reported
/// even when the failed run also produced bytes, because the exit is the
/// authoritative outcome. Within a successful run, standard output is reported
/// before standard error so the diagnostic names the first stream in the usual
/// reading order.
///
/// # Errors
///
/// Returns the [`Rejection`] that names why the run is not a silent success.
pub fn accept_silent_success(success: bool, stdout: &[u8], stderr: &[u8]) -> Result<(), Rejection> {
    if !success {
        return Err(Rejection::Failed);
    }
    if !stdout.is_empty() {
        return Err(Rejection::StdoutNotEmpty);
    }
    if !stderr.is_empty() {
        return Err(Rejection::StderrNotEmpty);
    }
    Ok(())
}

#[cfg(test)]
#[path = "observation_tests.rs"]
mod tests;
