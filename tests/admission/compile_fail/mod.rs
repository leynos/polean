//! A compile-fail guard for the exhaustive matches the walkers rely on.
//!
//! `inventory::walk` and `inventory::count_module` both promise that their
//! matches over the pinned Regorus AST, and over the decoded tree, stop
//! compilation when a variant is added and left unhandled. Nothing exercised that promise, so this
//! module does. It copies the repository into a scratch directory beside the
//! build's target directory and compiles the copy's `admission` test binary
//! four times:
//!
//! 1. unmodified, which must compile, and is the control that rules out an environment failure
//!    masquerading as a detected defect;
//! 2. with the two diagnostic wire matches incomplete, requiring two library errors;
//! 3. with the library restored and one arm removed from each protected match, which must stop the
//!    build with the non-exhaustive-patterns error `E0004` naming both files; and
//! 4. with each removed arm replaced by a catch-all, which must compile, and so shows that phase
//!    3's failure came from exhaustiveness checking alone.
//!
//! Removing an arm produces the same diagnostic a new, unhandled variant
//! produces, and it exercises the real matches rather than a stand-in copied
//! into the harness. A wildcard left in the repository would let phase 3
//! compile, so the guard fails for exactly the weakening it exists to prevent.
//!
//! The copy shares the build's target directory, so the nested build reuses the
//! dependency artefacts the surrounding test run has already produced. It is
//! also made at a stable path, because Cargo keys a package's artefacts by its
//! source path: `make test` runs the guard once as `make test-warmup` before
//! nextest's timed pass, so the timed pass recompiles only what the guard's own
//! mutations change even on a host whose compiler queue is deep. This is a
//! compile-time alarm about a completeness contract: it establishes no
//! admission decision and no proof evidence.
//!
//! The stable path has one limit: the guard cannot run concurrently with
//! itself in one target directory. Nextest runs it once, in a serial group, and
//! the Makefile runs the warm-up before the timed pass, so both supported
//! routes are sequential. A stress run (`--stress-count`) that runs the test
//! repeatedly in parallel needs `-j 1`.
//!
//! Every filesystem operation goes through a [`Dir`] capability handle rather
//! than ambient `std::fs` calls, which the `no_std_fs_operations` lint denies.
//! The guard opens two ambient handles, one at the repository and one at the
//! build's target directory, and performs all copying, rewriting, and removal
//! through them.

use std::{
    env,
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
    process::{Command, Output},
    str::Chars,
};

use cap_std::{ambient_authority, fs::Dir};

/// Directories the copy never needs: version-control state, build output, and
/// tool installations that cost far more than the sources.
const SKIPPED: [&str; 6] = [
    ".git",
    ".polean",
    ".pytest_cache",
    ".verus",
    "__pycache__",
    "target",
];

/// The protected matches, as the file that holds the match and the arm the
/// guard removes from it.
const PROTECTED: [(&str, &str); 2] = [
    (
        "tests/admission/inventory/walk.rs",
        "        Expr::Null { .. } => bump(counts, NodeKind::ExprNull),\n",
    ),
    (
        "tests/admission/inventory/count.rs",
        "        ExprKind::Null => bump(counts, NodeKind::ExprNull),\n",
    ),
];

/// The catch-all a weakened match would use in place of the removed arm.
const WILDCARD: &str = "        _ => {}\n";

/// The copy's fixed name beneath the target directory's `compile-fail` parent.
///
/// Cargo keys a package's compiled artefacts by its source path, so only a copy
/// at the same path reuses an earlier compile of that copy. A stable name lets
/// `make test-warmup` compile the guard's copy under the longer `warmup`
/// profile allowance, so the timed pass finds it already built. The contents
/// are recopied from the repository on every run, so a directory left by an
/// interrupted run cannot be mistaken for the current sources.
const SCRATCH: &str = "workspace";

/// The build's target directory, so a nested build reuses its artefacts.
///
/// Cargo marks the root of its target directory with `CACHEDIR.TAG`, and the
/// running test binary always lives beneath it, so the directory is found by
/// walking up from `current_exe`. Reading `CARGO_TARGET_DIR` is not an option:
/// `clippy.toml` forbids ambient environment reads, and the variable is
/// normally unset.
///
/// # Errors
///
/// Returns a description of a missing binary path or a binary outside a Cargo
/// target directory.
fn target_dir() -> io::Result<PathBuf> {
    let exe = env::current_exe()?;
    let root = Dir::open_ambient_dir("/", ambient_authority())?;
    exe.ancestors()
        .find(|dir| {
            let marker = dir.join("CACHEDIR.TAG");
            let relative = marker.strip_prefix("/").unwrap_or(&marker);
            root.metadata(relative)
                .is_ok_and(|metadata| metadata.is_file())
        })
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            io::Error::other(format!("no Cargo target directory above {}", exe.display()))
        })
}

/// Remove a copy left behind by an interrupted earlier run.
///
/// The sources are recopied either way, so a missing directory is the ordinary
/// first run rather than an error.
fn discard_previous(holding: &Dir, relative: &Path) -> io::Result<()> {
    match holding.remove_dir_all(relative) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// A scratch copy of the repository, removed when it is dropped.
struct Scratch {
    /// The directory that holds the copy, held open so removal needs no second
    /// ambient lookup.
    parent: Dir,
    /// The copy's name beneath `parent`.
    relative: PathBuf,
    /// The copy's root, opened for reading and rewriting its files.
    copy: Dir,
    /// The copy's root as an absolute path, which the nested build needs as a
    /// working directory.
    path: PathBuf,
}

impl Scratch {
    /// Copy the tree at `source` into a fresh directory under `parent`.
    ///
    /// The directory has a stable path so an earlier compile of the copy is
    /// reused, and it is emptied first so no file from an interrupted run
    /// survives into the copy the guard mutates.
    fn create(source: &Dir, parent: &Path) -> io::Result<Self> {
        let holding = Dir::open_ambient_dir(parent, ambient_authority())?;
        holding.create_dir_all("compile-fail")?;
        let relative = Path::new("compile-fail").join(SCRATCH);
        discard_previous(&holding, &relative)?;
        holding.create_dir(&relative)?;
        let copy = holding.open_dir(&relative)?;
        copy_tree(source, &copy)?;
        Ok(Self {
            path: parent.join(&relative),
            parent: holding,
            relative,
            copy,
        })
    }

    /// The copy's root as a path.
    fn root(&self) -> &Path { &self.path }

    /// The copy's root as a capability handle.
    const fn dir(&self) -> &Dir { &self.copy }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory left behind under the target directory is untidy, not a
        // failure of the guard, and reporting it would mask the real result.
        drop(self.parent.remove_dir_all(&self.relative));
    }
}

/// Copy the tree at `source` into `destination`, skipping [`SKIPPED`].
fn copy_tree(source: &Dir, destination: &Dir) -> io::Result<()> {
    for entry in source.entries()? {
        let item = entry?;
        let name = item.file_name();
        if SKIPPED.iter().any(|skipped| name == OsStr::new(skipped)) {
            continue;
        }
        if item.file_type()?.is_dir() {
            destination.create_dir(&name)?;
            copy_tree(&item.open_dir()?, &destination.open_dir(&name)?)?;
        } else {
            source.copy(&name, destination, &name)?;
        }
    }
    Ok(())
}

/// Compile the copy's `admission` test binary without running it.
///
/// Colour is turned off explicitly: the enclosing environment may ask for it,
/// and a coloured diagnostic is read by [`e0004_sites`] only because that
/// parser also strips escapes.
fn compile(root: &Path, target: &Path) -> io::Result<Output> {
    Command::new(env!("CARGO"))
        .args([
            "test",
            "--no-run",
            "--test",
            "admission",
            "--all-features",
            "--offline",
            "--color=never",
        ])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", target)
        // `--offline` is already passed; the variable also covers the cargo
        // subprocesses this one starts.
        .env("CARGO_NET_OFFLINE", "true")
        .output()
}

/// Replace `arm` with `replacement` in one file of the copy.
///
/// The arm must occur exactly once, so an edited match is reported rather than
/// silently left untested.
fn substitute(copy: &Dir, relative: &str, arm: &str, replacement: &str) -> io::Result<()> {
    let text = copy.read_to_string(relative)?;
    let occurrences = text.matches(arm).count();
    if occurrences != 1 {
        return Err(io::Error::other(format!(
            "{relative} should hold its protected arm exactly once, found {occurrences}"
        )));
    }
    copy.write(relative, text.replacen(arm, replacement, 1))
}

/// Copy the pristine `relative` from `source` over the copy's version.
fn restore(source: &Dir, copy: &Dir, relative: &str) -> io::Result<()> {
    source.copy(relative, copy, relative).map(drop)
}

/// The files at which `stderr` reports a non-exhaustive match.
///
/// A Rust diagnostic puts the location on the line after its heading. Only the
/// heading form `error[E0004]` is read, so an unrelated error cannot satisfy an
/// assertion meant for the exhaustiveness check.
///
/// Colour is stripped first: `rustc` colours diagnostics when the environment
/// asks for it, and CI sets `CARGO_TERM_COLOR`, so the heading and the location
/// arrow would otherwise never appear at the start of a line.
fn e0004_sites(stderr: &str) -> Vec<String> {
    let mut sites = Vec::new();
    let mut awaiting_location = false;
    for line in stderr.lines() {
        let plain = uncoloured(line);
        if plain.starts_with("error[E0004]") {
            awaiting_location = true;
        } else if awaiting_location {
            if let Some(location) = plain.trim_start().strip_prefix("--> ") {
                let file = location.split(':').next().unwrap_or(location);
                sites.push(file.to_owned());
                awaiting_location = false;
            } else if plain.starts_with("error") {
                awaiting_location = false;
            }
        }
    }
    sites
}

/// `line` with its ANSI escape sequences removed.
///
/// A sequence is the escape character, its `[` introducer, any parameter and
/// intermediate bytes, and the final byte that ends it. An escape that does
/// not introduce a sequence drops only the character after it, so an
/// unfamiliar escape cannot swallow the rest of the line.
fn uncoloured(line: &str) -> String {
    let mut plain = String::with_capacity(line.len());
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' {
            skip_escape(&mut characters);
        } else {
            plain.push(character);
        }
    }
    plain
}

/// Discard the escape sequence that follows an escape character.
///
/// The caller has already consumed the escape character itself.
fn skip_escape(characters: &mut Chars<'_>) {
    if characters.next() != Some('[') {
        return;
    }
    for byte in characters.by_ref() {
        if matches!(byte, '@'..='~') {
            break;
        }
    }
}

/// The tail of the compiler's diagnostics, for an assertion message.
fn excerpt(output: &Output) -> String {
    let text = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(40);
    lines
        .iter()
        .skip(start)
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
}

mod tests;
