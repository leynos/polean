//! The O5 property, the pinned boundary shapes, and the comment-insertion
//! property.

use std::{cell::RefCell, collections::BTreeMap};

use polean::{
    frontend::{
        diagnostic::{ReasonCode, Stage},
        recognizer::{confirm, recognize},
        tenant_write::canonical_tokens,
    },
    ir::{Atom, Policy, Rule},
};
use proptest::{
    collection::vec as strategy_vec,
    prop_assert_eq,
    sample::select,
    test_runner::{
        Config,
        FileFailurePersistence,
        RngAlgorithm,
        TestCaseError,
        TestCaseResult,
        TestRng,
        TestRunner,
    },
};
use rstest::rstest;

use super::case::{self, Case, Gap};
use crate::{
    corpus::Profile,
    recognizer,
    support::{Outcome, decide, policy, policy_rules, profile},
};

/// How many generated cases the property checks.
const CASES: u32 = 64;

/// The least number of cases that must use each trivia class.
const FLOOR: usize = 4;

/// How many comment insertions the second property checks.
const INSERTIONS: u32 = 32;

/// A shrinking runner with a fixed seed and explicit regression persistence.
///
/// The deterministic seed keeps the run reproducible; `run` still shrinks a
/// failing case and reports the smallest one it finds, and a failing run is
/// raised as a panic naming that case. `regressions` is the file a shrunk case
/// is written to, so a later run replays it before generating new cases. Each
/// property owns its own file because a persisted case only type-checks
/// against the strategy that produced it.
fn runner(cases: u32, regressions: &'static str) -> TestRunner {
    let config = Config {
        cases,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(regressions))),
        ..Config::default()
    };
    TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha))
}

#[test]
fn every_generated_canonical_source_is_admitted() {
    let profile = profile();
    let strategy = case::strategy(&profile);
    let counts: RefCell<BTreeMap<&'static str, usize>> = RefCell::new(BTreeMap::new());
    let outcome = runner(
        CASES,
        "tests/admission/properties/regressions-generated-source.txt",
    )
    .run(&strategy, |generated| {
        let (_, emitted) = case::render(&profile, &generated);
        for gap in &emitted {
            *counts.borrow_mut().entry(gap.name()).or_default() += 1;
        }
        check_case(&profile, &generated)
    });
    if let Err(error) = outcome {
        panic!("the generated-source property failed: {error}");
    }
    let totals = counts.into_inner();
    for gap in Gap::ALL {
        let seen = totals.get(gap.name()).copied().unwrap_or_default();
        assert!(
            seen >= FLOOR,
            "the {} trivia class appeared {seen} times, below the floor of {FLOOR}",
            gap.name()
        );
    }
}

/// Require one generated source to be admitted as exactly its rule list, and
/// to satisfy the witness and the lexer cross-check.
fn check_case(profile: &Profile, generated: &Case) -> TestCaseResult {
    let source = case::source(profile, generated);
    let admitted = match decide(&source) {
        Ok(Outcome::Admitted(admitted)) => admitted,
        Ok(Outcome::Rejected(rejection)) => {
            return Err(TestCaseError::fail(format!(
                "the generated source was rejected: {rejection}"
            )));
        }
        Ok(Outcome::NotIngested(rejection)) => {
            return Err(TestCaseError::fail(format!(
                "the generated source was refused by ingestion: {rejection}"
            )));
        }
        Err(error) => return Err(TestCaseError::fail(error)),
    };
    let actual = policy_rules(admitted.policy());
    prop_assert_eq!(
        &actual,
        &generated.ir,
        "the generated source must be admitted as its own rule list"
    );
    let tokens = canonical_tokens(admitted.policy());
    let bytes = tokens.bytes();
    let flags = tokens.needs_newline();
    let offsets = match recognize(source.as_bytes(), &bytes, flags) {
        Ok(offsets) => offsets,
        Err(at) => {
            return Err(TestCaseError::fail(format!(
                "an admitted source must be recognised, stopped at byte {at}"
            )));
        }
    };
    if let Err(fault) = confirm(source.as_bytes(), &bytes, flags, &offsets) {
        return Err(TestCaseError::fail(format!(
            "the witness refused a generated admission: {fault}"
        )));
    }
    if let Err(detail) = recognizer::cross_check(&source, &bytes) {
        return Err(TestCaseError::fail(format!(
            "the pinned lexer disagrees with a generated source: {detail}"
        )));
    }
    Ok(())
}

/// A policy that differs from `policy` in its first atom.
fn swap_first_atom(policy: &Policy) -> Policy {
    let mut rules: Vec<Vec<Atom>> = policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().to_vec())
        .collect();
    if rules.is_empty() {
        rules.push(vec![Atom::SameTenant]);
    } else {
        let first_atom = rules
            .first_mut()
            .and_then(|rule| rule.first_mut())
            .expect("a generated rule holds an atom");
        let replacement = Atom::ALL
            .into_iter()
            .find(|atom| *atom != *first_atom)
            .expect("the profile has six atoms");
        *first_atom = replacement;
    }
    let built = rules
        .into_iter()
        .map(|atoms| Rule::new(atoms).expect("the generated rule stays within bounds"))
        .collect();
    Policy::new(built).expect("the generated policy stays within bounds")
}

#[test]
fn a_swapped_renderer_is_refused_for_every_generated_source() {
    let profile = profile();
    let strategy = case::strategy(&profile);
    let outcome = runner(
        CASES,
        "tests/admission/properties/regressions-renderer-fault.txt",
    )
    .run(&strategy, |generated| {
        let source = case::source(&profile, &generated);
        let admitted = policy(&generated.ir);
        let alternative = swap_first_atom(&admitted);
        let tokens = canonical_tokens(&alternative);
        let bytes = tokens.bytes();
        recognize(source.as_bytes(), &bytes, tokens.needs_newline()).map_or(Ok(()), |offsets| {
            Err(TestCaseError::fail(format!(
                "a renderer naming a different policy must refuse the source; matched at \
                 {offsets:?}"
            )))
        })
    });
    if let Err(error) = outcome {
        panic!("the seeded renderer fault was not caught: {error}");
    }
}

#[test]
fn inserting_text_into_a_comment_does_not_change_the_outcome() {
    let profile = profile();
    let strategy = strategy_vec(select(vec!['a', 'b', 'c', '1', ' ']), 0..12);
    let outcome = runner(
        INSERTIONS,
        "tests/admission/properties/regressions-comment-insertion.txt",
    )
    .run(&strategy, |inserted: Vec<char>| {
        let inserted_text: String = inserted.into_iter().collect();
        let generated = Case::rectangular(&profile, 1, 1);
        let source = case::source(&profile, &generated);
        if !source.contains(" # generated comment\n") {
            return Err(TestCaseError::fail(
                "the pinned case must contain the comment the property edits",
            ));
        }
        let edited = source.replacen(
            " # generated comment\n",
            &format!(" # inserted{inserted_text}\n"),
            1,
        );
        match decide(&edited) {
            Ok(Outcome::Admitted(admitted)) => {
                let actual = policy_rules(admitted.policy());
                prop_assert_eq!(
                    &actual,
                    &generated.ir,
                    "inserting `{}` into a comment must not change the rule list",
                    inserted_text
                );
            }
            Ok(Outcome::Rejected(rejection)) => {
                return Err(TestCaseError::fail(format!(
                    "inserting `{inserted_text}` into a comment rejected the source: {rejection}"
                )));
            }
            Ok(Outcome::NotIngested(rejection)) => {
                return Err(TestCaseError::fail(format!(
                    "inserting `{inserted_text}` into a comment was not ingested: {rejection}"
                )));
            }
            Err(error) => {
                return Err(TestCaseError::fail(format!(
                    "inserting `{inserted_text}` into a comment failed: {error}"
                )));
            }
        }
        Ok(())
    });
    if let Err(error) = outcome {
        panic!("the comment-insertion property failed: {error}");
    }
}

#[rstest]
#[case("the empty rule list", 0, 1, None)]
#[case("the sixteen-by-sixteen maximum", 16, 16, None)]
#[case("seventeen rules", 17, 1, Some(ReasonCode::RuleLimit))]
#[case("seventeen literals", 1, 17, Some(ReasonCode::BodyLimit))]
fn pinned_boundary_shapes(
    #[case] what: &str,
    #[case] rules: usize,
    #[case] atoms: usize,
    #[case] expected: Option<ReasonCode>,
) {
    let profile = profile();
    let generated = Case::rectangular(&profile, rules, atoms);
    let source = case::source(&profile, &generated);
    match decide(&source) {
        Ok(Outcome::Admitted(admitted)) => {
            assert!(
                expected.is_none(),
                "{what}: the source was admitted although a rejection was expected"
            );
            let actual = policy_rules(admitted.policy());
            assert_eq!(actual, generated.ir, "{what} must be admitted unchanged");
        }
        Ok(Outcome::Rejected(rejection)) => {
            let Some(code) = expected else {
                panic!("{what}: unexpected rejection {rejection}");
            };
            assert_eq!(
                rejection.stage(),
                Stage::Profile,
                "{what} must be rejected by the profile"
            );
            assert_eq!(rejection.code(), code, "{what} must report {code:?}");
        }
        Ok(Outcome::NotIngested(rejection)) => {
            panic!("{what}: unexpected ingestion refusal {rejection}");
        }
        Err(error) => panic!("{what}: {error}"),
    }
}
