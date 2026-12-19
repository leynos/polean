//! The `Then` steps of the admission feature scenarios.
//!
//! Each step asserts one reading of the state the scenario accumulated. The
//! steps register with `rstest-bdd`'s crate-wide step inventory, so they may
//! live in a child module of the scenario module; keeping them here holds
//! `bdd` inside the repository's module-size bound.

use polean::frontend::{
    diagnostic::{Disposition, ReasonCode, Rejection, Stage},
    span::SpanBasis,
    tenant_write::canonical_tokens,
};
use rstest_bdd_macros::then;

use super::{AdmissionState, recorded_source};
use crate::{
    corpus,
    support::{Outcome, policy_rules},
};

/// The baseline's committed rule list.
const BASELINE_IR: &str = "examples/tenant-write/policy.json";

/// The cross-tenant-admin mutation's committed rule list.
const CROSS_TENANT_IR: &str = "examples/tenant-write/mutations/cross-tenant-admin/policy.json";

/// What the `When` step decided about the first source.
pub(super) fn recorded_outcome(state: &AdmissionState) -> Result<Outcome, String> {
    state
        .outcome
        .with_ref(Clone::clone)
        .ok_or_else(|| "the library did not admit a source before the assertion".to_owned())
}

/// The rejection the `When` step recorded, or a failure if the source admitted.
fn recorded_rejection(state: &AdmissionState) -> Result<Rejection, String> {
    match recorded_outcome(state)? {
        Outcome::Rejected(rejection) | Outcome::NotIngested(rejection) => Ok(rejection),
        Outcome::Admitted(admitted) => Err(format!(
            "the source was admitted as {:?}",
            policy_rules(admitted.policy())
        )),
    }
}

/// Whether `state`'s admitted policy equals the committed rule list at `ir_path`.
fn expect_committed_policy(state: &AdmissionState, ir_path: &str) -> Result<(), String> {
    let expected = corpus::ir_rules(ir_path)?;
    match recorded_outcome(state)? {
        Outcome::Admitted(admitted) => {
            let actual = policy_rules(admitted.policy());
            if actual == expected {
                Ok(())
            } else {
                Err(format!(
                    "admission admitted {actual:?}, expected the committed IR {expected:?}"
                ))
            }
        }
        Outcome::Rejected(rejection) | Outcome::NotIngested(rejection) => {
            Err(format!("the source was rejected: {rejection}"))
        }
    }
}

/// The policy equals the committed baseline IR.
#[then("the policy equals examples/tenant-write/policy.json")]
fn policy_equals_baseline(state: &AdmissionState) -> Result<(), String> {
    expect_committed_policy(state, BASELINE_IR)
}

/// The policy equals the cross-tenant-admin mutation's committed IR.
#[then("the policy equals its committed policy.json")]
fn policy_equals_mutation(state: &AdmissionState) -> Result<(), String> {
    expect_committed_policy(state, CROSS_TENANT_IR)
}

/// The admitted policy's first rule names no `same_tenant` atom.
#[then("the first rule has no same_tenant atom")]
fn first_rule_has_no_same_tenant(state: &AdmissionState) -> Result<(), String> {
    let outcome = recorded_outcome(state)?;
    let Outcome::Admitted(admitted) = &outcome else {
        return Err(format!("the source was not admitted: {outcome:?}"));
    };
    let first = admitted
        .policy()
        .rules()
        .first()
        .ok_or_else(|| "the admitted policy has no rules".to_owned())?;
    if first
        .atoms()
        .iter()
        .any(|atom| atom.name_str() == "same_tenant")
    {
        return Err(format!(
            "the first rule names same_tenant: {:?}",
            first.atoms()
        ));
    }
    Ok(())
}

/// The admitted policy has one rule whose only atom is `atom`.
#[then("the only atom is {atom}")]
fn only_atom_is(state: &AdmissionState, atom: String) -> Result<(), String> {
    let outcome = recorded_outcome(state)?;
    let Outcome::Admitted(admitted) = &outcome else {
        return Err(format!("the source was not admitted: {outcome:?}"));
    };
    let rules = admitted.policy().rules();
    let [rule] = rules else {
        return Err(format!("expected one rule, got {} rules", rules.len()));
    };
    let actual: Vec<&str> = rule.atoms().iter().map(|named| named.name_str()).collect();
    if actual.as_slice() == [atom.as_str()].as_slice() {
        Ok(())
    } else {
        Err(format!("the only atom is {actual:?}, expected `{atom}`"))
    }
}

/// Admission rejected at the named stage with the named reason code.
#[then("it is rejected at the {stage} stage with code {code}")]
fn rejected_with_code(state: &AdmissionState, stage: String, code: String) -> Result<(), String> {
    let expected_stage =
        Stage::from_wire(&stage).ok_or_else(|| format!("`{stage}` is not a stage wire name"))?;
    let expected_code = ReasonCode::from_wire(&code)
        .ok_or_else(|| format!("`{code}` is not a reason code wire name"))?;
    let rejection = recorded_rejection(state)?;
    if rejection.stage() != expected_stage {
        return Err(format!(
            "the rejection stage is {}, expected {stage}",
            rejection.stage().as_wire()
        ));
    }
    if rejection.code() != expected_code {
        return Err(format!(
            "the rejection code is {}, expected {code}",
            rejection.code().as_wire()
        ));
    }
    Ok(())
}

/// The rejection's disposition is `disposition`.
#[then("the disposition is {disposition}")]
fn disposition_is(state: &AdmissionState, disposition: String) -> Result<(), String> {
    let expected = match disposition.as_str() {
        "unsupported" => Disposition::Unsupported,
        "invalid input" => Disposition::InvalidInput,
        "tool error" => Disposition::ToolError,
        other => return Err(format!("`{other}` is not a disposition")),
    };
    let rejection = recorded_rejection(state)?;
    if rejection.disposition() != expected {
        return Err(format!(
            "the rejection disposition is {:?}, expected {expected:?}",
            rejection.disposition()
        ));
    }
    Ok(())
}

/// The span the pinned frontend reports for `comparison` at `offset`.
///
/// Regorus's string token span excludes the quotation marks, so the comparison
/// span it reports omits a leading quote on a string first operand and a
/// trailing quote on a string second operand.
fn frontend_comparison_span(comparison: &str, offset: usize) -> (usize, usize) {
    let leading = usize::from(comparison.starts_with('"'));
    let trailing = usize::from(comparison.ends_with('"'));
    (
        offset.saturating_add(leading),
        offset
            .saturating_add(comparison.len())
            .saturating_sub(trailing),
    )
}

/// The rejection's span is the frontend's span for the one comparison.
#[then("the span covers exactly the comparison on a frontend basis")]
fn span_covers_comparison(state: &AdmissionState) -> Result<(), String> {
    let source = recorded_source(state)?;
    let comparison = state
        .comparison
        .with_ref(String::clone)
        .ok_or_else(|| "no comparison was recorded before the assertion".to_owned())?;
    let offset = source
        .find(&comparison)
        .ok_or_else(|| format!("the source does not contain `{comparison}`"))?;
    let rejection = recorded_rejection(state)?;
    let span = rejection.span();
    if rejection.basis() != SpanBasis::Frontend {
        return Err(format!(
            "the span basis is {:?}, expected Frontend",
            rejection.basis()
        ));
    }
    let (expected_start, expected_end) = frontend_comparison_span(&comparison, offset);
    if usize::try_from(span.start()).ok() != Some(expected_start)
        || usize::try_from(span.end()).ok() != Some(expected_end)
    {
        return Err(format!(
            "the span is [{}..{}), expected the frontend comparison \
             [{expected_start}..{expected_end})",
            span.start(),
            span.end()
        ));
    }
    Ok(())
}

/// The rejection's span starts at the comment's first byte on a recognizer
/// basis.
#[then("the span starts at the comment's first byte on a recognizer basis")]
fn span_starts_at_comment(state: &AdmissionState) -> Result<(), String> {
    let rejection = recorded_rejection(state)?;
    if rejection.basis() != SpanBasis::Recognizer {
        return Err(format!(
            "the span basis is {:?}, expected Recognizer",
            rejection.basis()
        ));
    }
    if rejection.span().start() != 0 {
        return Err(format!(
            "the span starts at byte {}, expected the comment's first byte 0",
            rejection.span().start()
        ));
    }
    Ok(())
}

/// The rejection's span starts at the opening parenthesis.
#[then("the span starts at the opening parenthesis")]
fn span_starts_at_parenthesis(state: &AdmissionState) -> Result<(), String> {
    let paren = state
        .paren_offset
        .with_ref(|offset| *offset)
        .ok_or_else(|| "no parenthesis offset was recorded before the assertion".to_owned())?;
    let rejection = recorded_rejection(state)?;
    let start = usize::try_from(rejection.span().start()).ok();
    if start != Some(paren) {
        return Err(format!(
            "the span starts at byte {start:?}, expected the opening parenthesis at byte {paren}"
        ));
    }
    Ok(())
}

/// The rejection's recognizer-basis span covers the whole non-ASCII character.
#[then("the span covers the whole character")]
fn span_covers_whole_character(state: &AdmissionState) -> Result<(), String> {
    let source = recorded_source(state)?;
    let at = source
        .find('é')
        .ok_or_else(|| "the source has no non-ASCII character".to_owned())?;
    let width = source
        .get(at..)
        .and_then(|tail| tail.chars().next())
        .map_or(0, char::len_utf8);
    let rejection = recorded_rejection(state)?;
    let span = rejection.span();
    if rejection.basis() != SpanBasis::Recognizer {
        return Err(format!(
            "the span basis is {:?}, expected Recognizer",
            rejection.basis()
        ));
    }
    if usize::try_from(span.start()).ok() != Some(at)
        || usize::try_from(span.end()).ok() != Some(at + width)
    {
        return Err(format!(
            "the span is [{}..{}), expected [{at}..{})",
            span.start(),
            span.end(),
            at + width
        ));
    }
    Ok(())
}

/// Whether `[start, end)` is ordered and lies between `low` and `high`.
fn span_is_inside(start: usize, end: usize, low: usize, high: usize) -> bool {
    let ordered = start <= end;
    let above = low <= start;
    ordered && above && end <= high
}

/// The rejection's span lies inside the appended rule.
#[then("the span lies inside the added rule")]
fn span_lies_inside_added_rule(state: &AdmissionState) -> Result<(), String> {
    let source = recorded_source(state)?;
    let added = state
        .added_rule_start
        .with_ref(|start| *start)
        .ok_or_else(|| "no added-rule offset was recorded before the assertion".to_owned())?;
    let rejection = recorded_rejection(state)?;
    let span = rejection.span();
    let start = usize::try_from(span.start())
        .map_err(|_| format!("the span start {} does not fit a usize", span.start()))?;
    let end = usize::try_from(span.end())
        .map_err(|_| format!("the span end {} does not fit a usize", span.end()))?;
    if !span_is_inside(start, end, added, source.len()) {
        return Err(format!(
            "the span [{start}, {end}) is not inside the added rule [{added}, {})",
            source.len()
        ));
    }
    Ok(())
}

/// The rejection's whole-source-basis span covers the whole source.
#[then("the span is the whole source")]
fn span_is_whole_source(state: &AdmissionState) -> Result<(), String> {
    let source = recorded_source(state)?;
    let rejection = recorded_rejection(state)?;
    let span = rejection.span();
    if rejection.basis() != SpanBasis::WholeSource {
        return Err(format!(
            "the span basis is {:?}, expected WholeSource",
            rejection.basis()
        ));
    }
    if span.start() != 0 || usize::try_from(span.end()).ok() != Some(source.len()) {
        return Err(format!(
            "the span is [{}..{}), expected the whole source [0..{})",
            span.start(),
            span.end(),
            source.len()
        ));
    }
    Ok(())
}

/// Both admitted policies and their canonical bytes are equal.
#[then("the two policies and their canonical bytes are equal")]
fn policies_and_canonical_bytes_equal(state: &AdmissionState) -> Result<(), String> {
    let first = recorded_outcome(state)?;
    let second = state
        .other_outcome
        .with_ref(Clone::clone)
        .ok_or_else(|| "no second outcome was recorded before the assertion".to_owned())?;
    let (Outcome::Admitted(left), Outcome::Admitted(right)) = (&first, &second) else {
        return Err(format!(
            "both sources must be admitted: {first:?}, {second:?}"
        ));
    };
    if left.policy() != right.policy() {
        return Err(format!(
            "the policies differ: {:?} and {:?}",
            policy_rules(left.policy()),
            policy_rules(right.policy())
        ));
    }
    if left.policy().to_canonical_bytes().as_bytes()
        != right.policy().to_canonical_bytes().as_bytes()
    {
        return Err("the canonical IR bytes differ".to_owned());
    }
    let left_tokens = canonical_tokens(left.policy()).bytes();
    let right_tokens = canonical_tokens(right.policy()).bytes();
    if left_tokens != right_tokens {
        return Err("the canonical token bytes differ".to_owned());
    }
    Ok(())
}
