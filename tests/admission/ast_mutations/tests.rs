//! The O2 sweep: every mutant of every parsed fixture is rejected.
//!
//! The test is data-driven over the manifest, so a fixture that stops parsing
//! silently leaves the sweep, and a class that loses its last mutant fails the
//! non-vacuity assertion rather than passing with nothing to check. The counts
//! are a snapshot so a change in the shape of the sweep is reviewed rather than
//! printed.

use std::collections::BTreeMap;

use polean::{frontend::ast, source::PolicySource};

use crate::{
    ast_mutations::{self, Class, Mutant},
    corpus::{Entry, Expected, ReasonCode, Stage},
    support::{Comparison, compare, decide, manifest, source},
};

/// A reviewable failure message for one mutant.
fn describe(entry: &str, label: &str, expected: ReasonCode, actual: &str) -> String {
    format!(
        "{entry} {label}: expected decode/{} but {actual}",
        expected.as_wire()
    )
}

/// The running totals of one sweep.
struct Sweep {
    /// Mutants counted per class.
    counts: BTreeMap<&'static str, usize>,
    /// Fixtures the frontend parsed.
    fixtures: usize,
    /// Mutants the sweep applied.
    tested: usize,
    /// One message per mutant that was not rejected as expected.
    failures: Vec<String>,
}

impl Sweep {
    /// An empty sweep, with every class counted at zero.
    fn new() -> Self {
        Self {
            counts: Class::ALL.iter().map(|class| (class.as_str(), 0)).collect(),
            fixtures: 0,
            tested: 0,
            failures: Vec::new(),
        }
    }

    /// Sweep every mutant of one manifest entry.
    fn fixture(&mut self, entry: &Entry) {
        let source = source(entry);
        let Ok(policy_source) = PolicySource::from_bytes(source.as_bytes().to_vec()) else {
            return;
        };
        let Ok(ast_json) = crate::frontend::ast_json(&source) else {
            return;
        };
        self.fixtures += 1;
        let mutants = match ast_mutations::mutants(&source, &ast_json) {
            Ok(mutants) => mutants,
            Err(error) => panic!("{}: {error}", entry.label()),
        };
        for mutant in &mutants {
            self.mutant(entry, &policy_source, mutant);
        }
    }

    /// Count one mutant and record it unless it was rejected as expected.
    fn mutant(&mut self, entry: &Entry, policy_source: &PolicySource, mutant: &Mutant) {
        self.tested += 1;
        match self.counts.get_mut(mutant.class.as_str()) {
            Some(count) => *count += 1,
            None => panic!("{} is not a counted class", mutant.class.as_str()),
        }
        if let Some(actual) = unexpected(policy_source, mutant) {
            self.failures.push(describe(
                &entry.label(),
                &mutant.label,
                mutant.expected,
                &actual,
            ));
        }
    }

    /// Assert the sweep did work, covered every class, and found no failure.
    fn finish(self) {
        assert!(
            self.fixtures > 0,
            "the corpus must contain a parsed fixture"
        );
        assert!(self.tested > 0, "the sweep must produce mutants");
        let empty: Vec<&str> = self
            .counts
            .iter()
            .filter(|(_, count)| **count == 0)
            .map(|(name, _)| *name)
            .collect();
        assert!(
            empty.is_empty(),
            "these classes produced no mutant: {empty:?}"
        );
        if !self.failures.is_empty() {
            let shown = self
                .failures
                .iter()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            panic!(
                "{} of {} mutants were not rejected as expected; first failures:\n{shown}",
                self.failures.len(),
                self.tested
            );
        }
        insta::with_settings!(
            {prepend_module_to_snapshot => false, snapshot_path => "../snapshots"},
            {
                insta::assert_snapshot!("admission__ast_mutations__counts", self.rendered());
            }
        );
    }

    /// Render the counts snapshot.
    fn rendered(&self) -> String {
        let mut rendered = format!("fixtures  parsed={}\n", self.fixtures);
        for class in Class::ALL {
            let count = self.counts.get(class.as_str()).copied().unwrap_or(0);
            let line = format!("{:<18} mutants={count}\n", class.as_str());
            rendered.push_str(&line);
        }
        let total = format!("total     mutants={}", self.tested);
        rendered.push_str(&total);
        rendered
    }
}

/// The description of a mutant that was not rejected as expected, if any.
///
/// A decode rejection must carry a span inside the source as well as its
/// expected code; a mutant reported without a usable span would fail the
/// span contract the decoder exists to uphold.
fn unexpected(policy_source: &PolicySource, mutant: &Mutant) -> Option<String> {
    let len = policy_source.as_str().len();
    match ast::decode(policy_source, &mutant.ast_json) {
        Err(fault) if fault.code().stage() == Stage::Decode && fault.code() == mutant.expected => {
            let span = fault.span();
            let start = usize::try_from(span.start()).unwrap_or(usize::MAX);
            let end = usize::try_from(span.end()).unwrap_or(usize::MAX);
            if start <= end && end <= len {
                None
            } else {
                Some(format!(
                    "decode.{} with a span outside the source: [{start}, {end})",
                    fault.code().as_wire()
                ))
            }
        }
        Err(fault) => Some(format!(
            "decode.{} at [{}..{})",
            fault.code().as_wire(),
            fault.span().start(),
            fault.span().end()
        )),
        Ok(module) => Some(format!("the decoder admitted {module:?}")),
    }
}

#[test]
fn every_mutant_is_rejected_at_the_decode_stage() {
    let mut sweep = Sweep::new();
    for entry in &manifest() {
        sweep.fixture(entry);
    }
    sweep.finish();
}

#[test]
fn the_unmutated_ast_of_every_admitted_fixture_is_admitted() {
    let mut checked = 0_usize;
    for entry in &manifest() {
        let Expected::Admitted { .. } = &entry.expected else {
            continue;
        };
        let source = source(entry);
        let outcome = match decide(&source) {
            Ok(outcome) => outcome,
            Err(error) => panic!("{}: {error}", entry.label()),
        };
        match compare(&entry.expected, &outcome, &source) {
            Comparison::Match => checked += 1,
            Comparison::Mismatch(detail) => {
                panic!(
                    "{} is not admitted before mutation: {detail}",
                    entry.label()
                )
            }
        }
    }
    assert!(checked > 0, "the corpus must contain an admitted fixture");
}
