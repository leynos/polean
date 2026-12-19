//! Staging and mutation for the disposable Lean package copy.
//!
//! The runner copies only the trusted package sources and the fixed fixtures and
//! checks into a new directory, never an existing `.lake` tree. A [`Mutation`] is
//! one exact textual edit applied to that copy: the negative controls use it so a
//! control is a single declared edit rather than a second copy of the runner.
//!
//! An anchor must occur exactly once, so a control fails closed when the source it
//! describes has drifted rather than silently replacing nothing.

use std::path::Path;

use crate::{ambient, support::repository_path};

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
    /// The fixed checks file, staged into the examples root before compiling.
    Checks,
}

/// Replace exactly one occurrence of `anchor` in `path`, in place.
///
/// # Errors
///
/// Returns a diagnostic when the file cannot be read or written, or when the
/// anchor does not occur exactly once.
pub fn apply_in_place(path: &Path, anchor: &str, replacement: &str) -> Result<(), String> {
    let text = ambient::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let edited = replace_once(&text, anchor, replacement)?;
    ambient::write(path, edited.as_bytes())
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Replace exactly one occurrence of `anchor` in `text`.
///
/// # Errors
///
/// Returns a diagnostic when `anchor` does not occur exactly once.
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
///
/// # Errors
///
/// Returns a diagnostic when a source is missing or a write fails.
pub fn copy_package(destination: &Path) -> Result<(), String> {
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
///
/// # Errors
///
/// Returns a diagnostic when a source is missing or a write fails.
pub fn copy_examples(destination: &Path) -> Result<(), String> {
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

#[cfg(test)]
mod tests {
    //! Tests for [`super::replace_once`], the guard that keeps a control honest.
    //!
    //! A control whose anchor has drifted must fail closed rather than silently
    //! replacing nothing, and an ambiguous anchor must not be replaced at all.

    use super::replace_once;

    /// An anchor that occurs once is replaced, and the rest is preserved.
    #[test]
    fn a_unique_anchor_is_replaced() -> Result<(), String> {
        let edited = replace_once("a b c", "b", "B")?;
        if edited == "a B c" {
            return Ok(());
        }
        Err(format!("expected `a B c`, got {edited:?}"))
    }

    /// An absent anchor is reported, not silently accepted.
    #[test]
    fn an_absent_anchor_is_reported() {
        let error = replace_once("a b c", "x", "X").err();
        assert!(error.is_some(), "an absent anchor must be rejected");
    }

    /// An ambiguous anchor is rejected rather than replacing the first occurrence.
    #[test]
    fn an_ambiguous_anchor_is_rejected() {
        let error = replace_once("b b", "b", "B").err();
        assert!(error.is_some(), "an ambiguous anchor must be rejected");
    }
}
