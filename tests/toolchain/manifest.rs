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

/// The trimmed, unquoted value of one TOML table-header segment.
fn unquote_segment(segment: &str) -> &str {
    let trimmed = segment.trim();
    trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(trimmed)
}

/// The trimmed and unquoted segments of one TOML dotted table key.
fn table_segments(inner: &str) -> Vec<&str> {
    let mut segments = Vec::new();
    let mut start = 0;
    let mut quote: Option<char> = None;
    for (index, character) in inner.char_indices() {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(active), current) if current == active => quote = None,
            (None, '.') => {
                let segment = inner.get(start..index).unwrap_or(inner);
                segments.push(unquote_segment(segment));
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    let last = inner.get(start..).unwrap_or(inner);
    segments.push(unquote_segment(last));
    segments
}

/// The table-header segments of `line`, if it is a manifest header.
///
/// TOML permits whitespace around dotted segments and a trailing comment after
/// a table header, so the header ends at the first closing bracket and the
/// remaining text is either empty or a comment.
fn table_parts(line: &str) -> Option<Vec<&str>> {
    let rest = line.strip_prefix('[')?;
    let (inner, after) = rest.split_once(']')?;
    let remainder = after.trim_start();
    if !(remainder.is_empty() || remainder.starts_with('#')) {
        return None;
    }
    Some(table_segments(inner))
}

/// The entry lines of one `[section]` table of the manifest.
///
/// The manifest is a flat table layout, so a section ends at the next line
/// starting with `[`.
fn section<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let mut inside = false;
    let mut entries = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = table_parts(trimmed)
                .as_deref()
                .is_some_and(|parts| parts.len() == 1 && parts.first().copied() == Some(name));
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

/// The first segment of a trimmed TOML key, unquoted when it is quoted.
fn key_identifier(key: &str) -> &str {
    match key.chars().next() {
        Some(quote @ ('"' | '\'')) => {
            let rest = key.get(quote.len_utf8()..).unwrap_or(key);
            rest.split_once(quote).map_or(rest, |(name, _)| name)
        }
        _ => key.split('.').next().map_or(key, str::trim),
    }
}

/// Whether `line` declares the `regorus` dependency.
///
/// TOML permits quoted dependency keys and dotted keys such as
/// `regorus.version`, so inspect the key rather than the line prefix.
fn is_regorus(line: &str) -> bool {
    let Some((raw_key, _)) = line.split_once('=') else {
        return false;
    };
    let key = raw_key.trim();
    key_identifier(key) == "regorus"
}

/// The `regorus` entry of one manifest table, if the table has one.
fn regorus<'a>(entries: &[&'a str]) -> Option<&'a str> {
    entries.iter().copied().find(|line| is_regorus(line))
}

/// Whether `text` declares `regorus` under a dev-dependency table or subtable.
fn declares_regorus_dev_dependency(text: &str) -> bool {
    let mut in_dev_dependencies = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(parts) = table_parts(trimmed) {
            in_dev_dependencies = matches!(parts.as_slice(), ["dev-dependencies"]);
            if matches!(parts.as_slice(), ["dev-dependencies", "regorus", ..]) {
                return true;
            }
            continue;
        }
        if in_dev_dependencies && is_regorus(trimmed) {
            return true;
        }
    }
    false
}

/// Every way `text` breaks the Regorus manifest contract.
fn faults(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    if declares_regorus_dev_dependency(text) {
        found.push("regorus must not remain a dev-dependency".to_owned());
    }
    let dependencies = section(text, "dependencies");
    let Some(entry) = regorus(&dependencies) else {
        found.push("regorus must be declared under [dependencies]".to_owned());
        return found;
    };
    for expected in [
        "version = \"=0.13.0\"",
        "default-features = false",
        "features = [\"ast\", \"std\"]",
    ] {
        if !entry.contains(expected) {
            found.push(format!(
                "the regorus entry must request {expected}; found {entry}"
            ));
        }
    }
    let features = entry
        .rsplit_once("features = ")
        .map_or(entry, |(_, features)| features)
        .trim_end_matches(" }")
        .trim();
    if features != "[\"ast\", \"std\"]" {
        found.push(format!(
            "the pinned frontend needs exactly the ast and std features; found {features}"
        ));
    }
    found
}

#[test]
fn regorus_is_a_production_dependency_with_only_ast_and_std_features() {
    let found = faults(&manifest());
    assert!(
        found.is_empty(),
        "the Regorus manifest contract is violated: {found:?}"
    );
}

#[test]
fn prohibited_regorus_dev_dependencies_are_rejected() {
    let text = manifest();
    for prohibited in [
        "\n[dev-dependencies]\nregorus = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies.regorus]\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies] # parser test dependency\nregorus = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies.regorus] # parser test dependency\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies]\n'regorus' = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies]\n\"regorus\" = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies]\nregorus.version = \"=0.13.0\"\n",
        "\n[dev-dependencies]\n\"regorus\".version = \"=0.13.0\"\n",
        "\n[dev-dependencies . regorus]\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies . \"regorus\"]\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies.'regorus'] # parser test dependency\nversion = \"=0.13.0\"\n",
    ] {
        let found = faults(&format!("{}{prohibited}", text.trim_end()));
        assert!(
            found
                .iter()
                .any(|fault| fault == "regorus must not remain a dev-dependency"),
            "the prohibited dependency must be reported: {found:?}"
        );
    }
}
