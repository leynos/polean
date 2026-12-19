//! The totality property (`INV-total`) over three source generators.
//!
//! The property exercises arbitrary UTF-8, canonical sources with one
//! token-level mutation, and canonical sources unchanged. Every outcome must
//! be a closed rejection or an admission whose offsets the independent witness
//! confirms. The run fails unless it saw an admission, a parse rejection, a
//! walk rejection, and a recognizer rejection.

use std::{cell::RefCell, collections::BTreeMap};

use polean::frontend::{
    diagnostic::{Rejection, Stage},
    recognizer::{confirm, recognize},
    span::ByteSpan,
    tenant_write::{Admitted, RuleMap, canonical_tokens},
};
use proptest::{
    arbitrary::any,
    collection::vec as strategy_vec,
    prelude::{Strategy, prop_oneof},
    prop_assert,
    test_runner::{TestCaseError, TestCaseResult},
};

use super::{
    case::{self, Case},
    runner::runner,
};
use crate::{
    corpus::Profile,
    support::{Outcome, decide, policy, profile},
};

/// How many cases the totality property checks.
const TOTAL_CASES: u32 = 192;

/// The three source generators.
#[derive(Debug)]
enum Generator {
    /// An arbitrary UTF-8 string of at most 512 bytes.
    Arbitrary(String),
    /// A canonical source with one token-level mutation.
    Mutated(Case),
    /// A canonical source with no mutation.
    Canonical(Case),
}

/// An arbitrary UTF-8 string of at most 512 bytes, with NUL removed because
/// ingestion refuses it before admission runs.
fn arbitrary_utf8() -> impl Strategy<Value = String> {
    strategy_vec(any::<char>(), 0..=512).prop_map(|chars| {
        let mut text = String::new();
        for ch in chars {
            if text.len().saturating_add(ch.len_utf8()) > 512 {
                break;
            }
            if ch != '\0' {
                text.push(ch);
            }
        }
        text
    })
}

/// The three generators, one weighted union.
fn generator(profile: &Profile) -> impl Strategy<Value = Generator> {
    let arbitrary = arbitrary_utf8().prop_map(Generator::Arbitrary);
    let mutated = case::strategy(profile).prop_map(Generator::Mutated);
    let canonical = case::strategy(profile).prop_map(Generator::Canonical);
    prop_oneof![
        1 => arbitrary,
        1 => mutated,
        1 => canonical,
    ]
    .boxed()
}

/// The token texts and line-feed flags of `policy`.
fn token_texts(policy: &polean::ir::Policy) -> Result<(Vec<String>, Vec<bool>), TestCaseError> {
    let tokens = canonical_tokens(policy);
    let bytes = tokens.bytes();
    let mut texts = Vec::with_capacity(bytes.len());
    for token in bytes {
        let text = String::from_utf8(token.to_vec()).map_err(|error| {
            TestCaseError::fail(format!("the canonical token is not UTF-8: {error}"))
        })?;
        texts.push(text);
    }
    Ok((texts, tokens.needs_newline().to_vec()))
}

/// Render tokens with their canonical gaps, optionally inserting one character
/// into the gap before token `at`.
fn render_tokens(tokens: &[String], flags: &[bool], inserted: Option<(usize, char)>) -> String {
    let mut out = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 {
            let flag = flags.get(index).copied().unwrap_or(false);
            out.push(if flag { '\n' } else { ' ' });
            if let Some((at, ch)) = inserted
                && at == index
            {
                out.push(ch);
            }
        }
        out.push_str(token);
    }
    out
}

/// The token index of the first atom's first token, when the policy has one.
fn first_atom_start(case: &Case) -> Option<usize> {
    case.ir
        .first()
        .and_then(|rule| if rule.is_empty() { None } else { Some(8 + 3) })
}

/// Replace the first occurrence of `from` with `to`, reporting whether it was
/// found.
fn replace_first(tokens: &mut [String], from: &str, to: &str) -> bool {
    let Some(index) = tokens.iter().position(|token| token == from) else {
        return false;
    };
    let Some(slot) = tokens.get_mut(index) else {
        return false;
    };
    *slot = to.to_owned();
    true
}

/// Replace the first string literal token with an escaped spelling, or change
/// the first comparison operator, so the source parses but is non-canonical.
fn replace_token(tokens: &[String]) -> Option<Vec<String>> {
    let mut replaced = tokens.to_vec();
    if replace_first(&mut replaced, "\"write\"", "\"wr\\u0069te\"") {
        return Some(replaced);
    }
    if replace_first(&mut replaced, "\"admin\"", "\"ad\\u006din\"") {
        return Some(replaced);
    }
    if replace_first(&mut replaced, "==", "!=") {
        return Some(replaced);
    }
    None
}

/// The canonical sources each carrying one token-level mutation.
fn mutated_sources(case: &Case) -> Result<Vec<String>, TestCaseError> {
    let (tokens, flags) = token_texts(&policy(&case.ir))?;
    let mut sources = Vec::new();
    if tokens.len() >= 2 {
        let mut deleted = tokens.clone();
        let mut deleted_flags = flags.clone();
        deleted.remove(0);
        deleted_flags.remove(0);
        sources.push(render_tokens(&deleted, &deleted_flags, None));

        let mut duplicated = tokens.clone();
        let mut duplicated_flags = flags.clone();
        let first = tokens.first().cloned().unwrap_or_default();
        duplicated.insert(0, first);
        duplicated_flags.insert(0, false);
        sources.push(render_tokens(&duplicated, &duplicated_flags, None));
    }
    if let Some(atom) = first_atom_start(case) {
        let right = atom.saturating_add(2);
        if right < tokens.len() {
            let mut swapped = tokens.clone();
            swapped.swap(atom, right);
            sources.push(render_tokens(&swapped, &flags, None));
        }
    }
    if let Some(replaced) = replace_token(&tokens) {
        sources.push(render_tokens(&replaced, &flags, None));
    }
    if tokens.len() >= 2 {
        sources.push(render_tokens(&tokens, &flags, Some((1, ';'))));
    }
    Ok(sources)
}

/// Count an outcome and check its invariants.
fn check_source(source: &str, counts: &RefCell<BTreeMap<&'static str, usize>>) -> TestCaseResult {
    let outcome = decide(source).map_err(TestCaseError::fail)?;
    match &outcome {
        Outcome::Admitted(admitted) => {
            *counts.borrow_mut().entry("admitted").or_default() += 1;
            check_admitted(source, admitted)
        }
        Outcome::Rejected(rejection) => check_rejected(source, rejection, counts),
        Outcome::NotIngested(rejection) => Err(TestCaseError::fail(format!(
            "a NUL-free source was refused before admission: {rejection}"
        ))),
    }
}

/// Check an admission's offsets with the independent witness and its map.
fn check_admitted(source: &str, admitted: &Admitted) -> TestCaseResult {
    let tokens = canonical_tokens(admitted.policy());
    let bytes = tokens.bytes();
    let flags = tokens.needs_newline();
    let offsets = recognize(source.as_bytes(), &bytes, flags)
        .map_err(|at| TestCaseError::fail(format!("an admitted source stopped at byte {at}")))?;
    if let Err(fault) = confirm(source.as_bytes(), &bytes, flags, &offsets) {
        return Err(TestCaseError::fail(format!(
            "the witness refused an admission: {fault}"
        )));
    }
    let map = admitted.source_map();
    for span in [map.package(), map.import(), map.default_rule()]
        .into_iter()
        .chain(map.rules().iter().map(RuleMap::span))
        .chain(
            map.rules()
                .iter()
                .flat_map(|rule| rule.atoms().iter().copied()),
        )
    {
        check_span(source, span, "an admitted source map span")?;
    }
    Ok(())
}

/// Check that `span` is ordered, inside `source`, and on character boundaries.
fn check_span(source: &str, span: ByteSpan, what: &str) -> TestCaseResult {
    let start = usize::try_from(span.start())
        .map_err(|_| TestCaseError::fail(format!("{what}: the start does not fit a usize")))?;
    let end = usize::try_from(span.end())
        .map_err(|_| TestCaseError::fail(format!("{what}: the end does not fit a usize")))?;
    prop_assert!(
        start <= end && end <= source.len(),
        "{what}: [{start}, {end}) is not inside a source of {} bytes",
        source.len()
    );
    prop_assert!(
        source.is_char_boundary(start) && source.is_char_boundary(end),
        "{what}: [{start}, {end}) is not on character boundaries"
    );
    Ok(())
}

/// Count and check one rejection.
fn check_rejected(
    source: &str,
    rejection: &Rejection,
    counts: &RefCell<BTreeMap<&'static str, usize>>,
) -> TestCaseResult {
    let key = match rejection.stage() {
        Stage::Parse => "parse",
        Stage::Profile => "walk",
        Stage::Recognizer => "recognizer",
        other => {
            return Err(TestCaseError::fail(format!(
                "the public pipeline yielded the unreachable stage {}",
                other.as_wire()
            )));
        }
    };
    *counts.borrow_mut().entry(key).or_default() += 1;
    check_span(source, rejection.span(), "a rejection span")
}

/// Check one generated source and update the outcome counts.
fn check_generated(
    profile: &Profile,
    generated: Generator,
    counts: &RefCell<BTreeMap<&'static str, usize>>,
) -> TestCaseResult {
    match generated {
        Generator::Arbitrary(source) => {
            *counts.borrow_mut().entry("arbitrary").or_default() += 1;
            check_source(&source, counts)
        }
        Generator::Mutated(case) => {
            *counts.borrow_mut().entry("mutated").or_default() += 1;
            for source in mutated_sources(&case)? {
                check_source(&source, counts)?;
            }
            Ok(())
        }
        Generator::Canonical(case) => {
            *counts.borrow_mut().entry("canonical").or_default() += 1;
            let source = case::source(profile, &case);
            check_source(&source, counts)
        }
    }
}

#[test]
fn admission_is_total_over_three_generators() {
    let profile = profile();
    let strategy = generator(&profile);
    let counts: RefCell<BTreeMap<&'static str, usize>> = RefCell::new(BTreeMap::new());
    let outcome = runner(
        TOTAL_CASES,
        "tests/admission/properties/regressions-total.txt",
    )
    .run(&strategy, |generated| {
        check_generated(&profile, generated, &counts)
    });
    if let Err(error) = outcome {
        panic!("the totality property failed: {error}");
    }
    let totals = counts.into_inner();
    for (label, floor) in [
        ("admitted", 1),
        ("parse", 1),
        ("walk", 1),
        ("recognizer", 1),
        ("arbitrary", 1),
        ("mutated", 1),
        ("canonical", 1),
    ] {
        let seen = totals.get(label).copied().unwrap_or_default();
        assert!(
            seen >= floor,
            "the totality run saw {seen} `{label}` outcomes, below {floor}"
        );
    }
}
