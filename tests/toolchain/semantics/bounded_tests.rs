//! Regression tests for [`super::run`]'s boundary cases.
//!
//! A direct child that exits does not mean its pipe is closed: a descendant in
//! the group can still hold one, and joining the reader then would outlast the
//! deadline. A child that exceeds the per-stream cap must be stopped rather than
//! left running, because the wait after an overflow has no other bound. Each is
//! exercised with a real shell in its own process group, which is what the
//! runner sees from `lake` and `lean`, alongside a quiet child, captured output
//! and a plain deadline. The process tests deliberately measure real elapsed
//! time with the system monotonic clock because they observe real scheduling;
//! the deadline path also has a deterministic test through a stepping clock.
//!
//! The tests return `Result` so a failure names the observation, which means the
//! repository's lint policy rules out `assert!` here; the `require` helpers carry
//! the message instead.

use std::{
    cell::Cell,
    path::Path,
    time::{Duration, Instant},
};

use super::{Bounded, Clock, Job, STREAM_CAP, run};

/// The shell these tests drive. It is present on every supported host.
const SH: &str = "/bin/sh";

/// A deadline short enough to keep a broken runner from hanging the suite, and
/// long enough that a correct runner's own work fits inside it.
const BRIEF: Duration = Duration::from_millis(500);

/// A deadline comfortably above a one-second child, for the early-kill case.
const LONG: Duration = Duration::from_secs(20);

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

    /// Run this shell under `deadline` with the system monotonic clock.
    fn run(&self, deadline: Duration) -> Result<Bounded, String> { run(&self.job(), deadline) }

    /// Run this shell under `deadline`, measuring time with `clock`.
    fn run_with_clock(&self, deadline: Duration, clock: &impl Clock) -> Result<Bounded, String> {
        super::run_with_clock(&self.job(), deadline, clock)
    }
}

/// A clock that starts at one instant and advances one step per reading.
struct SteppingClock {
    /// The first instant returned.
    start: Instant,
    /// The advance after the first reading.
    step: Duration,
    /// How many times `now` has been called.
    reads: Cell<u32>,
}

impl SteppingClock {
    /// A clock that advances by `step` after its first reading.
    fn new(step: Duration) -> Self {
        Self {
            start: Instant::now(),
            step,
            reads: Cell::new(0),
        }
    }
}

impl Clock for SteppingClock {
    fn now(&self) -> Instant {
        let reads = self.reads.get();
        self.reads.set(reads.saturating_add(1));
        if reads == 0 {
            self.start
        } else {
            self.start + self.step
        }
    }
}

/// Require `condition`, returning `message` as the error when it does not hold.
///
/// Tests here return `Result` so a failure names the observation, which means
/// assertions are unavailable under the repository's lint policy.
fn require(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned())
    }
}

/// Require `actual` to equal `expected`, naming both on failure.
fn require_equal(actual: &[u8], expected: &[u8], what: &str) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{what}: expected {:?}, got {:?}",
            String::from_utf8_lossy(expected),
            String::from_utf8_lossy(actual)
        ))
    }
}

/// A silent child that exits at once is an accepted success.
#[test]
fn a_quiet_child_succeeds() -> Result<(), String> {
    let outcome = Shell::new("exit 0").run(BRIEF)?;
    require(outcome.success, "a zero exit is a success")?;
    require(!outcome.overflowed, "nothing overflowed")?;
    require(outcome.stdout.is_empty(), "no bytes were written")
}

/// The child's output is captured, not lost.
#[test]
fn the_child_output_is_captured() -> Result<(), String> {
    let outcome = Shell::new("printf hello; printf oops >&2").run(BRIEF)?;
    require(outcome.success, "a zero exit is a success")?;
    require_equal(&outcome.stdout, b"hello", "standard output is captured")?;
    require_equal(&outcome.stderr, b"oops", "standard error is captured")
}

/// A child that outlives the deadline is stopped and reported, not waited for.
#[test]
fn a_slow_child_is_stopped_at_the_deadline() -> Result<(), String> {
    let started = Instant::now();
    let outcome = Shell::new("sleep 30").run(BRIEF);
    let elapsed = started.elapsed();
    let error = outcome
        .err()
        .ok_or("a child that outlives the deadline must be reported as an error")?;
    require(
        error.contains("did not finish within"),
        &format!("the diagnostic names the deadline, got: {error}"),
    )?;
    require(
        elapsed < Duration::from_secs(10),
        &format!("the group was signalled rather than waited for; took {elapsed:?}"),
    )
}

/// The deadline is measured through the supplied clock.
#[test]
fn a_supplied_clock_enforces_the_deadline() -> Result<(), String> {
    let clock = SteppingClock::new(BRIEF);
    let outcome = Shell::new("sleep 30").run_with_clock(BRIEF, &clock);
    let error = outcome
        .err()
        .ok_or("a child that outlives the supplied deadline must be reported as an error")?;
    require(
        error.contains("did not finish within"),
        &format!("the diagnostic names the deadline, got: {error}"),
    )
}

/// A child that closes both streams and keeps working is not killed early.
///
/// The shell closes its own standard output and error with `exec`, so the
/// runner's readers reach end of file while the shell is still alive; it then
/// sleeps and exits zero. A runner that treated reader end-of-file as
/// completion would stop the group here and turn a legitimate zero exit into a
/// signal death. Redirecting only a command's streams would not do: the shell
/// keeps its inherited pipes open until it exits.
#[test]
fn a_child_that_closes_its_streams_is_not_killed_early() -> Result<(), String> {
    let started = Instant::now();
    // A deadline well above the child's own sleep, so this measures the
    // runner's completion rule rather than the deadline.
    let outcome = Shell::new("exec 1>&- 2>&-; sleep 1; exit 0").run(LONG)?;
    let elapsed = started.elapsed();
    require(outcome.success, "a child that exits zero must succeed")?;
    require(
        elapsed >= Duration::from_millis(800),
        &format!("the child's work was cut short; it returned after {elapsed:?}"),
    )
}

/// A descendant that survives its parent and holds the pipe open is still
/// bounded by the deadline.
///
/// The shell exits immediately; the background `sleep` inherits both pipes and
/// keeps them open. A runner that stopped polling when the direct child exited
/// would join the readers only when `sleep` finished, far past the deadline.
#[test]
fn a_descendant_holding_the_pipe_cannot_outlast_the_deadline() -> Result<(), String> {
    let started = Instant::now();
    let outcome = Shell::new("sleep 30 & exit 0").run(BRIEF);
    let elapsed = started.elapsed();
    require(
        outcome.is_err(),
        "a pipe held past the deadline is a timeout, not a success",
    )?;
    require(
        elapsed < Duration::from_secs(10),
        &format!("the deadline bounded the run despite the live descendant; took {elapsed:?}"),
    )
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
    require(outcome.overflowed, "the cap was reported as an overflow")?;
    require(
        !outcome.success,
        "an overflowing run is not a success even on a zero exit",
    )?;
    if outcome.stdout.len() != STREAM_CAP {
        return Err(format!(
            "the captured prefix should be exactly the cap {STREAM_CAP}, got {}",
            outcome.stdout.len()
        ));
    }
    require(
        elapsed < Duration::from_secs(10),
        &format!("the group was stopped at the cap rather than waited for; took {elapsed:?}"),
    )
}
