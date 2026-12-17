//! A narrowly scoped bounded child-process runner for the semantics check.
//!
//! Each Lean build and check runs under a deadline, with both pipes drained on
//! their own thread so a child that writes more than a pipe buffer cannot
//! appear hung, and with a per-stream cap so an unbounded diagnostic becomes a
//! reported failure instead of an accepted truncation. On expiry the child is
//! killed and reaped; this module owns the process it starts and no other.
//!
//! This is not a general supervisor. It exists because `make lean-semantics`
//! must not hang the gate, and the plan forbids promoting the boundary
//! supervisor for one build and one compiler invocation.

use std::{
    io::Read,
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

/// The cap on each captured stream.
///
/// Reaching it is a failure, not a truncation: a compiler that emits more than
/// this is not reporting a silent success, and silently keeping a prefix would
/// let a diagnostic be swallowed.
pub const STREAM_CAP: usize = 1024 * 1024;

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

/// Run `job`, failing when it outlives `deadline`.
///
/// A stream that reaches [`STREAM_CAP`] does not fail this call: the child is
/// stopped and the outcome records [`Bounded::overflowed`], so the caller can
/// report an overflow distinctly from a deadline or a compilation error.
///
/// # Errors
///
/// Returns a diagnostic when the child cannot start, cannot be waited for, or
/// outlives the deadline.
pub fn run(job: &Job<'_>, deadline: Duration) -> Result<Bounded, String> {
    let program = job.program;
    let mut child = Command::new(job.program)
        .args(job.arguments)
        .current_dir(job.cwd)
        .env_clear()
        .envs(job.environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run {}: {error}", program.display()))?;
    let stdout = take_drain(&mut child, program, true)?;
    let stderr = take_drain(&mut child, program, false)?;
    let started = Instant::now();
    let tripped = loop {
        match child.try_wait() {
            Ok(Some(_)) => break false,
            Ok(None) => {}
            Err(error) => {
                stop(&mut child);
                return Err(format!("cannot wait for {}: {error}", program.display()));
            }
        }
        if stdout.tripped() || stderr.tripped() {
            break true;
        }
        if started.elapsed() >= deadline {
            stop(&mut child);
            return Err(format!(
                "{} did not finish within {deadline:?}",
                program.display()
            ));
        }
        thread::sleep(POLL);
    };
    if tripped {
        stop(&mut child);
        return Ok(Bounded {
            success: false,
            stdout: join(stdout, program)?,
            stderr: join(stderr, program)?,
            overflowed: true,
        });
    }
    let status = child
        .wait()
        .map_err(|error| format!("cannot wait for {}: {error}", program.display()))?;
    Ok(Bounded {
        success: status.success(),
        stdout: join(stdout, program)?,
        stderr: join(stderr, program)?,
        overflowed: false,
    })
}

/// A pipe reader that stops at [`STREAM_CAP`] and records that it did.
struct Drain {
    /// Set when the reader stopped at the cap.
    flag: Arc<AtomicBool>,
    /// The reader thread's handle.
    handle: thread::JoinHandle<std::io::Result<Vec<u8>>>,
}

impl Drain {
    /// Whether the reader stopped at the cap.
    fn tripped(&self) -> bool { self.flag.load(Ordering::Relaxed) }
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
    let reader_flag = Arc::clone(&flag);
    let handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            let read = pipe.read(&mut chunk)?;
            if read == 0 {
                return Ok(buffer);
            }
            let room = STREAM_CAP.saturating_sub(buffer.len());
            if read > room {
                buffer.extend(chunk.iter().take(room).copied());
                reader_flag.store(true, Ordering::Relaxed);
                return Ok(buffer);
            }
            buffer.extend(chunk.iter().take(read).copied());
        }
    });
    Ok(Drain { flag, handle })
}

/// Kill and reap `child`, then wait for its readers to see end of file.
fn stop(child: &mut Child) {
    drop(child.kill());
    drop(child.wait());
}

/// Collect one reader's bytes, naming the program when the read failed.
fn join(drain: Drain, program: &Path) -> Result<Vec<u8>, String> {
    // The reader thread owns its pipe and returns at end of file, at the cap or
    // when the child is killed, so joining it here cannot outlast the child.
    drain.handle.join().map_or_else(
        |_panic| {
            Err(format!(
                "the output reader for {} panicked",
                program.display()
            ))
        },
        |result| {
            result.map_err(|error| {
                format!("cannot read the output of {}: {error}", program.display())
            })
        },
    )
}
