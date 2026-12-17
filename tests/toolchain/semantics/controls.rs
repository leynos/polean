//! The semantic negative controls for the pinned Lean development check.
//!
//! Each control is one exact textual edit to a disposable copy under `target/`,
//! and each must make the fixed checks fail for its own declared reason. A
//! syntax error, a timeout, a missing tool or an unrelated build failure is not
//! a kill: [`Control::expects`] names a substring the diagnostics must contain,
//! and a control without it is reported inconclusive.
//!
//! The anchors are exact, so a control fails closed when the source it describes
//! drifts rather than silently replacing nothing. The tracked accepted sources
//! are never edited; only the disposable copy is.

use super::{
    package::Package,
    staging::{Mutation, MutationTarget},
};

/// One control: a single exact edit and the diagnostic it must produce.
pub struct Control {
    /// The name recorded in the evidence ledger.
    pub name: &'static str,
    /// The edits the control applies, in order.
    pub mutations: &'static [Mutation],
    /// Substrings the failed check's diagnostics must all contain.
    pub expects: &'static [&'static str],
}

/// The head atom is dropped from the executable body fold.
///
/// The declarations do not share the fold, so only the fold-correspondence
/// lemma can reject it.
pub const HEAD_DROPPED: Control = Control {
    name: "head-atom-dropped",
    mutations: &[Mutation {
        path: MutationTarget::Package("Polean/TenantWrite/Semantics.lean"),
        anchor: "def evalRule (P : Atom → Bool) (rule : Rule) : Bool := rule.atoms.all P",
        replacement: "def evalRule (P : Atom → Bool) (rule : Rule) : Bool := rule.tail.all P",
    }],
    expects: &["Type mismatch", "Polean/TenantWrite/Semantics.lean"],
};

/// `unlocked` is changed to read `locked` in **both** evaluators, the co-bug
/// the plan names: the abstraction equality alone can still hold, because both
/// sides move together, so only the atom-correspondence lemma and the
/// complement/true-false witnesses can reject it.
pub const UNLOCKED_COBUG: Control = Control {
    name: "unlocked-cobug-both-evaluators",
    mutations: &[
        Mutation {
            path: MutationTarget::Package("Polean/TenantWrite/Semantics.lean"),
            anchor: "  | .unlocked => !request.resource.locked",
            replacement: "  | .unlocked => request.resource.locked",
        },
        Mutation {
            path: MutationTarget::Package("Polean/TenantWrite/Semantics.lean"),
            anchor: "  | .unlocked => !facts.locked",
            replacement: "  | .unlocked => facts.locked",
        },
    ],
    expects: &["unsolved goals", "Polean/TenantWrite/Semantics.lean"],
};

/// The empty policy is made to allow, so the disjunction base case is wrong.
pub const EMPTY_POLICY_ALLOWS: Control = Control {
    name: "empty-policy-allows",
    mutations: &[Mutation {
        path: MutationTarget::Package("Polean/TenantWrite/Semantics.lean"),
        anchor: "def evalPolicy (P : Atom → Bool) (policy : Policy) : Bool := policy.rules.any \
                 (evalRule P)",
        replacement: "def evalPolicy (P : Atom → Bool) (policy : Policy) : Bool :=\n  \
                      policy.rules.isEmpty || policy.rules.any (evalRule P)",
    }],
    expects: &["unsolved goals", "Polean/TenantWrite/Semantics.lean"],
};

/// A root statement weakened with a same-tenant premise.
///
/// The weakened theorem still proves a true proposition, so only an exact use
/// site at the unconditional type rejects it. The behavioural scenario uses it.
pub const WEAKENED_ROOT: Control = Control {
    name: "root-weakened-with-premise",
    mutations: &[Mutation {
        path: MutationTarget::Package("Polean/TenantWrite/Abstraction.lean"),
        anchor: "theorem abstraction_preserves (policy : Policy) (request : Request) :\n    \
                 evalRequest policy request = evalFacts policy (alpha request) :=\n  \
                 evalPolicy_alpha policy request\n\n/-- The same preservation, stated over the \
                 declarative meaning rather than the\nexecutable folds. -/\ntheorem \
                 declarative_abstraction_preserves (policy : Policy) (request : Request) :\n    \
                 PolicyHolds (fun atom => RequestAtomHolds atom request) policy ↔\n      \
                 PolicyHolds (fun atom => FactAtomHolds atom (alpha request)) policy := by\n  rw \
                 [← evalRequest_eq_true_iff, ← evalFacts_eq_true_iff, abstraction_preserves]",
        replacement: "theorem abstraction_preserves (policy : Policy) (request : Request)\n    \
                      (hsame : request.subject.tenant = request.resource.tenant) :\n    \
                      evalRequest policy request = evalFacts policy (alpha request) := by\n  have \
                      _ := hsame\n  exact evalPolicy_alpha policy request\n\n/-- The same \
                      preservation, stated over the declarative meaning rather than \
                      the\nexecutable folds. -/\ntheorem declarative_abstraction_preserves \
                      (policy : Policy) (request : Request)\n    (hsame : request.subject.tenant \
                      = request.resource.tenant) :\n    PolicyHolds (fun atom => RequestAtomHolds \
                      atom request) policy ↔\n      PolicyHolds (fun atom => FactAtomHolds atom \
                      (alpha request)) policy := by\n  rw [← evalRequest_eq_true_iff, ← \
                      evalFacts_eq_true_iff,\n    abstraction_preserves policy request hsame]",
    }],
    expects: &["Type mismatch", "SemanticsChecks.lean"],
};

/// A closed witness proved by native computation.
///
/// The theorem is still true, so only the axiom guard rejects it. The
/// behavioural scenario uses it.
pub const NATIVE_COMPUTATION: Control = Control {
    name: "native-computation-witness",
    mutations: &[Mutation {
        path: MutationTarget::Checks,
        anchor: "theorem baseline_denies_cross_tenant : evalRequest baseline \
                 crossTenantAdminWrite = false := by\n  decide",
        replacement: "theorem baseline_denies_cross_tenant : evalRequest baseline \
                      crossTenantAdminWrite = false := by\n  native_decide",
    }],
    expects: &["does not match generated message", "native_decide"],
};

/// A closed witness admitted with `sorry`.
///
/// The axiom guard reports `sorryAx`, which the accepted guard does not allow, so
/// the admitted-proof control requires the guard mismatch rather than a warning
/// alone.
pub const ADMITTED_PROOF: Control = Control {
    name: "admitted-proof",
    mutations: &[Mutation {
        path: MutationTarget::Checks,
        anchor: "theorem baseline_denies_cross_tenant : evalRequest baseline \
                 crossTenantAdminWrite = false := by\n  decide",
        replacement: "theorem baseline_denies_cross_tenant : evalRequest baseline \
                      crossTenantAdminWrite = false := by\n  sorry",
    }],
    expects: &["does not match generated message", "sorryAx"],
};

/// What one control observed.
#[derive(Clone)]
pub struct Outcome {
    /// The control's name.
    pub name: &'static str,
    /// Whether the check failed and its diagnostics named [`Control::expects`].
    pub killed: bool,
    /// The check's outcome and diagnostics, for the evidence ledger.
    pub detail: String,
}

/// Run one control on its own disposable package copy.
///
/// # Errors
///
/// Returns a diagnostic when the copy cannot be made, the anchor has drifted, or
/// a process cannot start. A check that failed for the wrong reason is a
/// reported [`Outcome`] with `killed` false, not an error.
pub fn run(control: &Control) -> Result<Outcome, String> {
    let package = Package::prepare_with(control.mutations)
        .map_err(|error| format!("{}: {error}", control.name))?;
    let report = package.check()?;
    let diagnostics = report.diagnostics();
    let killed = report.outcome.is_err()
        && control
            .expects
            .iter()
            .all(|expected| diagnostics.contains(expected));
    Ok(Outcome {
        name: control.name,
        killed,
        detail: format!(
            "outcome {:?}, expected {expects:?}\n{diagnostics}",
            report.outcome,
            expects = control.expects
        ),
    })
}

/// Explain why an outcome is not a kill, naming the expected diagnostic.
///
/// # Errors
///
/// Returns the explanation when the control was not killed; `Ok(())` when it was.
pub fn require_killed(outcome: &Outcome) -> Result<(), String> {
    if outcome.killed {
        return Ok(());
    }
    Err(format!(
        "the control {} was not rejected for its intended reason:\n{}",
        outcome.name, outcome.detail
    ))
}
