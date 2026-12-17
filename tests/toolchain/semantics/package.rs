//! Build a fresh copy of the trusted Lean package and run the fixed checks.
//!
//! The runner copies only the trusted package sources and configuration into a
//! new directory under `target/polean-semantics/`, never an existing `.lake`
//! tree, so an old `.olean` cannot make a broken library look built. It then
//! builds the explicit `Polean` target and requires its object file. Finally it
//! compiles the fixed fixtures and checks with the absolute pinned `lean`, an
//! explicit fresh import path, and separately captured streams.
//!
//! A [`crate::semantics::staging::Mutation`] may replace one exact substring in
//! one package source or in the fixed checks file; the staging module owns that
//! seam so a control is a single declared edit rather than a second copy of this
//! runner.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use super::{
    bounded::{self, Bounded},
    observation::{self, Rejection},
    staging::{self, Mutation, MutationTarget},
};
use crate::{ambient, scratch::Scratch, smoke::pinned_lean, support::path_exists};

/// How long one Lean build or check may run.
///
/// Lake builds the whole library in a few seconds from cold and each check
/// compiles in a few more on an idle host, so this bound is generous for a
/// loaded one while still reporting a runaway proof promptly.
pub const DEADLINE: Duration = Duration::from_secs(300);

/// The object files a successful `Polean` build must write.
///
/// The library's three modules and its import root are each required. Lake
/// writes them together, so a build that reports success but omits one built
/// nothing observable; checking them all stops a stale or partial build from
/// looking fresh.
const LIBRARY_OLEANS: &[&str] = &[
    ".lake/build/lib/lean/Polean.olean",
    ".lake/build/lib/lean/Polean/TenantWrite/Model.olean",
    ".lake/build/lib/lean/Polean/TenantWrite/Semantics.olean",
    ".lake/build/lib/lean/Polean/TenantWrite/Abstraction.olean",
];

/// One `lean` compilation: which source, which root, and where to write.
///
/// Grouping the three paths keeps [`Package::compile_paths`]'s signature small
/// and makes the unit named once.
struct Compile<'a> {
    /// The source file to compile.
    source: &'a Path,
    /// The `--root` the source must lie beneath.
    root: &'a Path,
    /// Where `lean` writes the object file.
    olean: &'a Path,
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
    root: PathBuf,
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
    pub fn prepare() -> Result<Self, String> { Self::prepare_with(&[]) }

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
    pub fn prepare_with(mutations: &[Mutation]) -> Result<Self, String> {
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
        staging::copy_package(&package)?;
        staging::copy_examples(&examples)?;
        let mut prepared = Self {
            _scratch: scratch,
            lean,
            lake,
            root: package,
            outputs,
            examples,
            checks: None,
        };
        prepared.stage(mutations)?;
        Ok(prepared)
    }

    /// Apply each mutation: a package source now, or the checks file for later.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic when a target cannot be read or written, or when an
    /// anchor has drifted.
    fn stage(&mut self, mutations: &[Mutation]) -> Result<(), String> {
        for edit in mutations {
            match edit.path {
                MutationTarget::Package(relative) => {
                    let path = self.root.join(relative);
                    staging::apply_in_place(&path, edit.anchor, edit.replacement)?;
                }
                MutationTarget::Checks => self.stage_checks(edit)?,
            }
        }
        Ok(())
    }

    /// Read the staged checks file, apply the mutation, and hold the result.
    fn stage_checks(&mut self, mutation: &Mutation) -> Result<(), String> {
        let source = self.examples.join("SemanticsChecks.lean");
        let text = ambient::read_to_string(&source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        self.checks = Some(staging::replace_once(
            &text,
            mutation.anchor,
            mutation.replacement,
        )?);
        Ok(())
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
        for relative in LIBRARY_OLEANS {
            let olean = self.root.join(relative);
            if !path_exists(&olean).map_err(|error| format!("PROOF: {error}"))? {
                return Ok(Report {
                    outcome: Err(Rejection::Failed),
                    stdout: outcome.stdout.clone(),
                    stderr: format!(
                        "{}\nthe build reported success but {} is absent; the target did not build",
                        String::from_utf8_lossy(&outcome.stderr),
                        olean.display()
                    )
                    .into_bytes(),
                });
            }
        }
        Ok(Report::accepted(&outcome))
    }

    /// Run the pinned Lake build of `Polean`, bounded.
    fn run_lake_build(&self) -> Result<Bounded, String> {
        let directory = self.root.display().to_string();
        let job = bounded::Job {
            program: &self.lake,
            arguments: &["--dir", &directory, "build", "Polean"],
            environment: &[],
            cwd: &self.root,
        };
        bounded::run(&job, DEADLINE).map_err(|error| format!("PROOF: {error}"))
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
        let (outcome, olean) = self.compile("SemanticsFixtures", &environment)?;
        if outcome.success && !outcome.overflowed {
            if path_exists(&olean).map_err(|error| format!("PROOF: {error}"))? {
                return Ok(None);
            }
            return Ok(Some(missing_output(&outcome, &olean)));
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
        let (outcome, olean) = self.compile("SemanticsChecks", &environment)?;
        if outcome.success && !outcome.overflowed {
            if !path_exists(&olean).map_err(|error| format!("PROOF: {error}"))? {
                return Ok(missing_output(&outcome, &olean));
            }
        }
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

    /// Compile one fixed module by name from the staged examples tree,
    /// returning its outcome and the object file it should have written.
    fn compile(
        &self,
        module: &str,
        environment: &[(&str, &Path)],
    ) -> Result<(Bounded, PathBuf), String> {
        let source = self.examples.join(format!("{module}.lean"));
        let olean = self.outputs.join(format!("{module}.olean"));
        let unit = Compile {
            source: &source,
            root: &self.examples,
            olean: &olean,
        };
        self.compile_paths(&unit, environment)
            .map(|outcome| (outcome, olean))
    }

    /// Compile one unit with `lean`.
    fn compile_paths(
        &self,
        unit: &Compile<'_>,
        environment: &[(&str, &Path)],
    ) -> Result<Bounded, String> {
        let root_text = unit.root.display().to_string();
        let source_text = unit.source.display().to_string();
        let olean_text = unit.olean.display().to_string();
        let job = bounded::Job {
            program: &self.lean,
            arguments: &["-o", &olean_text, "--root", &root_text, &source_text],
            environment,
            cwd: &self.root,
        };
        bounded::run(&job, DEADLINE).map_err(|error| format!("PROOF: {error}"))
    }

    /// The fresh library's import path.
    fn library_path(&self) -> String {
        self.root.join(".lake/build/lib/lean").display().to_string()
    }

    /// The path to the library root's object file the build should have
    /// written.
    #[must_use]
    pub fn olean(&self) -> PathBuf { self.root.join(LIBRARY_OLEANS[0]) }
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

/// Report a successful run that wrote no object file as a failure.
///
/// A zero exit with no artefact built nothing observable, so a stale or empty
/// compilation cannot be accepted as fresh evidence.
fn missing_output(outcome: &Bounded, olean: &Path) -> Report {
    Report {
        outcome: Err(Rejection::Failed),
        stdout: outcome.stdout.clone(),
        stderr: format!(
            "{}\nthe compile reported success but {} is absent; it built nothing",
            String::from_utf8_lossy(&outcome.stderr),
            olean.display()
        )
        .into_bytes(),
    }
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
