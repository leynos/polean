//! The manifest contract for the production Regorus dependency.
//!
//! `regorus` is the parser `polean` runs on attacker-chosen bytes, so its
//! manifest entry is part of the trust boundary: it is a production
//! dependency at the exact pin with only the `ast` and `std` features. This
//! test reads `Cargo.toml` as text so an added feature or a moved entry fails
//! without adding a TOML parser to the test dependencies.

use crate::{ambient, support::repository_path};

/// The manifest text, or a panic naming the path.
fn manifest() -> String {
    let path = repository_path("Cargo.toml");
    match ambient::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("{} must be readable: {error}", path.display()),
    }
}

/// The entry lines of one `[section]` table of the manifest.
///
/// The manifest is a flat table layout, so a section ends at the next line
/// starting with `[`.
fn section<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("[{name}]");
    let mut inside = false;
    let mut entries = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == header;
            continue;
        }
        if !inside {
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        entries.push(trimmed);
    }
    entries
}

/// The `regorus` entry of one manifest table, if the table has one.
fn regorus<'a>(entries: &[&'a str]) -> Option<&'a str> {
    entries
        .iter()
        .copied()
        .find(|line| line.starts_with("regorus =") || line.starts_with("regorus="))
}

#[test]
fn regorus_is_a_production_dependency_with_only_ast_and_std_features() {
    let text = manifest();
    let dependencies = section(&text, "dependencies");
    let dev_dependencies = section(&text, "dev-dependencies");
    assert!(
        regorus(&dev_dependencies).is_none(),
        "regorus must not remain a dev-dependency"
    );
    let Some(entry) = regorus(&dependencies) else {
        panic!("regorus must be declared under [dependencies]");
    };
    for expected in [
        "version = \"=0.13.0\"",
        "default-features = false",
        "features = [\"ast\", \"std\"]",
    ] {
        assert!(
            entry.contains(expected),
            "the regorus entry must request {expected}; found {entry}"
        );
    }
    let features = entry
        .rsplit("features = ")
        .next()
        .unwrap_or_else(|| panic!("the regorus entry must state its features: {entry}"));
    assert_eq!(
        features.trim_end_matches(" }").trim(),
        "[\"ast\", \"std\"]",
        "the pinned frontend needs exactly the ast and std features"
    );
}
