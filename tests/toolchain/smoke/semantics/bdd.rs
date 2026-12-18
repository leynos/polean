//! The checked tenant-write semantics, bound to
//! `tests/features/policy_semantics.feature`.
//!
//! The feature file is the readable specification. The first scenario receives
//! the clean package's report through an explicit fixture and asserts the three
//! results the development check establishes: the baseline denies a cross-tenant
//! administrator write, the tenant-free rule allows it, and the universal
//! theorem has its exact type. The fixed checks state all three directly, so the
//! scenario reads the clean package's acceptance rather than re-deriving a
//! decision in Rust.
//!
//! The second and third scenarios are negative fixtures. Each builds its own
//! disposable package copy with one exact edit and asserts that the check is
//! rejected for that edit's reason: a weakened root fails the exact type use, and
//! a native-computation axiom fails the axiom guard. A scenario that passes is
//! evidence about this build of the library and the pinned kernel; it is not
//! evidence about Rego, a runtime, or attribute authenticity.
//!
//! The state is a `Slot`-bearing struct rather than a `&mut` world fixture, for
//! the same reason as [`crate::bdd`]: `rstest-bdd` 0.6.0 documents a rustc
//! internal compiler error for the macro-driven mutable world on the pinned
//! nightly.

use rstest_bdd::Slot;
use rstest_bdd_macros::{ScenarioState, given, scenario, then, when};

use crate::semantics::{
    controls::{self, NATIVE_COMPUTATION, Outcome, WEAKENED_ROOT},
    package::Package,
    report::Report,
};

/// Cargo recompiles this target when the specification changes.
const _: [&str; 1] = [include_str!("../../../features/policy_semantics.feature")];

/// The per-scenario state: a clean report, or one control's outcome.
#[derive(Default, ScenarioState)]
struct SemanticsState {
    /// Whether the clean package's fixed checks were accepted.
    clean_accepted: Slot<bool>,
    /// The control outcome, when the scenario runs one.
    outcome: Slot<Outcome>,
}

mod fixture {
    //! The per-scenario state and clean-report fixtures.
    //!
    //! `rstest`'s fixture expansion wraps a single-expression body in braces,
    //! which `unused_braces` rejects. The expectation is scoped to this module so
    //! it covers only the generation it is about.

    #![expect(
        unused_braces,
        reason = "rstest fixture expansion wraps a single-expression body in braces"
    )]

    use rstest::fixture;

    use super::{Package, Report, SemanticsState};

    /// A fresh, empty state for each scenario.
    #[fixture]
    pub fn state() -> SemanticsState { SemanticsState::default() }

    /// Build the clean package and run its fixed checks for this scenario.
    ///
    /// Each scenario receives its own report through fixture injection; nothing
    /// is memoised in process-global state, so the result is independent of
    /// which test ran first.
    #[fixture]
    pub fn clean_report() -> Result<Report, String> {
        let package = Package::prepare()?;
        package.check()
    }
}

pub use fixture::{clean_report, state};

/// Load the fixed baseline and weakened policies by running the clean check.
#[given("the fixed baseline and weakened administrator policies")]
fn baseline_and_weakened(state: &SemanticsState, clean_report: &Report) {
    state.clean_accepted.set(clean_report.outcome.is_ok());
}

/// Select the cross-tenant administrator write request.
///
/// The request is named in the fixture module, `Fixtures.crossTenantAdminWrite`,
/// and its decision is asserted by the fixed checks, so this step records that
/// the scenario is about that request without duplicating its fields.
#[given("a write request from an administrator in another tenant")]
fn cross_tenant_request(state: &SemanticsState) -> Result<(), String> {
    state
        .clean_accepted
        .get()
        .ok_or_else(|| "the fixed policies were not loaded first".to_owned())
        .map(|_| ())
}

/// Run the pinned Lean check over the fixed semantic examples.
#[when("the pinned Lean checks the fixed semantic examples")]
fn lean_checks(state: &SemanticsState, clean_report: &Report) -> Result<(), String> {
    let accepted = state
        .clean_accepted
        .get()
        .ok_or_else(|| "the fixed policies were not loaded first".to_owned())?;
    if accepted {
        return Ok(());
    }
    Err(format!(
        "the clean fixed checks were not accepted:\n{}",
        clean_report.diagnostics()
    ))
}

/// The baseline denies the cross-tenant request, as the fixed witness states.
#[then("the baseline decision is false")]
fn baseline_denies(state: &SemanticsState) -> Result<(), String> {
    expect_clean(state, "the baseline cross-tenant witness")
}

/// The weakened rule allows it, as the fixed witness states.
#[then("the weakened-policy decision is true")]
fn weakened_allows(state: &SemanticsState) -> Result<(), String> {
    expect_clean(state, "the weakened-policy witness")
}

/// The universal theorem has its exact expected type, which the fixed use checks.
#[then("the universal abstraction theorem has its exact expected type")]
fn universal_theorem_typed(state: &SemanticsState) -> Result<(), String> {
    expect_clean(state, "the exact abstraction-theorem use")
}

/// Stage the weakened-root control.
#[given("a scratch theorem requiring equal tenants")]
fn weakened_theorem(state: &SemanticsState) -> Result<(), String> {
    state.outcome.set(controls::run(&WEAKENED_ROOT)?);
    Ok(())
}

/// Use the weakened theorem at the unconditional type.
#[when("the fixed check uses it at the unconditional abstraction type")]
fn exact_type_use(state: &SemanticsState) -> Result<(), String> {
    require_outcome(state, "the weakened root").map(|_| ())
}

/// Lean reports a type mismatch for the unconditional use.
#[then("Lean rejects the expected theorem-type check")]
fn type_mismatch(state: &SemanticsState) -> Result<(), String> {
    let outcome = require_outcome(state, "the weakened root")?;
    controls::require_killed(&outcome)
}

/// No success is reported for the weakened package.
#[then("the development check does not report success")]
fn not_successful(state: &SemanticsState) -> Result<(), String> {
    let outcome = require_outcome(state, "the last control")?;
    if outcome.killed {
        return Ok(());
    }
    Err(format!(
        "the check reported success for {}:\n{}",
        outcome.name, outcome.detail
    ))
}

/// Stage the native-computation control.
#[given("a scratch witness with a native-computation axiom")]
fn native_witness(state: &SemanticsState) -> Result<(), String> {
    state.outcome.set(controls::run(&NATIVE_COMPUTATION)?);
    Ok(())
}

/// Run the axiom-dependency check over the scratch witness.
#[when("the fixed axiom-dependency check runs")]
fn axiom_check(state: &SemanticsState) -> Result<(), String> {
    require_outcome(state, "the native-computation witness").map(|_| ())
}

/// The unexpected axiom is rejected by the guard.
#[then("the unexpected axiom is rejected")]
fn axiom_rejected(state: &SemanticsState) -> Result<(), String> {
    let outcome = require_outcome(state, "the native-computation witness")?;
    controls::require_killed(&outcome)
}

/// The clean check was accepted, or this names which assertion is unmet.
fn expect_clean(state: &SemanticsState, what: &str) -> Result<(), String> {
    match state.clean_accepted.get() {
        Some(true) => Ok(()),
        Some(false) => Err(format!("the clean fixed checks did not establish {what}")),
        None => Err(format!(
            "{what} was asserted before the fixed policies loaded"
        )),
    }
}

/// The staged control outcome, or a diagnostic naming the missing setup.
fn require_outcome(state: &SemanticsState, what: &str) -> Result<Outcome, String> {
    state
        .outcome
        .get()
        .ok_or_else(|| format!("{what} was used before its control ran"))
}

/// The tenant guard changes the cross-tenant decision.
#[ignore = "needs make tools; run make lean-semantics"]
#[scenario(
    path = "tests/features/policy_semantics.feature",
    name = "The tenant guard changes the cross-tenant decision"
)]
fn tenant_guard_changes_decision(
    #[from(state)] _state: SemanticsState,
    #[from(clean_report)] _clean_report: Result<Report, String>,
) -> Result<(), String> {
    Ok(())
}

/// A conditional replacement is not the universal theorem.
#[ignore = "needs make tools; run make lean-semantics"]
#[scenario(
    path = "tests/features/policy_semantics.feature",
    name = "A conditional replacement is not the universal theorem"
)]
fn conditional_replacement_is_rejected(
    #[from(state)] _state: SemanticsState,
    #[from(clean_report)] _clean_report: Result<Report, String>,
) -> Result<(), String> {
    Ok(())
}

/// A shortcut cannot supply accepted semantic evidence.
#[ignore = "needs make tools; run make lean-semantics"]
#[scenario(
    path = "tests/features/policy_semantics.feature",
    name = "A shortcut cannot supply accepted semantic evidence"
)]
fn shortcut_is_rejected(
    #[from(state)] _state: SemanticsState,
    #[from(clean_report)] _clean_report: Result<Report, String>,
) -> Result<(), String> {
    Ok(())
}
