//! The layering test (`INV-neutral`): neutral modules name no atom and no
//! profile adapter, and nothing under `src/` uses the frontend's unstable API.
//!
//! The search is deliberately textual and simple. Its non-vacuity check runs
//! the same search over `tenant_write` and requires the atom names to be found,
//! so a search that silently reads nothing cannot pass.

use std::{ffi::OsStr, path::Path};

use cap_std::fs::Dir;

use crate::corpus;

/// The atom names the neutral modules must not mention.
const ATOM_NAMES: [&str; 6] = [
    "same_tenant",
    "write_action",
    "admin_role",
    "owns_resource",
    "locked",
    "unlocked",
];

/// The profile-adapter name the neutral modules must not mention.
const ADAPTER: &str = "tenant_write";

/// The neutral modules, as repository-relative directories or files.
const NEUTRAL: [&str; 5] = [
    "src/frontend/span.rs",
    "src/frontend/diagnostic.rs",
    "src/frontend/regorus.rs",
    "src/frontend/ast",
    "src/frontend/recognizer",
];

/// The pattern that must not occur anywhere under `src/`.
const FORBIDDEN_USE: [&str; 2] = ["regorus::unstable", "get_modules"];

/// The repository root, or a panic naming the failure.
fn repository() -> Dir {
    match corpus::root() {
        Ok(root) => root,
        Err(error) => panic!("{error}"),
    }
}

/// The entries of `directory`, or a panic naming `label`.
fn entries_of(directory: &Dir, label: &Path) -> Vec<cap_std::fs::DirEntry> {
    let entries = match directory.read_dir(".") {
        Ok(entries) => entries,
        Err(error) => panic!("cannot read {}: {error}", label.display()),
    };
    entries
        .map(|next| match next {
            Ok(entry) => entry,
            Err(error) => panic!("cannot read {}: {error}", label.display()),
        })
        .collect()
}

/// Whether `name` names a directory of `directory`, or a panic naming `label`.
fn is_directory(directory: &Dir, name: &OsStr, label: &Path) -> bool {
    match directory.metadata(name) {
        Ok(metadata) => metadata.is_dir(),
        Err(error) => panic!("cannot read {}: {error}", label.display()),
    }
}

/// Open `name` inside `directory`, or a panic naming `label`.
fn open_directory(directory: &Dir, name: &OsStr, label: &Path) -> Dir {
    match directory.open_dir(name) {
        Ok(child) => child,
        Err(error) => panic!("cannot open {}: {error}", label.display()),
    }
}

/// Read one file of the repository, or a panic naming its path.
fn read_text(root: &Dir, path: &Path) -> String {
    match root.read_to_string(path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}

/// Every `*.rs` file under `relative`, as `(relative path, text)` pairs.
fn rust_files(relative: &Path) -> Vec<(String, String)> {
    let root = repository();
    let start = open_directory(&root, relative.as_os_str(), relative);
    let mut found = Vec::new();
    let mut pending = vec![(start, relative.to_path_buf())];
    while let Some((directory, prefix)) = pending.pop() {
        for entry in entries_of(&directory, &prefix) {
            let name = entry.file_name();
            let child = prefix.join(&name);
            if is_directory(&directory, &name, &child) {
                let opened = open_directory(&directory, &name, &child);
                pending.push((opened, child));
            } else if child.extension() == Some(OsStr::new("rs")) {
                let text = read_text(&root, &child);
                found.push((child.to_string_lossy().into_owned(), text));
            }
        }
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    found
}

/// The `(path, text)` pairs of `relative`, which is a file or directory of `src`.
fn src_files(relative: &Path) -> Vec<(String, String)> {
    let root = repository();
    match root.metadata(relative) {
        Ok(metadata) if metadata.is_dir() => rust_files(relative),
        Ok(_) => vec![(
            relative.to_string_lossy().into_owned(),
            read_text(&root, relative),
        )],
        Err(error) => panic!("cannot read {}: {error}", relative.display()),
    }
}

/// Every atom name found in `text`.
fn atom_names(text: &str) -> Vec<&'static str> {
    ATOM_NAMES
        .iter()
        .copied()
        .filter(|name| text.contains(name))
        .collect()
}

/// Every forbidden name found in `text`.
fn forbidden_names(text: &str) -> Vec<String> {
    atom_names(text)
        .into_iter()
        .chain(text.contains(ADAPTER).then_some(ADAPTER))
        .map(str::to_owned)
        .collect()
}

#[test]
fn neutral_modules_name_no_atom_or_profile_adapter() {
    let mut faults = Vec::new();
    for module in NEUTRAL {
        for (path, text) in src_files(Path::new(module)) {
            for name in forbidden_names(&text) {
                faults.push(format!("{path} names `{name}`"));
            }
        }
    }
    assert!(
        faults.is_empty(),
        "neutral modules must not name an atom or the profile adapter: {faults:?}"
    );
}

#[test]
fn nothing_under_src_uses_the_unstable_frontend_api() {
    let mut faults = Vec::new();
    for (path, text) in rust_files(Path::new("src")) {
        for pattern in FORBIDDEN_USE {
            if text.contains(pattern) {
                faults.push(format!("{path} contains `{pattern}`"));
            }
        }
    }
    assert!(
        faults.is_empty(),
        "only the test harness may use the unstable frontend API: {faults:?}"
    );
}

#[test]
fn the_same_search_finds_the_atoms_under_the_profile_adapter() {
    let mut atoms = Vec::new();
    let mut adapters = Vec::new();
    for (path, text) in src_files(Path::new("src/frontend/tenant_write")) {
        for name in atom_names(&text) {
            atoms.push((path.clone(), name));
        }
        if text.contains(ADAPTER) {
            adapters.push((path, ADAPTER));
        }
    }
    for name in ATOM_NAMES {
        assert!(
            atoms.iter().any(|(_, hit)| *hit == name),
            "the search must find atom `{name}` under the profile adapter: {atoms:?}"
        );
    }
    assert!(
        !adapters.is_empty(),
        "the search must find `{ADAPTER}` under the profile adapter"
    );
}
