//! The admission behaviour scenarios, bound to
//! `tests/admission/features/policy_admission.feature`.
//!
//! The feature file is the readable specification: the committed baseline and
//! its mutations are admitted with their committed rule lists, each registered
//! atom maps to its comparison, reversed operands and profile faults are
//! refused at the profile stage, byte-level faults are refused at the
//! recognizer stage, and spacing changes the source without changing the
//! policy. Every variant is derived from the baseline at test time, so the
//! scenarios cannot drift into describing a different module.
//!
//! The state is a `Slot`-bearing struct rather than a `&mut` world fixture,
//! following `tests/toolchain/bdd.rs`: every step borrows the state immutably
//! and fills one slot. The `Then` steps live in the child module so this file
//! stays within the repository's module-size bound.

mod source_map;
mod then;

mod fixture {
    //! The per-scenario state fixture generated for each BDD scenario.
    //!
    //! `rstest`'s fixture expansion wraps a single-expression body in braces,
    //! which `unused_braces` rejects. The expectation is scoped to this module
    //! so it covers only the generation it is about.

    #![expect(
        unused_braces,
        reason = "rstest fixture expansion wraps a single-expression body in braces"
    )]

    use rstest::fixture;

    use super::AdmissionState;

    /// The per-scenario state, built empty for each generated test.
    #[fixture]
    pub fn state() -> AdmissionState { AdmissionState::default() }
}

pub use fixture::state;
use rstest_bdd::Slot;
use rstest_bdd_macros::{ScenarioState, given, scenario, when};

use crate::{
    corpus::{self, Entry},
    support::{Outcome, decide},
};

/// Cargo recompiles this target when the specification changes.
///
/// `#[scenario]` reads the feature file itself, which Cargo cannot fingerprint,
/// so without this reference an edited feature file can leave a previously
/// expanded binary in place.
const _: [&str; 1] = [include_str!("../features/policy_admission.feature")];

/// The baseline source.
const BASELINE: &str = "examples/tenant-write/policy.rego";

/// The weakened administrator mutation.
const CROSS_TENANT: &str = "examples/tenant-write/mutations/cross-tenant-admin/policy.rego";

/// The comparison the parenthesized scenario wraps.
const COMPARISON: &str = "input.subject.tenant == input.resource.tenant";

/// The default rule the missing-default scenario removes.
const DEFAULT_RULE: &str = "default allow := false\n";

/// The state one scenario accumulates.
#[derive(Default, ScenarioState)]
struct AdmissionState {
    /// The source the scenario admits.
    source: Slot<String>,
    /// The second source of the spacing scenario.
    other_source: Slot<String>,
    /// The comparison a one-rule source spells.
    comparison: Slot<String>,
    /// The byte offset of the wrapped comparison's opening parenthesis.
    paren_offset: Slot<usize>,
    /// The byte offset where the appended rule starts.
    added_rule_start: Slot<usize>,
    /// What admission decided about the first source.
    outcome: Slot<Outcome>,
    /// What admission decided about the second source.
    other_outcome: Slot<Outcome>,
}

/// The manifest entry at `path`, or a failure naming the absence.
fn find_entry(path: &str) -> Result<Entry, String> {
    corpus::entries()?
        .into_iter()
        .find(|entry| entry.label() == path)
        .ok_or_else(|| format!("the manifest has no fixture at `{path}`"))
}

/// The committed baseline source, read through the manifest.
fn baseline() -> Result<String, String> { manifest_source(BASELINE) }

/// The source of the manifest entry at `path`.
fn manifest_source(path: &str) -> Result<String, String> { corpus::source(&find_entry(path)?) }

/// The recorded source, or a failure naming the missing step.
fn recorded_source(state: &AdmissionState) -> Result<String, String> {
    state
        .source
        .with_ref(String::clone)
        .ok_or_else(|| "no source was recorded before the step".to_owned())
}

/// Record the baseline as the source to admit.
#[given("the baseline tenant-write source")]
fn baseline_source(state: &AdmissionState) -> Result<(), String> {
    state.source.set(baseline()?);
    Ok(())
}

/// Record the cross-tenant-admin mutation as the source to admit.
#[given("the cross-tenant-admin mutation source")]
fn cross_tenant_source(state: &AdmissionState) -> Result<(), String> {
    state.source.set(manifest_source(CROSS_TENANT)?);
    Ok(())
}

/// Record a source whose header is the profile header and whose one rule
/// holds only `comparison`.
#[given("a one-rule source whose only comparison is {comparison}")]
fn one_comparison_source(state: &AdmissionState, comparison: String) {
    let source = format!(
        "package authz\n\nimport rego.v1\n\ndefault allow := false\n\nallow if {{\n    \
         {comparison}\n}}\n"
    );
    state.comparison.set(comparison);
    state.source.set(source);
}

/// Record the baseline preceded by a comment block whose body spells
/// `METADATA`.
#[given("the baseline source preceded by a METADATA comment block")]
fn metadata_source(state: &AdmissionState) -> Result<(), String> {
    state
        .source
        .set(format!("# METADATA\n# title: admission\n{}", baseline()?));
    Ok(())
}

/// Record the baseline with the first comparison wrapped in parentheses.
#[given("the baseline source with one comparison wrapped in parentheses")]
fn parenthesised_source(state: &AdmissionState) -> Result<(), String> {
    let source = baseline()?;
    let wrapped = format!("({COMPARISON})");
    let derived = source.replacen(COMPARISON, &wrapped, 1);
    if derived == source {
        return Err(format!("the baseline must contain `{COMPARISON}`"));
    }
    let offset = derived
        .find(&wrapped)
        .ok_or_else(|| "the wrapped comparison must be present".to_owned())?;
    state.paren_offset.set(offset);
    state.source.set(derived);
    Ok(())
}

/// Record the baseline with a non-ASCII character in a trailing comment.
#[given("the baseline source with a non-ASCII character in a comment")]
fn non_ascii_source(state: &AdmissionState) -> Result<(), String> {
    state.source.set(format!("{}# café\n", baseline()?));
    Ok(())
}

/// Record the baseline followed by a rule whose literal uses `not`.
#[given("the baseline source followed by a rule that uses not")]
fn not_rule_source(state: &AdmissionState) -> Result<(), String> {
    let base = baseline()?;
    let start = base.len();
    let source = format!("{base}allow if {{\n    not input.action == \"write\"\n}}\n");
    state.added_rule_start.set(start);
    state.source.set(source);
    Ok(())
}

/// Record a source with the profile header and seventeen admitted rules.
#[given("a source with seventeen admitted rules")]
fn seventeen_rule_source(state: &AdmissionState) {
    let mut source = String::from("package authz\n\nimport rego.v1\n\ndefault allow := false\n");
    for _ in 0..17 {
        source.push_str("\nallow if {\n    input.action == \"write\"\n}\n");
    }
    state.source.set(source);
}

/// Record the baseline with its default rule removed.
#[given("the baseline source without its default rule")]
fn missing_default_source(state: &AdmissionState) -> Result<(), String> {
    let base = baseline()?;
    let without = base.replacen(DEFAULT_RULE, "", 1);
    if without == base {
        return Err("the baseline must contain its default rule".to_owned());
    }
    state.source.set(without);
    Ok(())
}

/// Record a source the pinned frontend cannot parse.
#[given("a source that is not Rego")]
fn invalid_source(state: &AdmissionState) {
    state
        .source
        .set("package authz\n\nallow if { input.action == }\n".to_owned());
}

/// Record the baseline and a copy with extra blank lines and comments.
#[given("the baseline source and a copy with extra blank lines and comments")]
fn spaced_sources(state: &AdmissionState) -> Result<(), String> {
    let base = baseline()?;
    let spaced = base
        .replacen(
            "import rego.v1\n",
            "\n# a spacing comment\nimport rego.v1\n\n\n",
            1,
        )
        .replacen(
            "    input.action == \"write\"\n",
            "\n    input.action == \"write\"\n\n",
            1,
        );
    if spaced == base {
        return Err("the spaced copy must differ from the baseline".to_owned());
    }
    state.source.set(base);
    state.other_source.set(spaced);
    Ok(())
}

/// Admit the recorded source.
#[when("the library admits it")]
fn admit_recorded(state: &AdmissionState) -> Result<(), String> {
    let source = recorded_source(state)?;
    let outcome = decide(&source)?;
    state.outcome.set(outcome);
    Ok(())
}

/// Admit both recorded sources.
#[when("the library admits both")]
fn admit_both(state: &AdmissionState) -> Result<(), String> {
    let first = recorded_source(state)?;
    let second = state
        .other_source
        .with_ref(String::clone)
        .ok_or_else(|| "no second source was recorded before admission".to_owned())?;
    let first_outcome = decide(&first)?;
    let second_outcome = decide(&second)?;
    state.outcome.set(first_outcome);
    state.other_outcome.set(second_outcome);
    Ok(())
}

/// The baseline is admitted with its committed IR.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "The baseline is admitted with its committed IR"
)]
fn baseline_is_admitted(#[from(state)] state: AdmissionState) {}

/// The weakened administrator mutation is admitted with its committed IR.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "The weakened administrator rule is admitted"
)]
fn weakened_administrator_is_admitted(#[from(state)] state: AdmissionState) {}

/// Each registered comparison maps to its atom.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "Each comparison maps to its atom"
)]
fn each_comparison_maps_to_its_atom(
    #[from(state)] state: AdmissionState,
    comparison: String,
    atom: String,
) {
}

/// Reversed operands are refused at the profile stage.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "Reversed operands are unsupported"
)]
fn reversed_operands_are_unsupported(#[from(state)] state: AdmissionState, reversed: String) {}

/// A metadata comment is refused at the recognizer stage.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "A metadata annotation is refused although the frontend drops it"
)]
fn metadata_annotation_is_refused(#[from(state)] state: AdmissionState) {}

/// A redundant parenthesis is refused at the recognizer stage.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "A parenthesized comparison is refused although the frontend drops it"
)]
fn parenthesised_comparison_is_refused(#[from(state)] state: AdmissionState) {}

/// A non-ASCII byte in a comment is refused at the recognizer stage.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "A byte the profile does not permit is refused"
)]
fn forbidden_byte_is_refused(#[from(state)] state: AdmissionState) {}

/// A `not` literal in an unreachable rule is refused at the profile stage.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "An unsupported construct in an unreachable rule is refused"
)]
fn unreachable_not_rule_is_refused(#[from(state)] state: AdmissionState) {}

/// A seventeenth rule is refused at the profile stage.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "A seventeenth rule is refused"
)]
fn seventeenth_rule_is_refused(#[from(state)] state: AdmissionState) {}

/// A missing default is refused with a whole-source span.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "A missing default has no locus"
)]
fn missing_default_is_refused(#[from(state)] state: AdmissionState) {}

/// A syntax error is invalid input.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "A source the pinned frontend cannot parse is invalid input"
)]
fn unparsable_source_is_invalid_input(#[from(state)] state: AdmissionState) {}

/// Spacing changes the source without changing the policy.
#[scenario(
    path = "tests/admission/features/policy_admission.feature",
    name = "Spacing changes the source map and not the policy"
)]
fn spacing_does_not_change_the_policy(#[from(state)] state: AdmissionState) {}
