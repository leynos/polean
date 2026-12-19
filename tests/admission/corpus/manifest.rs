//! The corpus manifest: one JSON object per line, parsed without a derive.
//!
//! The manifest is a machine-readable contract, so it is parsed strictly: an
//! unknown key, a missing key, an unknown stage, an unknown reason code, or an
//! unknown `covers` name is an error rather than something ignored. That is the
//! same fail-closed posture admission enforces, applied to the corpus's own
//! inputs.

use polean::frontend::diagnostic::{ReasonCode, Stage};
use serde_json::{Map, Value as Json};

use crate::inventory::NodeKind;

/// Where a corpus entry's source bytes come from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Origin {
    /// A committed file, named by its repository-relative path.
    File(String),
    /// A source built by a function in [`super::generated`].
    Generated(String),
}

/// What the manifest says a fixture must yield.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Expected {
    /// The fixture is admitted and its rule list equals the named IR file.
    Admitted {
        /// Repository-relative path of the hand-written IR file.
        ir: String,
        /// The IR file's rule list, read once by the corpus loader.
        ///
        /// Parsing happens at the manifest boundary rather than inside the
        /// comparison, so that a comparison is a pure function of its
        /// arguments and an unreadable fixture is reported as a fixture fault
        /// rather than a mismatch.
        rules: Vec<Vec<String>>,
    },
    /// The fixture is rejected at the named stage with the named reason code
    /// and span.
    Rejected {
        /// The stage that must reject the fixture.
        stage: Stage,
        /// The reason code that stage must report.
        code: ReasonCode,
        /// The span the rejection must carry.
        span: ExpectedSpan,
    },
}

/// The source span a rejected fixture must point at.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExpectedSpan {
    /// The whole source, `[0, len)`.
    Whole,
    /// The occurrence-th non-overlapping match of `needle`, counting from zero.
    Needle {
        /// The source text to search for.
        needle: String,
        /// The zero-based occurrence index among non-overlapping matches.
        occurrence: usize,
    },
}

/// One manifest entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// Where the source bytes come from.
    pub origin: Origin,
    /// The AST node kinds this fixture is intended to add to the corpus.
    pub covers: Vec<NodeKind>,
    /// The outcome the fixture must yield.
    pub expected: Expected,
}

impl Entry {
    /// The label used in the observation snapshot and in failure messages.
    #[must_use]
    pub fn label(&self) -> String {
        match &self.origin {
            Origin::File(path) => path.clone(),
            Origin::Generated(name) => format!("examples/admission/generated/{name}"),
        }
    }
}

/// Parse every non-empty line of the manifest.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_entry)
        .collect()
}

/// Parse one manifest line.
fn parse_entry(line: &str) -> Result<Entry, String> {
    let value: Json = serde_json::from_str(line)
        .map_err(|error| format!("manifest line is not JSON: {error}"))?;
    let object = as_object(&value, "manifest entry")?;
    check_keys(object, &["path", "generated", "covers", "expected"])?;
    Ok(Entry {
        origin: parse_origin(object)?,
        covers: parse_covers(object)?,
        expected: parse_expected(object)?,
    })
}

/// Read the entry's origin, requiring exactly one of the two keys.
fn parse_origin(object: &Map<String, Json>) -> Result<Origin, String> {
    match (object.get("path"), object.get("generated")) {
        (Some(path), None) => Ok(Origin::File(string(path, "path")?.to_owned())),
        (None, Some(name)) => Ok(Origin::Generated(string(name, "generated")?.to_owned())),
        _ => Err("a manifest entry needs exactly one of `path` and `generated`".to_owned()),
    }
}

/// Read the entry's declared coverage.
fn parse_covers(object: &Map<String, Json>) -> Result<Vec<NodeKind>, String> {
    let values = object
        .get("covers")
        .and_then(Json::as_array)
        .ok_or_else(|| "a manifest entry needs a `covers` array".to_owned())?;
    values
        .iter()
        .map(|value| {
            let name = string(value, "covers item")?;
            NodeKind::from_name(name)
                .ok_or_else(|| format!("`covers` names an unknown node kind `{name}`"))
        })
        .collect()
}

/// Read the entry's expected outcome.
fn parse_expected(object: &Map<String, Json>) -> Result<Expected, String> {
    let raw = object
        .get("expected")
        .ok_or_else(|| "a manifest entry needs an `expected` object".to_owned())?;
    let expected = as_object(raw, "expected")?;
    match expected.get("outcome").and_then(Json::as_str) {
        Some("admitted") => admitted_expected(expected),
        Some("rejected") => rejected_expected(expected),
        Some(other) => Err(format!("unknown outcome `{other}`")),
        None => Err("an expected object needs an `outcome`".to_owned()),
    }
}

/// Read an admitted entry's IR path.
fn admitted_expected(expected: &Map<String, Json>) -> Result<Expected, String> {
    check_keys(expected, &["outcome", "ir"])?;
    let ir = expected
        .get("ir")
        .ok_or_else(|| "an admitted entry needs an `ir` path".to_owned())?;
    Ok(Expected::Admitted {
        ir: string(ir, "ir")?.to_owned(),
        // The manifest parser sees only the manifest text; the corpus loader
        // reads each named IR file and fills this in.
        rules: Vec::new(),
    })
}

/// Read a rejected entry's stage, reason code, and expected span.
fn rejected_expected(expected: &Map<String, Json>) -> Result<Expected, String> {
    let (stage, code, span) = rejected_texts(expected)?;
    Ok(Expected::Rejected {
        stage: Stage::from_wire(stage).ok_or_else(|| format!("unknown stage `{stage}`"))?,
        code: ReasonCode::from_wire(code).ok_or_else(|| format!("unknown reason code `{code}`"))?,
        span,
    })
}

/// Read a rejected entry's stage and code texts and its span. All three are
/// read, and the texts must be strings, before either is looked up, so a
/// missing code is reported ahead of an unknown stage.
fn rejected_texts(expected: &Map<String, Json>) -> Result<(&str, &str, ExpectedSpan), String> {
    check_keys(expected, &["outcome", "stage", "code", "span"])?;
    let stage = required_text(expected, "stage", "a rejected entry needs a `stage`")?;
    let code = required_text(expected, "code", "a rejected entry needs a `code`")?;
    let span = expected
        .get("span")
        .ok_or_else(|| "a rejected entry needs a `span`".to_owned())?;
    Ok((stage, code, parse_span(span)?))
}

/// Read a rejected entry's expected span.
fn parse_span(value: &Json) -> Result<ExpectedSpan, String> {
    match value {
        Json::String(text) if text.as_str() == "whole" => Ok(ExpectedSpan::Whole),
        Json::String(other) => Err(format!("unknown span `{other}`")),
        Json::Object(object) => {
            check_keys(object, &["needle", "occurrence"])?;
            let needle = string(
                object
                    .get("needle")
                    .ok_or_else(|| "a needle span needs a `needle`".to_owned())?,
                "needle",
            )?;
            if needle.is_empty() {
                return Err("a needle span needs a non-empty `needle`".to_owned());
            }
            let occurrence = object
                .get("occurrence")
                .and_then(Json::as_u64)
                .ok_or_else(|| "a needle span needs an integer `occurrence`".to_owned())?;
            Ok(ExpectedSpan::Needle {
                needle: needle.to_owned(),
                occurrence: usize::try_from(occurrence)
                    .map_err(|error| format!("`occurrence` is too large: {error}"))?,
            })
        }
        _ => Err("`span` must be `\"whole\"` or a needle object".to_owned()),
    }
}

/// Read the string member `key`, or fail with `missing` when it is absent.
fn required_text<'a>(
    object: &'a Map<String, Json>,
    key: &str,
    missing: &str,
) -> Result<&'a str, String> {
    let value = object.get(key).ok_or_else(|| missing.to_owned())?;
    string(value, key)
}

/// Require `value` to be an object.
fn as_object<'a>(value: &'a Json, what: &str) -> Result<&'a Map<String, Json>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{what} is not an object"))
}

/// Require `value` to be a string.
fn string<'a>(value: &'a Json, what: &str) -> Result<&'a str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("{what} is not a string"))
}

/// Reject every key outside `permitted`.
fn check_keys(object: &Map<String, Json>, permitted: &[&str]) -> Result<(), String> {
    for key in object.keys() {
        if !permitted.contains(&key.as_str()) {
            return Err(format!("unknown manifest key `{key}`"));
        }
    }
    Ok(())
}
