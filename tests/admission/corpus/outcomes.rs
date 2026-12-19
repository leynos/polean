//! O3: every fixture yields the outcome its manifest entry states.
//!
//! The manifest is the corpus's own contract. This module runs production
//! admission on each fixture, compares the outcome with its manifest entry,
//! and reports every disagreement together. An admitted fixture is then
//! checked twice more: the witness confirms the recognizer's offsets
//! independently (O4), and the pinned lexer confirms the canonical tokens (O7).

use polean::{
    frontend::{
        diagnostic::Rejection,
        recognizer::{confirm, recognize},
        span::SpanBasis,
        tenant_write::{Tokens, canonical_tokens},
    },
    ir::{Atom, Policy, Rule},
    source::{PolicySource, SourceError},
};

use crate::{
    corpus::{self, Entry, Expected, ExpectedSpan, Origin, ReasonCode, Stage},
    recognizer,
    support::{Comparison, Outcome, compare, decide, manifest},
};

/// Read the fixture source an entry names, or panic with the read error.
fn source_of(entry: &Entry) -> String {
    match corpus::source(entry) {
        Ok(source) => source,
        Err(error) => panic!("{error}"),
    }
}

/// The failure message for a rejection span that is not inside the source.
fn span_problem(label: &str, refusal: Option<Rejection>, len: usize) -> Option<String> {
    let rejection = refusal?;
    let span = rejection.span();
    let start = usize::try_from(span.start()).unwrap_or(usize::MAX);
    let end = usize::try_from(span.end()).unwrap_or(usize::MAX);
    if start <= end && end <= len {
        return None;
    }
    Some(format!(
        "{label}: the rejection span [{start}, {end}) is not inside the source"
    ))
}

/// The source and canonical tokens an admitted fixture is checked against.
#[derive(Clone, Copy)]
struct CheckedSource<'a> {
    /// The admitted source text.
    source: &'a str,
    /// The policy's canonical tokens.
    tokens: &'a Tokens,
}

/// One pass over the corpus, accumulating faults rather than stopping at the
/// first, so a reviewer sees every disagreement at once.
struct Checker {
    /// The faults found so far.
    failures: Vec<String>,
}

impl Checker {
    /// Record one failure for `entry`.
    fn fail(&mut self, entry: &Entry, detail: &str) {
        self.failures.push(format!("{}: {detail}", entry.label()));
    }

    /// Check one fixture against its manifest entry.
    fn fixture(&mut self, entry: &Entry) {
        let source = source_of(entry);
        let Some(outcome) = self.decide(entry, &source) else {
            return;
        };
        if let Some(problem) = span_problem(&entry.label(), outcome.rejection(), source.len()) {
            self.failures.push(problem);
        }
        match compare(&entry.expected, &outcome, &source) {
            Comparison::Match => self.admitted(entry, &source, &outcome),
            Comparison::Mismatch(detail) => self.fail(entry, &detail),
        }
    }

    /// Run production admission for one entry, recording a decision failure.
    fn decide(&mut self, entry: &Entry, source: &str) -> Option<Outcome> {
        match decide(source) {
            Ok(outcome) => Some(outcome),
            Err(error) => {
                self.fail(entry, &error);
                None
            }
        }
    }

    /// Re-check an admitted source with the recognizer, the witness, and the
    /// pinned lexer.
    ///
    /// A manifest match that admitted the source must come with recognizer
    /// offsets; one without them is itself a fault, because it means admission
    /// accepted a source whose canonical spelling was never checked.
    fn admitted(&mut self, entry: &Entry, source: &str, outcome: &Outcome) {
        let Outcome::Admitted(admitted) = outcome else {
            return;
        };
        let tokens = canonical_tokens(admitted.policy());
        let checked = CheckedSource {
            source,
            tokens: &tokens,
        };
        let Some(offsets) = self.offsets(entry, checked) else {
            return;
        };
        self.check_witness(entry, checked, &offsets);
        self.check_lexer(entry, checked);
    }

    /// Recognise the canonical tokens, recording a recognizer refusal.
    fn offsets(&mut self, entry: &Entry, checked: CheckedSource<'_>) -> Option<Vec<usize>> {
        let bytes = checked.tokens.bytes();
        match recognize(
            checked.source.as_bytes(),
            &bytes,
            checked.tokens.needs_newline(),
        ) {
            Ok(offsets) => Some(offsets),
            Err(stop) => {
                self.fail(entry, &format!("recognizer refused at byte {stop}"));
                None
            }
        }
    }

    /// Confirm the recognizer's offsets with the independent witness.
    fn check_witness(&mut self, entry: &Entry, checked: CheckedSource<'_>, offsets: &[usize]) {
        let bytes = checked.tokens.bytes();
        if let Err(fault) = confirm(
            checked.source.as_bytes(),
            &bytes,
            checked.tokens.needs_newline(),
            offsets,
        ) {
            self.fail(entry, &format!("witness refused: {fault}"));
        }
    }

    /// Confirm the canonical tokens with the pinned lexer.
    fn check_lexer(&mut self, entry: &Entry, checked: CheckedSource<'_>) {
        let bytes = checked.tokens.bytes();
        if let Err(detail) = recognizer::cross_check(checked.source, &bytes) {
            self.fail(entry, &format!("pinned lexer disagrees: {detail}"));
        }
    }
}

/// Check every manifest entry, returning the faults found.
fn check_corpus() -> Vec<String> {
    let entries = manifest();
    let mut checker = Checker {
        failures: Vec::new(),
    };
    for entry in &entries {
        checker.fixture(entry);
    }
    checker.failures
}

#[test]
fn every_fixture_yields_its_manifest_outcome() {
    let failures = check_corpus();
    if !failures.is_empty() {
        let shown = failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        panic!(
            "{} faults while checking the corpus; first faults:\n{shown}",
            failures.len()
        );
    }
}

/// The `nul_in_comment` fixture is refused by ingestion and by the recognizer.
///
/// Production ingestion refuses a NUL byte before the frontend runs, so the
/// production pipeline never sees this source. The fixture still belongs to the
/// corpus because it records the pattern the recognizer refuses on raw bytes:
/// the harness admits the prefix the pinned frontend reads, admits the
/// baseline rule list, and then the recognizer stops at the NUL.
/// Assert the source shape of the `nul_in_comment` fixture and return the
/// byte offset of its NUL.
fn assert_nul_fixture_source(source: &str) -> usize {
    let Some(nul) = source.find('\u{0}') else {
        panic!("the fixture must contain a NUL");
    };
    assert!(
        source
            .get(..nul)
            .is_some_and(|prefix| prefix.contains("package authz")),
        "the admissible prefix must come before the NUL"
    );
    assert!(
        source
            .get(nul..)
            .is_some_and(|tail| tail.contains("input.subject.role")),
        "the hidden trailing syntax must come after the NUL"
    );
    match PolicySource::from_bytes(source.as_bytes().to_vec()) {
        Err(SourceError::Nul { offset }) => {
            assert_eq!(offset, nul, "ingestion must refuse at the NUL");
        }
        other => panic!("ingestion must refuse the NUL, got {other:?}"),
    }
    assert!(
        crate::frontend::parse(source).is_ok(),
        "the pinned frontend alone reads the NUL as end of input and parses the prefix"
    );
    nul
}

#[test]
fn a_nul_in_a_trailing_comment_is_refused_before_the_frontend() {
    let entry = Entry {
        origin: Origin::Generated("nul_in_comment".to_owned()),
        covers: Vec::new(),
        expected: Expected::Rejected {
            stage: Stage::Recognizer,
            code: ReasonCode::TriviaByte,
            span: ExpectedSpan::Needle {
                needle: "\u{0}".to_owned(),
                occurrence: 0,
            },
        },
    };
    let source = match corpus::source(&entry) {
        Ok(source) => source,
        Err(error) => panic!("{error}"),
    };
    let nul = assert_nul_fixture_source(&source);
    let outcome = match decide(&source) {
        Ok(outcome) => outcome,
        Err(error) => panic!("{error}"),
    };
    let rejection = match outcome {
        Outcome::NotIngested(rejection) => rejection,
        other => panic!("production ingestion must refuse the source, got {other:?}"),
    };
    assert_eq!(
        rejection.stage(),
        Stage::Recognizer,
        "the NUL is the recognizer's refusal, not the frontend's"
    );
    assert_eq!(
        rejection.code(),
        ReasonCode::TriviaByte,
        "a NUL outside a comment body is trivia.byte"
    );
    assert_eq!(
        (
            usize::try_from(rejection.span().start()).ok(),
            usize::try_from(rejection.span().end()).ok()
        ),
        (Some(nul), Some(nul + 1)),
        "the refusal must point at the NUL itself"
    );
    assert_eq!(
        rejection.basis(),
        SpanBasis::Recognizer,
        "the NUL refusal rests on the recognizer's bytes"
    );
    assert_eq!(
        compare(&entry.expected, &outcome, &source),
        Comparison::Match,
        "the production outcome must match the manifest"
    );
}

/// A policy whose `locked` and `unlocked` atoms are exchanged.
fn swap_locks(policy: &Policy) -> Option<Policy> {
    let mut changed = false;
    let mut rules = Vec::with_capacity(policy.rules().len());
    for rule in policy.rules() {
        let atoms: Vec<Atom> = rule
            .atoms()
            .iter()
            .map(|atom| match atom {
                Atom::Locked => {
                    changed = true;
                    Atom::Unlocked
                }
                Atom::Unlocked => {
                    changed = true;
                    Atom::Locked
                }
                other => *other,
            })
            .collect();
        match Rule::new(atoms) {
            Ok(built) => rules.push(built),
            Err(error) => panic!("swapping atoms keeps the body length: {error}"),
        }
    }
    if !changed {
        return None;
    }
    match Policy::new(rules) {
        Ok(swapped) => Some(swapped),
        Err(error) => panic!("swapping atoms keeps the rule count: {error}"),
    }
}

/// Whether a swapped-lock rendering of `entry` is refused, if the entry
/// admits a policy that names a lock atom.
fn swapped_lock_refusal(entry: &Entry) -> Option<bool> {
    let Expected::Admitted { .. } = &entry.expected else {
        return None;
    };
    let source = source_of(entry);
    let Ok(Outcome::Admitted(admitted)) = decide(&source) else {
        return None;
    };
    let swapped = swap_locks(admitted.policy())?;
    let tokens = canonical_tokens(&swapped);
    let bytes = tokens.bytes();
    Some(recognize(source.as_bytes(), &bytes, tokens.needs_newline()).is_err())
}

#[test]
fn a_swapped_renderer_is_refused_by_the_corpus() {
    let mut checked = Vec::new();
    let mut accepted = Vec::new();
    for entry in manifest() {
        let Some(refused) = swapped_lock_refusal(&entry) else {
            continue;
        };
        checked.push(entry.label());
        if !refused {
            accepted.push(entry.label());
        }
    }
    assert!(
        !checked.is_empty(),
        "the corpus must admit a fixture naming a lock atom"
    );
    assert!(
        accepted.is_empty(),
        "a renderer naming the swapped atom must refuse every lock fixture; accepted: {accepted:?}"
    );
}

/// The v0-sensitive fixture pins admission to a Rego v1 engine.
///
/// Because the profile requires `import rego.v1`, which turns on v1 parsing
/// regardless of the engine setting, no admitted fixture can distinguish the
/// configuration. This fixture omits the import and uses a single-literal `if`
/// body: the production v1 frontend parses it, while a v0-configured engine
/// refuses it, and the walk rejects the parsed module at `import.shape`.
#[test]
fn the_v0_sensitive_fixture_distinguishes_the_v1_engine() {
    let path = "examples/admission/engine/v1-literal-body.rego";
    let source = match corpus::read_text(path) {
        Ok(source) => source,
        Err(error) => panic!("{error}"),
    };
    assert!(
        crate::frontend::parse(&source).is_ok(),
        "the production v1 frontend must parse the single-literal `if` body"
    );
    assert!(
        crate::frontend::parse_v0(&source).is_err(),
        "a v0-configured engine must refuse the fixture"
    );
    let expected = Expected::Rejected {
        stage: Stage::Profile,
        code: ReasonCode::ImportShape,
        span: ExpectedSpan::Whole,
    };
    let outcome = match decide(&source) {
        Ok(outcome) => outcome,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(
        compare(&expected, &outcome, &source),
        Comparison::Match,
        "the production v1 outcome must match the manifest"
    );
    let rejected = matches!(
        &outcome,
        Outcome::Rejected(rejection)
            if rejection.stage() == Stage::Profile && rejection.code() == ReasonCode::ImportShape
    );
    assert!(
        rejected,
        "the walk must reject the v0-sensitive fixture at import.shape"
    );
}
