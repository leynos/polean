//! A narrowly scoped bounded child-process runner for the semantics check.
//!
//! Each Lean build and check runs under a deadline, with both pipes drained on
//! their own thread so a child that writes more than a pipe buffer cannot
//! appear hung, and with a per-stream cap so an unbounded diagnostic becomes a
//! reported failure instead of an accepted truncation.
//!
//! The child is put in its own process group, and a child that outlives the
//! deadline is stopped by signalling that whole group, not the direct child
//! alone: `lean` and `lake` spawn compilers, and a grandchild that keeps a pipe
//! open after its parent exits would otherwise hold the reader threads past the
//! deadline. The group is addressed with `/bin/kill` and a negative pseudo-PID,
//! so the runner needs neither `unsafe` nor a raw `libc` binding. The group is
//! owned by this module; no other process joins it.
//!
//! This is not a general supervisor. It exists because `make lean-semantics`
//! must not hang the gate, and the plan forbids promoting the boundary
//! supervisor for one build and one compiler invocation.
//!
//! The deadline is measured through an injectable monotonic clock. [`run`]
//! supplies the system clock; the real-process tests in `bounded_tests.rs`
//! deliberately measure real elapsed time with that clock because they observe
//! process-group and pipe scheduling, while a stepping clock gives deterministic
//! deadline coverage without waiting on the wall clock.

use std::{
    io::Read,
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// How often the deadline and the stream caps are polled.
const POLL: Duration = Duration::from_millis(20);

/// The source of monotonic time used to enforce a deadline.
trait Clock {
    /// The current monotonic instant.
    fn now(&self) -> Instant;
}

/// The system monotonic clock used by [`run`].
struct Monotonic;

impl Clock for Monotonic {
    fn now(&self) -> Instant { Instant::now() }
}

/// The path to the group-signalling utility.
///
/// A negative pseudo-PID addresses a whole process group, which is how the
/// runner stops a child and its descendants together. Using the system `kill`
/// avoids `unsafe` and an `libc` dependency the crate forbids.
const KILL: &str = "/bin/kill";

/// The cap on each captured stream.
///
/// Reaching it is a failure, not a truncation: a compiler that emits more than
/// this is not reporting a silent success, and silently keeping a prefix would
/// let a diagnostic be swallowed.
pub const STREAM_CAP: usize = 1024 * 1024;

/// One child invocation: what to run, how, and where.
///
/// Grouping the invocation keeps `run`'s signature small and lets a caller name
/// the job once rather than carry four loose arguments.
pub struct Job<'a> {
    /// The executable to run.
    pub program: &'a Path,
    /// The arguments, in order.
    pub arguments: &'a [&'a str],
    /// The environment entries to set, after clearing the inherited environment.
    pub environment: &'a [(&'a str, &'a Path)],
    /// The working directory.
    pub cwd: &'a Path,
}

/// One bounded child outcome, with both streams captured up to the cap.
pub struct Bounded {
    /// Whether the child exited with status zero.
    pub success: bool,
    /// Standard output, up to and including any bytes read before a cap trip.
    pub stdout: Vec<u8>,
    /// Standard error, up to and including any bytes read before a cap trip.
    pub stderr: Vec<u8>,
    /// Whether a stream reached its cap and the child was stopped for it.
    pub overflowed: bool,
}

/// Run `job`, failing when it outlives `deadline`.
///
/// A stream that reaches [`STREAM_CAP`] does not fail this call: the child's
/// group is stopped and the outcome records [`Bounded::overflowed`], so the
/// caller can report an overflow distinctly from a deadline or a compilation
/// error. If the child exits before the runner observes an overflow, the flags
/// are re-read after the readers join, so a fast exit cannot hide a truncated
/// stream.
///
/// # Errors
///
/// Returns a diagnostic when the child cannot start or be waited for. The
/// diagnostic names the deadline or the start failure; captured output is only
/// available on a returned [`Bounded`].
pub fn run(job: &Job<'_>, deadline: Duration) -> Result<Bounded, String> {
    run_with_clock(job, deadline, &Monotonic)
}

/// Run `job`, measuring its deadline with `clock`.
fn run_with_clock(
    job: &Job<'_>,
    deadline: Duration,
    clock: &impl Clock,
) -> Result<Bounded, String> {
    let program = job.program;
    let mut child = Command::new(job.program)
        .args(job.arguments)
        .current_dir(job.cwd)
        .env_clear()
        .envs(job.environment.iter().copied())
        // Its own group, so the whole tree can be signalled together.
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run {}: {error}", program.display()))?;
    let stdout = take_drain(&mut child, program, true)?;
    let stderr = take_drain(&mut child, program, false)?;
    let mut progress = Progress::new(clock.now(), deadline, clock);
    // Poll until the child has exited *and* both readers have reached end of
    // file, or the deadline passes. Neither condition alone is enough: a
    // descendant can hold a pipe after the direct child exits, and a child can
    // close both streams and keep working, so stopping on either one would
    // either outlast the deadline or kill a live child.
    let mut timed_out = false;
    while !progress.finished(&stdout, &stderr) {
        if progress.overran(&mut child, program)? {
            timed_out = true;
            break;
        }
        thread::sleep(POLL);
    }
    // The child has exited (or a stream tripped the cap, or the deadline
    // passed). Stop the group so a descendant that still holds a pipe cannot
    // keep the process open; the direct child is unaffected because it has
    // already exited, so this cannot truncate a live child's work. On a timeout
    // the direct child may be live, which is why the group is signalled.
    stop(&mut child);
    let status = child
        .wait()
        .map_err(|error| format!("cannot wait for {}: {error}", program.display()))?;
    // Read each flag after its reader has drained, so a fast exit cannot hide a
    // truncated stream.
    let (stdout_bytes, stdout_tripped) = join(stdout, program)?;
    let (stderr_bytes, stderr_tripped) = join(stderr, program)?;
    let tripped = progress.overflowed || stdout_tripped || stderr_tripped;
    if timed_out {
        return Err(format!(
            "{} did not finish within {deadline:?}:\nstdout:\n{}\nstderr:\n{}",
            program.display(),
            String::from_utf8_lossy(&stdout_bytes),
            String::from_utf8_lossy(&stderr_bytes)
        ));
    }
    Ok(Bounded {
        success: status.success() && !tripped,
        stdout: stdout_bytes,
        stderr: stderr_bytes,
        overflowed: tripped,
    })
}

/// What the poll loop has observed so far, and the deadline it measures.
struct Progress<'a, C: Clock> {
    /// When the run started.
    started: Instant,
    /// How long the run may last.
    deadline: Duration,
    /// The source of monotonic time.
    clock: &'a C,
    /// Whether the child has exited.
    exited: bool,
    /// Whether a stream reached its cap.
    overflowed: bool,
}

impl<'a, C: Clock> Progress<'a, C> {
    /// Begin observing a run started at `started` under `deadline`.
    const fn new(started: Instant, deadline: Duration, clock: &'a C) -> Self {
        Self {
            started,
            deadline,
            clock,
            exited: false,
            overflowed: false,
        }
    }

    /// Poll every source and report whether the run is complete.
    ///
    /// A cap trip ends the run whether or not the child has exited: the bytes
    /// past the cap were not observed, so waiting for more would not help.
    /// Otherwise the run ends once the child has exited and both readers have
    /// drained, so a live child that closed its streams is not mistaken for a
    /// finished one.
    fn finished(&mut self, stdout: &Drain, stderr: &Drain) -> bool {
        self.overflowed = stdout.overflowed() || stderr.overflowed();
        self.overflowed || (self.exited && stdout.finished() && stderr.finished())
    }

    /// Poll the child and report whether the deadline has passed.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic when the child cannot be polled.
    fn overran(&mut self, child: &mut Child, program: &Path) -> Result<bool, String> {
        self.exited = match child.try_wait() {
            Ok(Some(_status)) => true,
            Ok(None) => self.exited,
            Err(error) => return Err(format!("cannot wait for {}: {error}", program.display())),
        };
        Ok(self.clock.now().saturating_duration_since(self.started) >= self.deadline)
    }
}

/// A pipe reader that stops at [`STREAM_CAP`] and records that it did.
struct Drain {
    /// Set when the reader stopped at the cap.
    flag: Arc<AtomicBool>,
    /// Set when the reader reached end of file or the cap.
    done: Arc<AtomicBool>,
    /// The reader thread's handle.
    handle: thread::JoinHandle<std::io::Result<Vec<u8>>>,
}

impl Drain {
    /// Whether the reader stopped at the cap.
    fn overflowed(&self) -> bool { self.flag.load(Ordering::Relaxed) }

    /// Whether the reader has reached end of file or the cap.
    fn finished(&self) -> bool { self.done.load(Ordering::Relaxed) }
}

/// Take one piped stream from `child` and start draining it.
fn take_drain(child: &mut Child, program: &Path, is_stdout: bool) -> Result<Drain, String> {
    // The two pipe types are distinct, so they are boxed behind the one trait
    // the reader uses; that is what lets one loop serve both streams.
    let mut pipe: Box<dyn Read + Send> = if is_stdout {
        child
            .stdout
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>)
    } else {
        child
            .stderr
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>)
    }
    .ok_or_else(|| {
        format!(
            "cannot read the output of {}: a stream is not piped",
            program.display()
        )
    })?;
    let flag = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let reader_flag = Arc::clone(&flag);
    let reader_done = Arc::clone(&done);
    let handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            let read = pipe.read(&mut chunk)?;
            if read == 0 {
                reader_done.store(true, Ordering::Relaxed);
                return Ok(buffer);
            }
            let room = STREAM_CAP.saturating_sub(buffer.len());
            if read > room {
                buffer.extend(chunk.iter().take(room).copied());
                reader_flag.store(true, Ordering::Relaxed);
                reader_done.store(true, Ordering::Relaxed);
                return Ok(buffer);
            }
            buffer.extend(chunk.iter().take(read).copied());
        }
    });
    Ok(Drain { flag, done, handle })
}

/// Stop the child's whole process group and reap the direct child.
///
/// The child was spawned with `process_group(0)`, so its group id equals its
/// pid. A negative pseudo-PID addresses that group, so a grandchild still
/// holding a pipe is signalled too. `TERM` lets the tool clean up, and `KILL`
/// follows so a process that ignores `TERM` cannot linger and hold a pipe.
/// Callers reach this only after the direct child has exited or overrun the
/// deadline, so a live child's work is never truncated. Errors are ignored: a
/// process may already have exited, and the caller reaps the direct child
/// regardless.
fn stop(child: &mut Child) {
    if let Ok(gid) = i32::try_from(child.id()) {
        for signal in ["-TERM", "-KILL"] {
            drop(
                Command::new(KILL)
                    .args([signal, "--", &format!("-{gid}")])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status(),
            );
        }
    }
    drop(child.kill());
    drop(child.wait());
}

/// Collect one reader's bytes and whether it stopped at the cap.
///
/// The cap flag is read after the reader thread has finished, so a child that
/// exited before the poll loop observed the flag is still accounted for.
///
/// # Errors
///
/// Returns a diagnostic when the reader failed or its thread panicked.
fn join(drain: Drain, program: &Path) -> Result<(Vec<u8>, bool), String> {
    let flag = Arc::clone(&drain.flag);
    // The reader thread owns its pipe and returns at end of file, at the cap or
    // when the group is signalled, so joining it here cannot outlast the child.
    drain.handle.join().map_or_else(
        |_panic| {
            Err(format!(
                "the output reader for {} panicked",
                program.display()
            ))
        },
        |result| {
            result
                .map(|bytes| (bytes, flag.load(Ordering::Relaxed)))
                .map_err(|error| {
                    format!("cannot read the output of {}: {error}", program.display())
                })
        },
    )
}

#[cfg(test)]
#[path = "bounded_tests.rs"]
mod tests;
