//! The source-map sidecar properties: layout, span text, trivia invariance,
//! and render injectivity.

use polean::{
    frontend::tenant_write::{Admitted, canonical_tokens},
    ir::Atom,
};
use proptest::{prop_assert, prop_assert_eq, prop_assert_ne, test_runner::TestCaseError};

use super::{
    case::{self, Case, Gap},
    runner::{CASES, runner},
};
use crate::{
    corpus::Profile,
    support::{Outcome, decide, policy, profile},
};

/// The submitted source text the layout properties examine.
#[derive(Clone, Copy)]
struct PolicyText<'a>(&'a str);

impl<'a> PolicyText<'a> {
    /// Wrap `text` as policy source text.
    const fn new(text: &'a str) -> Self { Self(text) }

    /// The underlying source string.
    const fn as_str(self) -> &'a str { self.0 }

    /// Whether `[start, end)` is a bounded UTF-8 range of the source.
    fn bounded(self, start: u32, end: u32) -> bool {
        let Ok(start_index) = usize::try_from(start) else {
            return false;
        };
        let Ok(end_index) = usize::try_from(end) else {
            return false;
        };
        start_index <= end_index && self.0.get(start_index..end_index).is_some()
    }

    /// Whether `range` spells `atom` with permitted trivia between its tokens.
    fn atom_text_matches(self, profile: &Profile, range: (usize, usize), atom: Atom) -> bool {
        let Some(span) = self.0.as_bytes().get(range.0..range.1) else {
            return false;
        };
        let Some(expected) = profile.atom_text(atom.name_str()) else {
            return false;
        };
        check_tokens(span, expected) == Some(span.len())
    }

    /// Check that the header spans are bounded and ordered, and that the rule
    /// list has one entry per policy rule.
    fn check_header_layout(self, admitted: &Admitted) -> Result<(), TestCaseError> {
        let map = admitted.source_map();
        let policy = admitted.policy();
        for (what, span) in [
            ("package", map.package()),
            ("import", map.import()),
            ("default", map.default_rule()),
        ] {
            prop_assert!(
                self.bounded(span.start(), span.end()),
                "the {what} span [{}..{}) is not bounded in the source",
                span.start(),
                span.end()
            );
        }
        prop_assert_eq!(
            map.rules().len(),
            policy.rules().len(),
            "one rule map per policy rule"
        );
        prop_assert!(
            map.package().end() <= map.import().start(),
            "the package span ends before the import span starts"
        );
        prop_assert!(
            map.import().end() <= map.default_rule().start(),
            "the import span ends before the default span starts"
        );
        if let Some(first) = map.rules().first() {
            prop_assert!(
                map.default_rule().end() <= first.span().start(),
                "the default span ends before the first rule span starts"
            );
        }
        Ok(())
    }

    /// Check that each rule map has one bounded, ordered atom span per atom
    /// and sits inside its rule's span.
    fn check_rule_layouts(self, admitted: &Admitted) -> Result<(), TestCaseError> {
        let policy = admitted.policy();
        for (index, (rule, rule_map)) in policy
            .rules()
            .iter()
            .zip(admitted.source_map().rules())
            .enumerate()
        {
            prop_assert_eq!(
                rule_map.atoms().len(),
                rule.atoms().len(),
                "rule {} has one atom span per atom",
                index
            );
            prop_assert!(
                self.bounded(rule_map.span().start(), rule_map.span().end()),
                "rule {index} span [{}..{}) is not bounded",
                rule_map.span().start(),
                rule_map.span().end()
            );
            let mut previous_end = rule_map.span().start();
            for (atom_index, atom_span) in rule_map.atoms().iter().enumerate() {
                prop_assert!(
                    self.bounded(atom_span.start(), atom_span.end()),
                    "rule {index} atom {atom_index} span is not bounded"
                );
                prop_assert!(
                    rule_map.span().start() <= atom_span.start()
                        && atom_span.end() <= rule_map.span().end(),
                    "rule {index} atom {atom_index} span is not nested in its rule"
                );
                prop_assert!(
                    previous_end <= atom_span.start(),
                    "rule {index} atom {atom_index} starts before its predecessor ends"
                );
                previous_end = atom_span.end();
            }
        }
        for pair in admitted.source_map().rules().windows(2) {
            let Some(first) = pair.first() else {
                continue;
            };
            let Some(second) = pair.get(1) else {
                continue;
            };
            prop_assert!(
                first.span().end() <= second.span().start(),
                "sibling rule spans overlap or are out of order"
            );
        }
        Ok(())
    }

    /// Require the source map's spans to align with the policy and sit inside
    /// the source in order.
    fn check_layout(self, admitted: &Admitted) -> Result<(), TestCaseError> {
        self.check_header_layout(admitted)?;
        self.check_rule_layouts(admitted)
    }
}

/// The offset after matching `expected`'s tokens in `span`, or `None`.
fn check_tokens(span: &[u8], expected: &str) -> Option<usize> {
    let mut at = 0;
    let mut first = true;
    for token in expected.split(' ') {
        if !first {
            let next = skip_trivia(span, at)?;
            if next == at {
                return None;
            }
            at = next;
        }
        let rest = span.get(at..)?;
        if !rest.starts_with(token.as_bytes()) {
            return None;
        }
        at += token.len();
        first = false;
    }
    Some(at)
}

/// The first offset in `bytes` at or after `at` that is not permitted trivia.
fn skip_trivia(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let Some(&byte) = bytes.get(at) else {
            return Some(at);
        };
        match byte {
            b' ' | b'\t' | b'\n' => at += 1,
            b'\r' if bytes.get(at + 1) == Some(&b'\n') => at += 2,
            b'#' => {
                while bytes.get(at).is_some_and(|b| !matches!(b, b'\r' | b'\n')) {
                    at += 1;
                }
                match bytes.get(at) {
                    Some(b'\r') if bytes.get(at + 1) == Some(&b'\n') => at += 2,
                    Some(b'\n') => at += 1,
                    _ => return None,
                }
            }
            _ => return Some(at),
        }
    }
}

/// Admit `source`, or fail the property naming the outcome.
fn admit_source(source: PolicyText<'_>, context: &str) -> Result<Admitted, TestCaseError> {
    match decide(source.as_str()) {
        Ok(Outcome::Admitted(admitted)) => Ok(admitted),
        Ok(Outcome::Rejected(rejection)) => Err(TestCaseError::fail(format!(
            "{context}: the source was rejected: {rejection}"
        ))),
        Ok(Outcome::NotIngested(rejection)) => Err(TestCaseError::fail(format!(
            "{context}: the source was not ingested: {rejection}"
        ))),
        Err(error) => Err(TestCaseError::fail(format!("{context}: {error}"))),
    }
}

#[test]
fn trivia_changes_the_map_not_the_policy() {
    let profile = profile();
    let strategy = case::strategy(&profile);
    let outcome = runner(CASES, "tests/admission/properties/regressions-sidecar.txt").run(
        &strategy,
        |generated| {
            let generated_source = case::source(&profile, &generated);
            let comment_case = Case {
                ir: generated.ir.clone(),
                gaps: vec![Gap::Comment],
            };
            let comment_source = case::source(&profile, &comment_case);
            let other_source = if comment_source == generated_source {
                let space_case = Case {
                    ir: generated.ir.clone(),
                    gaps: vec![Gap::Space],
                };
                case::source(&profile, &space_case)
            } else {
                comment_source
            };
            prop_assert_ne!(
                &generated_source,
                &other_source,
                "the trivia variants must alter the source"
            );
            let left = admit_source(PolicyText::new(&generated_source), "generated source")?;
            let right = admit_source(PolicyText::new(&other_source), "other trivia source")?;
            prop_assert_eq!(left.policy(), right.policy(), "trivia keeps the policy");
            let left_canonical = left.policy().to_canonical_bytes();
            let right_canonical = right.policy().to_canonical_bytes();
            prop_assert_eq!(
                left_canonical.as_bytes(),
                right_canonical.as_bytes(),
                "trivia keeps the canonical bytes"
            );
            prop_assert_ne!(
                left.source_map(),
                right.source_map(),
                "trivia moves the source map"
            );
            Ok(())
        },
    );
    if let Err(error) = outcome {
        panic!("the sidecar property failed: {error}");
    }
}

/// Every generated source, with all six trivia classes, has atom spans that
/// spell the contract text with permitted trivia between the tokens.
#[test]
fn atom_spans_match_the_contract_text() {
    let profile = profile();
    let strategy = case::strategy(&profile);
    let outcome = runner(
        CASES,
        "tests/admission/properties/regressions-span-text.txt",
    )
    .run(&strategy, |generated| {
        let source = case::source(&profile, &generated);
        let text = PolicyText::new(&source);
        let admitted = admit_source(text, "generated source")?;
        let map = admitted.source_map();
        for (rule, rule_map) in admitted.policy().rules().iter().zip(map.rules()) {
            for (atom, span) in rule.atoms().iter().zip(rule_map.atoms()) {
                let start = usize::try_from(span.start())
                    .map_err(|_| TestCaseError::fail("the atom span start does not fit a usize"))?;
                let end = usize::try_from(span.end())
                    .map_err(|_| TestCaseError::fail("the atom span end does not fit a usize"))?;
                prop_assert!(
                    text.atom_text_matches(&profile, (start, end), *atom),
                    "the atom span [{}..{}) does not spell {}",
                    span.start(),
                    span.end(),
                    atom.name_str()
                );
            }
        }
        Ok(())
    });
    if let Err(error) = outcome {
        panic!("the span-text property failed: {error}");
    }
}

#[test]
fn every_generated_policy_has_an_ordered_source_map() {
    let profile = profile();
    let strategy = case::strategy(&profile);
    let outcome = runner(CASES, "tests/admission/properties/regressions-layout.txt").run(
        &strategy,
        |generated| {
            let source = case::source(&profile, &generated);
            let text = PolicyText::new(&source);
            let admitted = admit_source(text, "generated source")?;
            text.check_layout(&admitted)
        },
    );
    if let Err(error) = outcome {
        panic!("the layout property failed: {error}");
    }
}

#[test]
fn distinct_policies_render_distinct_tokens() {
    let profile = profile();
    let strategy = (case::strategy(&profile), case::strategy(&profile));
    let outcome = runner(
        CASES,
        "tests/admission/properties/regressions-render-injective.txt",
    )
    .run(&strategy, |(left, right)| {
        let left_policy = policy(&left.ir);
        let right_policy = policy(&right.ir);
        if left_policy != right_policy {
            prop_assert_ne!(
                canonical_tokens(&left_policy).bytes(),
                canonical_tokens(&right_policy).bytes(),
                "distinct policies must render different token sequences"
            );
        }
        Ok(())
    });
    if let Err(error) = outcome {
        panic!("the render-injective property failed: {error}");
    }
}

#[test]
fn a_shifted_atom_span_fails_the_text_check() {
    let profile = profile();
    let generated = Case {
        ir: Case::rectangular(&profile, 1, 1).ir,
        gaps: vec![Gap::Space],
    };
    let source = case::source(&profile, &generated);
    let text = PolicyText::new(&source);
    let admitted = match admit_source(text, "generated source") {
        Ok(admitted) => admitted,
        Err(error) => panic!("the pinned case must be admitted: {error:?}"),
    };
    let Some(atom) = admitted
        .policy()
        .rules()
        .first()
        .and_then(|rule| rule.atoms().first())
        .copied()
    else {
        panic!("the pinned case must hold one atom");
    };
    let Some(span) = admitted
        .source_map()
        .rules()
        .first()
        .and_then(|rule| rule.atoms().first())
        .copied()
    else {
        panic!("the pinned case must hold one atom span");
    };
    let Ok(start) = usize::try_from(span.start()) else {
        panic!("the atom span start must fit a usize");
    };
    let Ok(end) = usize::try_from(span.end()) else {
        panic!("the atom span end must fit a usize");
    };
    assert!(
        text.atom_text_matches(&profile, (start, end), atom),
        "the true span must match the contract text"
    );
    assert!(
        !text.atom_text_matches(&profile, (start.saturating_add(1), end), atom),
        "a span starting one byte late must fail the text check"
    );
    assert!(
        !text.atom_text_matches(&profile, (start, end.saturating_sub(1)), atom),
        "a span ending one byte early must fail the text check"
    );
}
