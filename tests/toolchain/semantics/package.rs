//! Build a fresh copy of the trusted Lean package and run the fixed checks.
//!
//! The runner copies only the trusted package sources and configuration into a
//! new directory under `target/polean-semantics/`, never an existing `.lake`
//! tree, so an old `.olean` cannot make a broken library look built. It then
//! builds the explicit `Polean` target and requires its object file. Finally it
//! compiles the fixed fixtures and checks with the absolute pinned `lean`, an
//! explicit fresh import path, and separately captured streams.
//!
//! A [`Mutation`] may replace one exact substring in one package source or in
//! the fixed checks file. The negative controls use that seam so a control is a
//! single declared edit rather than a second copy of this runner.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use super::{
    bounded::{self, Bounded},
    observation::{self, Rejection},
};
use crate::{
    ambient,
    scratch::Scratch,
    smoke::pinned_lean,
    support::{path_exists, repository_path},
};

/// How long one Lean build or check may run.
///
/// Lake builds the whole library in a few seconds from cold and each check
/// compiles in a few more on an idle host, so this bound is generous for a
/// loaded one while still reporting a runaway proof promptly.
pub const DEADLINE: Duration = Duration::from_secs(300);

/// The trusted package files and directories copied into the fresh package.
///
/// A path that is a directory is copied recursively; `.lake` is excluded, so a
/// fresh copy starts with no compiled output.
pub const PACKAGE_ENTRIES: &[&str] = &[
    "lakefile.toml",
    "lake-manifest.json",
    "lean-toolchain",
    "Polean.lean",
    "Polean",
    "PoleanSmoke.lean",
    "PoleanAudit.lean",
    "PoleanAuditRenderTests.lean",
    "PoleanAudit",
];

/// The object file a successful `Polean` build must write.
const LIBRARY_OLEAN: &str = ".lake/build/lib/lean/Polean.olean";

/// One exact textual edit applied to a disposable copy.
pub struct Mutation {
    /// The package-relative source, or a name under [`MutationTarget`].
    pub path: MutationTarget,
    /// A substring that occurs exactly once in the target.
    pub anchor: &'static str,
    /// What the anchor is replaced with.
    pub replacement: &'static str,
}

/// Which file a [`Mutation`] edits.
pub enum MutationTarget {
    /// A file in the copied package, named relative to the package root.
    Package(&'static str),
    /// The fixed checks file, copied into the package before compiling.
    Checks,
}

/// A prepared fresh package and the pinned binaries that operate on it.
pub struct Package {
    /// The scratch guard, holding the package and outputs. Held so its `Drop`
    /// removes the directory; the paths derived from it are stored separately.
    _scratch: Scratch,
    /// The pinned `lean`.
    lean: PathBuf,
    /// The pinned `lake`.
    lake: PathBuf,
    /// The fresh package directory.
    package: PathBuf,
    /// The directory fresh object files are written into.
    outputs: PathBuf,
    /// The staged copy of `examples/semantics/lean`, where the fixed checks
    /// compile from. Staging it means a mutated checks file stays inside Lean's
    /// `--root` rather than outside it.
    examples: PathBuf,
    /// The checks source the package compiles, after any mutation.
    checks: Option<String>,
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
    fn accepted(outcome: &Bounded) -> Self {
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

impl Package {
    /// Copy the trusted package into a fresh directory and build `Polean`.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic when a pinned binary, a package source, or a build
    /// object is missing, or when the build fails or overflows a stream.
    pub fn prepare() -> Result<Self, String> { Self::prepare_with(None) }

    /// As [`prepare`](Self::prepare), applying one optional mutation first.
    ///
    /// A mutation of [`MutationTarget::Checks`] is staged but not applied to the
    /// library build: it takes effect only when the checks are compiled, so a
    /// weakened or admitted check does not stop the library from building.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic when a pinned binary or package source is missing,
    /// when the mutation's anchor does not occur exactly once, or when the build
    /// fails or overflows a stream.
    pub fn prepare_with(mutation: Option<&Mutation>) -> Result<Self, String> {
        let (lean_root, _pin) = pinned_lean()?;
        let lean = lean_root.join("bin").join("lean");
        let lake = lean_root.join("bin").join("lake");
        require(&lean)?;
        require(&lake)?;
        let scratch = Scratch::try_new("lean-semantics")
            .map_err(|error| format!("cannot create the semantics scratch directory: {error}"))?;
        let package = scratch.path().join("package");
        let outputs = scratch.path().join("out");
        let examples = scratch.path().join("examples");
        for directory in [&package, &outputs, &examples] {
            ambient::create_dir(directory)
                .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
        }
        copy_entries(&package)?;
        copy_examples(&examples)?;
        let mut prepared = Self {
            _scratch: scratch,
            lean,
            lake,
            package,
            outputs,
            examples,
            checks: None,
        };
        prepared.stage(mutation)?;
        Ok(prepared)
    }

    /// Apply a mutation: a package source now, or the checks file for later.
    fn stage(&mut self, mutation: Option<&Mutation>) -> Result<(), String> {
        let Some(mutation) = mutation else {
            return Ok(());
        };
        match mutation.path {
            MutationTarget::Package(relative) => {
                let path = self.package.join(relative);
                let text = ambient::read_to_string(&path)
                    .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
                let edited = replace_once(&text, mutation.anchor, mutation.replacement)?;
                ambient::write(&path, edited.as_bytes())
                    .map_err(|error| format!("cannot write {}: {error}", path.display()))
            }
            MutationTarget::Checks => {
                let source = self.examples.join("SemanticsChecks.lean");
                let text = ambient::read_to_string(&source)
                    .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
                self.checks = Some(replace_once(
                    &text,
                    mutation.anchor,
                    mutation.replacement,
                )?);
                Ok(())
            }
        }
    }

    /// Build the explicit `Polean` target and require its object file.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic only when the process cannot start; a failed build,
    /// an overflow, or a build that reported success without writing its object
    /// file is reported through [`Report::outcome`], so a control can attribute
    /// it.
    pub fn build(&self) -> Result<Report, String> {
        let outcome = self.run_lake_build()?;
        if outcome.overflowed || !outcome.success {
            return Ok(report_from_build(&outcome));
        }
        let olean = self.package.join(LIBRARY_OLEAN);
        let present = path_exists(&olean).map_err(|error| format!("PROOF: {error}"))?;
        if present {
            return Ok(Report::accepted(&outcome));
        }
        Ok(Report {
            outcome: Err(Rejection::Failed),
            stdout: outcome.stdout.clone(),
            stderr: format!(
                "{}\nthe build reported success but {} is absent; the target did not build",
                String::from_utf8_lossy(&outcome.stderr),
                olean.display()
            )
            .into_bytes(),
        })
    }

    /// Run the pinned Lake build of `Polean`, bounded.
    fn run_lake_build(&self) -> Result<Bounded, String> {
        let directory = self.package.display().to_string();
        bounded::run(
            &self.lake,
            &["--dir", &directory, "build", "Polean"],
            &[],
            &self.package,
            DEADLINE,
        )
        .map_err(|error| format!("PROOF: {error}"))
    }

    /// Compile the fixtures, then the checks, against the fresh library.
    ///
    /// The fixtures are compiled first so the checks can import them; both use
    /// the fresh library path set explicitly and no ambient `LEAN_PATH`.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic only when a process cannot start or overflows; a
    /// non-zero build or check is reported through [`Report::outcome`].
    pub fn check(&self) -> Result<Report, String> {
        let build = self.build()?;
        if build.outcome.is_err() {
            return Ok(build);
        }
        if let Some(failure) = self.compile_fixtures()? {
            return Ok(failure);
        }
        self.compile_checks()
    }

    /// Compile the fixtures module, so the checks can import it.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic only when the process cannot start; a failed
    /// compilation is reported as `Ok(Some(report))`.
    fn compile_fixtures(&self) -> Result<Option<Report>, String> {
        let library = self.library_path();
        let environment = [("LEAN_PATH", Path::new(&library))];
        let outcome = self.compile("SemanticsFixtures", &environment)?;
        if outcome.success && !outcome.overflowed {
            return Ok(None);
        }
        Ok(Some(report_from_build(&outcome)))
    }

    /// Compile the checks module and classify its silent-success contract.
    fn compile_checks(&self) -> Result<Report, String> {
        let library = self.library_path();
        let outputs = self.outputs.display().to_string();
        let path = format!("{library}:{outputs}");
        let environment = [("LEAN_PATH", Path::new(&path))];
        self.apply_checks_mutation()?;
        let outcome = self.compile("SemanticsChecks", &environment)?;
        Ok(report_from_check(&outcome))
    }

    /// Write a mutated checks file into the staged examples tree, if any.
    ///
    /// The staged tree is the checks module's `--root`, so a mutated file there
    /// is still a legal `lean` input; writing it elsewhere would be rejected as
    /// outside the root before any semantic check ran.
    fn apply_checks_mutation(&self) -> Result<(), String> {
        let Some(text) = &self.checks else {
            return Ok(());
        };
        let path = self.examples.join("SemanticsChecks.lean");
        ambient::write(&path, text.as_bytes())
            .map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    /// Compile one fixed module by name from the staged examples tree.
    fn compile(
        &self,
        module: &str,
        environment: &[(&str, &Path)],
    ) -> Result<Bounded, String> {
        let source = self.examples.join(format!("{module}.lean"));
        let olean = self.outputs.join(format!("{module}.olean"));
        self.compile_paths(&source, &self.examples, &olean, environment)
    }

    /// Compile `source` with `lean`, rooted at `root`, writing `olean`.
    fn compile_paths(
        &self,
        source: &Path,
        root: &Path,
        olean: &Path,
        environment: &[(&str, &Path)],
    ) -> Result<Bounded, String> {
        let root_text = root.display().to_string();
        let source_text = source.display().to_string();
        let olean_text = olean.display().to_string();
        bounded::run(
            &self.lean,
            &["-o", &olean_text, "--root", &root_text, &source_text],
            environment,
            &self.package,
            DEADLINE,
        )
        .map_err(|error| format!("PROOF: {error}"))
    }

    /// The fresh library's import path.
    fn library_path(&self) -> String {
        self.package
            .join(".lake/build/lib/lean")
            .display()
            .to_string()
    }

    /// The path to the object file the build should have written.
    #[must_use]
    pub fn olean(&self) -> PathBuf { self.package.join(LIBRARY_OLEAN) }
}

/// Require a pinned binary to exist, naming `make tools` when it does not.
fn require(path: &Path) -> Result<(), String> {
    if path_exists(path).map_err(|error| format!("SETUP: {error}"))? {
        return Ok(());
    }
    Err(format!(
        "SETUP: {} is missing; run `make tools`",
        path.display()
    ))
}

/// Replace exactly one occurrence of `anchor` in `text`.
pub fn replace_once(text: &str, anchor: &str, replacement: &str) -> Result<String, String> {
    let count = text.matches(anchor).count();
    if count != 1 {
        return Err(format!(
            "the anchor occurs {count} times, not exactly once; the source has drifted"
        ));
    }
    Ok(text.replacen(anchor, replacement, 1))
}

/// Copy each trusted package entry into `destination`.
fn copy_entries(destination: &Path) -> Result<(), String> {
    for entry in PACKAGE_ENTRIES {
        let source = repository_path(&format!("lean/{entry}"));
        copy_path(&source, &destination.join(entry))?;
    }
    Ok(())
}

/// Copy the fixed fixtures and checks into `destination`.
///
/// They are staged, not read in place, because a control mutates the checks file
/// and Lean requires every input to lie inside the `--root` it is compiled
/// against.
fn copy_examples(destination: &Path) -> Result<(), String> {
    let source = repository_path("examples/semantics/lean");
    let names = ambient::read_dir_names(&source)
        .map_err(|error| format!("SETUP: cannot list {}: {error}", source.display()))?;
    for name in names {
        copy_path(&source.join(&name), &destination.join(&name))?;
    }
    Ok(())
}

/// Copy a file, or a directory and everything beneath it, excluding `.lake`.
fn copy_path(source: &Path, target: &Path) -> Result<(), String> {
    let metadata = ambient::metadata(source)
        .map_err(|error| format!("SETUP: cannot inspect {}: {error}", source.display()))?;
    if !metadata.is_dir() {
        let bytes = ambient::read(source)
            .map_err(|error| format!("SETUP: cannot read {}: {error}", source.display()))?;
        return ambient::write(target, &bytes)
            .map_err(|error| format!("SETUP: cannot write {}: {error}", target.display()));
    }
    ambient::create_dir(target)
        .map_err(|error| format!("SETUP: cannot create {}: {error}", target.display()))?;
    let names = ambient::read_dir_names(source)
        .map_err(|error| format!("SETUP: cannot list {}: {error}", source.display()))?;
    for name in names {
        if name == ".lake" {
            continue;
        }
        copy_path(&source.join(&name), &target.join(&name))?;
    }
    Ok(())
}

/// Report a failed build as the reason the checks could not run.
fn report_from_build(outcome: &Bounded) -> Report {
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

/// Classify one check outcome. A stream that reached its cap is a failure even
/// on a zero exit: the truncated bytes were not observed in full.
fn report_from_check(outcome: &Bounded) -> Report {
    let result = if outcome.overflowed {
        Err(Rejection::StdoutNotEmpty)
    } else {
        observation::accept_silent_success(outcome.success, &outcome.stdout, &outcome.stderr)
    };
    Report {
        outcome: result,
        stdout: outcome.stdout.clone(),
        stderr: outcome.stderr.clone(),
    }
}
