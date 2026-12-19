//! Corpus helpers shared by the test modules.
//!
//! Each helper panics with the underlying read or parse failure, so a broken
//! fixture names itself rather than surfacing as an unrelated assertion in the
//! test that happened to read it first. [`decide`] is the one entry point for
//! admission: it runs the production pipeline and records the production
//! rejection, so every harness module compares against the same outcome shape.

use polean::{
    frontend::{
        diagnostic::Rejection,
        recognizer::{classify, recognize},
        span::SpanBasis,
        tenant_write::{self, Admitted, canonical_tokens},
    },
    ir::{Atom, Policy, Rule},
    source::{PolicySource, SourceError},
};

use crate::corpus::{self, Entry, Expected, ExpectedSpan, Profile, ReasonCode, Stage};

/// The parsed manifest, or a panic naming the first parse failure.
pub fn manifest() -> Vec<Entry> {
    match corpus::entries() {
        Ok(entries) => entries,
        Err(error) => panic!("the admission corpus must load: {error}"),
    }
}

/// The profile contract, or a panic naming the parse failure.
pub fn profile() -> Profile {
    match corpus::profile_contract() {
        Ok(profile) => profile,
        Err(error) => panic!("the profile must parse: {error}"),
    }
}

/// The source of one entry, or a panic naming the read failure.
pub fn source(entry: &Entry) -> String {
    match corpus::source(entry) {
        Ok(source) => source,
        Err(error) => panic!("{error}"),
    }
}

/// What admission decided about one source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Production admission admitted the source.
    Admitted(Admitted),
    /// Production admission rejected the source.
    Rejected(Rejection),
    /// Production ingestion refused the source before admission. The rejection
    /// comes from classifying the raw bytes the recognizer reads.
    NotIngested(Rejection),
}

impl Outcome {
    /// The rejection, if admission or ingestion refused the source.
    #[must_use]
    pub const fn rejection(&self) -> Option<Rejection> {
        match self {
            Self::Admitted(_) => None,
            Self::Rejected(rejection) | Self::NotIngested(rejection) => Some(*rejection),
        }
    }
}

/// Run production admission on `source`, or report a harness failure.
///
/// A source holding a NUL byte is refused by [`PolicySource`] before admission
/// runs, so the harness admits the prefix the pinned frontend reads and
/// classifies the refusal the recognizer gives on the submitted bytes. Every
/// other source goes through [`tenant_write::admit`] unchanged.
///
/// # Errors
///
/// Returns a description when ingestion refuses a source for a reason other
/// than a NUL, when the prefix before a NUL is rejected, or when the recognizer
/// accepts the bytes holding a NUL.
pub fn decide(source: &str) -> Result<Outcome, String> {
    match PolicySource::from_bytes(source.as_bytes().to_vec()) {
        Ok(ingested) => Ok(match tenant_write::admit(&ingested) {
            Ok(admitted) => Outcome::Admitted(admitted),
            Err(rejection) => Outcome::Rejected(rejection),
        }),
        Err(SourceError::Nul { offset }) => not_ingested(source, offset),
        Err(error) => Err(format!("the source does not ingest: {error}")),
    }
}

/// Classify the refusal the recognizer gives for bytes holding a NUL.
fn not_ingested(source: &str, offset: usize) -> Result<Outcome, String> {
    let prefix = source
        .get(..offset)
        .ok_or_else(|| format!("the NUL offset {offset} is not a character boundary"))?;
    let ingested = PolicySource::from_bytes(prefix.as_bytes().to_vec())
        .map_err(|error| format!("the prefix before the NUL does not ingest: {error}"))?;
    let admitted = tenant_write::admit(&ingested)
        .map_err(|rejection| format!("the prefix before the NUL was rejected: {rejection}"))?;
    let tokens = canonical_tokens(admitted.policy());
    let bytes = tokens.bytes();
    match recognize(source.as_bytes(), &bytes, tokens.needs_newline()) {
        Ok(offsets) => Err(format!(
            "the recognizer accepted a source with a NUL at byte {offset}: {offsets:?}"
        )),
        Err(stop) => Ok(Outcome::NotIngested(classify(source, stop))),
    }
}

/// How one outcome compares with the outcome its manifest entry states.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Comparison {
    /// The outcome matches the manifest entry.
    Match,
    /// The outcome differs; the string describes the disagreement.
    Mismatch(String),
}

/// The expected rejection fields of a manifest entry.
struct ExpectedRejection<'a> {
    /// The expected stage.
    stage: Stage,
    /// The expected closed reason code.
    code: ReasonCode,
    /// The expected span description.
    span: &'a ExpectedSpan,
    /// The source against which an expected span is resolved.
    source: &'a str,
}

/// Compare `outcome` with the manifest entry's `expected` outcome, resolving
/// any expected span against `source`.
#[must_use]
pub fn compare(expected: &Expected, outcome: &Outcome, source: &str) -> Comparison {
    match expected {
        Expected::Admitted { rules, .. } => compare_admitted(rules, outcome),
        Expected::Rejected { stage, code, span } => compare_rejected(
            &ExpectedRejection {
                stage: *stage,
                code: *code,
                span,
                source,
            },
            outcome,
        ),
    }
}

/// Compare an outcome with a manifest entry that expects admission.
fn compare_admitted(rules: &[Vec<String>], outcome: &Outcome) -> Comparison {
    match outcome {
        Outcome::Admitted(admitted) => {
            let actual = policy_rules(admitted.policy());
            if actual == *rules {
                Comparison::Match
            } else {
                Comparison::Mismatch(format!(
                    "admission admitted {actual:?}, expected the manifest's {rules:?}"
                ))
            }
        }
        Outcome::Rejected(rejection) | Outcome::NotIngested(rejection) => {
            Comparison::Mismatch(format!("admission rejected the source: {rejection}"))
        }
    }
}

/// The byte range and basis an expected span resolves to in `source`.
fn resolve_span(
    stage: Stage,
    span: &ExpectedSpan,
    source: &str,
) -> Result<(usize, usize, SpanBasis), String> {
    match span {
        ExpectedSpan::Whole => Ok((0, source.len(), SpanBasis::WholeSource)),
        ExpectedSpan::Needle { needle, occurrence } => {
            let Some((start, _)) = source.match_indices(needle.as_str()).nth(*occurrence) else {
                return Err(format!(
                    "the fixture has no occurrence {occurrence} of needle `{needle}`"
                ));
            };
            let end = start + needle.len();
            let basis = match stage {
                Stage::Recognizer => SpanBasis::Recognizer,
                Stage::Profile => SpanBasis::Frontend,
                other => {
                    return Err(format!(
                        "a needle span cannot rest on stage {}",
                        other.as_wire()
                    ));
                }
            };
            Ok((start, end, basis))
        }
    }
}

/// Compare one rejection with the resolved expectation.
fn compare_rejection(
    expected: &ExpectedRejection<'_>,
    resolved: (usize, usize, SpanBasis),
    rejection: &Rejection,
) -> Comparison {
    let (expected_start, expected_end, expected_basis) = resolved;
    if rejection.stage() != expected.stage || rejection.code() != expected.code {
        return Comparison::Mismatch(format!(
            "admission rejected at {}/{}, expected {}/{}",
            rejection.stage().as_wire(),
            rejection.code().as_wire(),
            expected.stage.as_wire(),
            expected.code.as_wire()
        ));
    }
    let span = rejection.span();
    let actual = (
        usize::try_from(span.start()).ok(),
        usize::try_from(span.end()).ok(),
    );
    if actual != (Some(expected_start), Some(expected_end)) {
        return Comparison::Mismatch(format!(
            "admission rejected with span [{}, {}), expected [{expected_start}, {expected_end})",
            span.start(),
            span.end()
        ));
    }
    if rejection.basis() != expected_basis {
        return Comparison::Mismatch(format!(
            "the rejection basis is {:?}, expected {expected_basis:?}",
            rejection.basis()
        ));
    }
    Comparison::Match
}

/// Compare an outcome with a manifest entry that expects a rejection.
fn compare_rejected(expected: &ExpectedRejection<'_>, outcome: &Outcome) -> Comparison {
    let resolved = match resolve_span(expected.stage, expected.span, expected.source) {
        Ok(resolved) => resolved,
        Err(detail) => return Comparison::Mismatch(detail),
    };
    match outcome {
        Outcome::Admitted(admitted) => Comparison::Mismatch(format!(
            "admission admitted {:?}, expected {}/{}",
            policy_rules(admitted.policy()),
            expected.stage.as_wire(),
            expected.code.as_wire()
        )),
        Outcome::Rejected(rejection) | Outcome::NotIngested(rejection) => {
            compare_rejection(expected, resolved, rejection)
        }
    }
}

/// The atom names of `policy`, one vector per rule.
#[must_use]
pub fn policy_rules(policy: &Policy) -> Vec<Vec<String>> {
    policy
        .rules()
        .iter()
        .map(|rule| {
            rule.atoms()
                .iter()
                .map(|atom| atom.name_str().to_owned())
                .collect()
        })
        .collect()
}

/// The registered atom called `name`.
///
/// # Panics
///
/// Panics when `name` is not one of the profile's registered atoms.
#[must_use]
pub fn atom_named(name: &str) -> Atom {
    for atom in Atom::ALL {
        if atom.name_str() == name {
            return atom;
        }
    }
    panic!("no registered atom is named `{name}`");
}

/// Build the policy a rule list names.
///
/// # Panics
///
/// Panics when a rule names an unregistered atom, is empty, holds more atoms
/// than the profile permits, or the list holds more rules than it permits.
#[must_use]
pub fn policy(ir: &[Vec<String>]) -> Policy {
    let mut rules = Vec::with_capacity(ir.len());
    for rule in ir {
        let atoms: Vec<Atom> = rule.iter().map(|name| atom_named(name)).collect();
        match Rule::new(atoms) {
            Ok(built) => rules.push(built),
            Err(error) => panic!("the rule list is outside the profile: {error}"),
        }
    }
    match Policy::new(rules) {
        Ok(policy) => policy,
        Err(error) => panic!("the rule list is outside the profile: {error}"),
    }
}
