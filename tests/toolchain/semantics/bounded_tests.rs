//! Regression tests for [`super::run`]'s two boundary cases.
//!
//! A direct child that exits does not mean its pipe is closed: a descendant in
//! the group can still hold one, and joining the reader then would outlast the
//! deadline. A child that exceeds the per-stream cap must be stopped rather than
//! left running, because the wait after an overflow has no other bound. Both are
//! exercised with a real shell in its own process group, which is what the
//! runner sees from `lake` and `lean`.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use super::{Bounded, Job, STREAM_CAP, run};

/// The shell these tests drive. It is present on every supported host.
const SH: &str = "/bin/sh";

/// A deadline short enough to keep a broken runner from hanging the suite, and
/// long enough that a correct runner's own work fits inside it.
const BRIEF: Duration = Duration::from_millis(500);

/// One `sh -c <script>` invocation, with a cleared environment.
///
/// The argument words live in this struct because [`Job`] borrows them; a slice
/// literal built inside a function would be dropped before the job was used.
struct Shell {
    /// The argument vector, `-c` and the script.
    arguments: [&'static str; 2],
    /// The environment entries; empty, so the child inherits nothing.
    environment: [(&'static str, &'static Path); 0],
}

impl Shell {
    /// A shell running `script`.
    fn new(script: &'static str) -> Self {
        Self {
            arguments: ["-c", script],
            environment: [],
        }
    }

    /// The job that runs this shell.
    fn job(&self) -> Job<'_> {
        Job {
            program: Path::new(SH),
            arguments: &self.arguments,
            environment: &self.environment,
            cwd: Path::new("/"),
        }
    }

    /// Run this shell under `deadline`.
    fn run(&self, deadline: Duration) -> Result<Bounded, String> { run(&self.job(), deadline) }
}

/// A silent child that exits at once is an accepted success.
#[test]
fn a_quiet_child_succeeds() -> Result<(), String> {
    let outcome = Shell::new("exit 0").run(BRIEF)?;
    assert!(outcome.success, "a zero exit is a success");
    assert!(!outcome.overflowed, "nothing overflowed");
    assert!(outcome.stdout.is_empty(), "no bytes were written");
    Ok(())
}

/// The child's output is captured, not lost.
#[test]
fn the_child_output_is_captured() -> Result<(), String> {
    let outcome = Shell::new("printf hello; printf oops >&2").run(BRIEF)?;
    assert!(outcome.success, "a zero exit is a success");
    assert_eq!(outcome.stdout, b"hello", "standard output is captured");
    assert_eq!(outcome.stderr, b"oops", "standard error is captured");
    Ok(())
}

/// A child that outlives the deadline is stopped and reported, not waited for.
#[test]
fn a_slow_child_is_stopped_at_the_deadline() {
    let started = Instant::now();
    let outcome = Shell::new("sleep 30").run(BRIEF);
    let elapsed = started.elapsed();
    let error = outcome.err().unwrap_or_else(|| {
        "a child that outlives the deadline must be reported as an error".to_owned()
    });
    assert!(
        error.contains("did not finish within"),
        "the diagnostic names the deadline, got: {error}"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "the group was signalled rather than waited for; took {elapsed:?}"
    );
}

/// A descendant that survives its parent and holds the pipe open is still
/// bounded by the deadline.
///
/// The shell exits immediately; the background `sleep` inherits both pipes and
/// keeps them open. A runner that stopped polling when the direct child exited
/// would join the readers only when `sleep` finished, far past the deadline.
#[test]
fn a_descendant_holding_the_pipe_cannot_outlast_the_deadline() {
    let started = Instant::now();
    let outcome = Shell::new("sleep 30 & exit 0").run(BRIEF);
    let elapsed = started.elapsed();
    assert!(
        outcome.is_err(),
        "a pipe held past the deadline is a timeout, not a success"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "the deadline bounded the run despite the live descendant; took {elapsed:?}"
    );
}

/// A stream that reaches the cap stops the group and is reported, not accepted.
///
/// The child writes more than [`STREAM_CAP`] and then stays alive. A runner that
/// left the group running after the cap would block in `wait` with no deadline.
#[test]
fn an_overflowing_child_is_stopped() -> Result<(), String> {
    let started = Instant::now();
    let script = "head -c 2000000 /dev/zero; sleep 30";
    let outcome = Shell::new(script).run(BRIEF)?;
    let elapsed = started.elapsed();
    assert!(outcome.overflowed, "the cap was reported as an overflow");
    assert!(
        !outcome.success,
        "an overflowing run is not a success even on a zero exit"
    );
    assert_eq!(
        outcome.stdout.len(),
        STREAM_CAP,
        "the captured prefix is exactly the cap"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "the group was stopped at the cap rather than waited for; took {elapsed:?}"
    );
    Ok(())
}
