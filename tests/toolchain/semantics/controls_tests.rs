//! Tests for [`super::diagnosed`], the record matcher a control is credited by.
//!
//! A control is killed only when one error record both locates the mutated
//! source and carries its expected text. These cases supply synthetic compiler
//! output for the ways a weaker check could pass for the wrong reason: the text
//! and the path in different records, the path only in another diagnostic's
//! message, or the expected axiom named by a warning rather than by the failing
//! guard.

use super::{Control, diagnosed};

/// A synthetic control with no mutations, for exercising the matcher alone.
const fn control(source: &'static str, expects: &'static [&'static str]) -> Control {
    Control {
        name: "synthetic",
        mutations: &[],
        source,
        expects,
    }
}

/// A Lake build error carries both the source location and its message.
#[test]
fn a_lake_error_record_matches_its_location_and_message() {
    let diagnostics = "\
✖ [3/6] Building Polean.TenantWrite.Semantics (2.1s)
trace: .> LEAN_PATH=/tmp/polean/library lean /tmp/polean/Polean/TenantWrite/Semantics.lean --json
error: Polean/TenantWrite/Semantics.lean:128:71: unsolved goals
case unlocked
request : Request
⊢ False
error: Polean/TenantWrite/Semantics.lean:134:61: unsolved goals
case unlocked
facts : Facts
⊢ False
stderr:
error: build failed
";
    let unlocked = control("Polean/TenantWrite/Semantics.lean", &["unsolved goals"]);
    assert!(
        diagnosed(&unlocked, diagnostics),
        "the located error must match"
    );
    let elsewhere = control("Polean/TenantWrite/Semantics.lean", &["Type mismatch"]);
    assert!(
        !diagnosed(&elsewhere, diagnostics),
        "a message absent from every error record must not match"
    );
}

/// Text in one file's error cannot be supplied by another file's error.
#[test]
fn an_unrelated_failure_does_not_match_the_expected_text() {
    let diagnostics = "\
error: Polean/TenantWrite/Semantics.lean:20:2: unused variable `x`
error: Polean/TenantWrite/Model.lean:5:2: unsolved goals
⊢ False
";
    let unrelated = control("Polean/TenantWrite/Semantics.lean", &["unsolved goals"]);
    assert!(
        !diagnosed(&unrelated, diagnostics),
        "the expected text at another location must not be credited"
    );
}

/// A path named in another record's message cannot locate the failing error.
#[test]
fn a_location_name_in_another_record_does_not_match() {
    let diagnostics = "\
error: Polean/TenantWrite/Model.lean:5:2: Type mismatch near Polean/TenantWrite/Semantics.lean:20:2
";
    let misplaced = control("Polean/TenantWrite/Semantics.lean", &["Type mismatch"]);
    assert!(
        !diagnosed(&misplaced, diagnostics),
        "a path mentioned in a message must not stand in for the diagnostic header"
    );
}

/// A direct `lean` guard mismatch keeps its generated `+ info:` line.
#[test]
fn a_guard_mismatch_record_keeps_its_generated_message() {
    let diagnostics = "\
/tmp/polean/examples/SemanticsChecks.lean:76:8: warning: declaration uses `sorry`
'Polean.TenantWrite.Checks.baseline_denies_cross_tenant' depends on axioms: [sorryAx]
/tmp/polean/examples/SemanticsChecks.lean:314:0: error: ❌️ Docstring on `#guard_msgs` does not \
                       match generated message:

- info: 'Polean.TenantWrite.Checks.baseline_denies_cross_tenant' does not depend on any axioms
+ info: 'Polean.TenantWrite.Checks.baseline_denies_cross_tenant' depends on axioms: [sorryAx]
";
    let admitted = control(
        "examples/SemanticsChecks.lean",
        &["does not match generated message", "sorryAx"],
    );
    assert!(
        diagnosed(&admitted, diagnostics),
        "the guard mismatch must match"
    );
    let native = control(
        "examples/SemanticsChecks.lean",
        &["does not match generated message", "native_decide"],
    );
    assert!(
        !diagnosed(&native, diagnostics),
        "an axiom absent from the error record must not match"
    );
}

/// A warning's axiom text cannot satisfy a guard-mismatch expectation.
#[test]
fn a_warning_cannot_supply_the_expected_diagnostic() {
    let diagnostics = "\
/tmp/polean/examples/SemanticsChecks.lean:76:8: warning: declaration uses `sorry`
'Polean.TenantWrite.Checks.baseline_denies_cross_tenant' depends on axioms: [sorryAx]
/tmp/polean/examples/Other.lean:12:0: error: some other failure
";
    let admitted = control(
        "examples/SemanticsChecks.lean",
        &["does not match generated message", "sorryAx"],
    );
    assert!(
        !diagnosed(&admitted, diagnostics),
        "a warning in the right file must not be credited for the error"
    );
}
