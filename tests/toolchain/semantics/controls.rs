//! The semantic negative controls for the pinned Lean development check.
//!
//! Each control is one exact textual edit to a disposable copy under `target/`,
//! and each must make the fixed checks fail for its own declared reason. A
//! syntax error, a timeout, a missing tool or an unrelated build failure is not
//! a kill: one error record must both locate [`Control::source`] and contain
//! every substring in [`Control::expects`], and a control without that is
//! reported inconclusive.
//!
//! The anchors are exact, so a control fails closed when the source it describes
//! drifts rather than silently replacing nothing. The tracked accepted sources
//! are never edited; only the disposable copy is.

use std::path::Path;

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
    /// The source file the failing diagnostic record must locate.
    pub source: &'static str,
    /// Substrings one error record located at [`Control::source`] must contain.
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
    source: "Polean/TenantWrite/Semantics.lean",
    expects: &["Type mismatch"],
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
    source: "Polean/TenantWrite/Semantics.lean",
    expects: &["unsolved goals"],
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
    source: "Polean/TenantWrite/Semantics.lean",
    expects: &["unsolved goals"],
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
    source: "examples/SemanticsChecks.lean",
    expects: &["Type mismatch"],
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
    source: "examples/SemanticsChecks.lean",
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
    source: "examples/SemanticsChecks.lean",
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
    let killed = report.outcome.is_err() && diagnosed(control, &diagnostics);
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

/// One error record from the combined compiler diagnostics.
struct ErrorRecord {
    /// Whether the record's header is an `error:` diagnostic.
    is_error: bool,
    /// The source path its header located, if any.
    path: Option<String>,
    /// The header and every continuation line that follows it.
    text: String,
}

/// The diagnostic kinds that begin a new record.
const LEADING_KINDS: [(&str, &str); 4] = [
    ("error", "error: "),
    ("warning", "warning: "),
    ("info", "info: "),
    ("note", "note: "),
];

/// The kind and remaining text of a line that opens with a diagnostic kind.
fn leading_kind(line: &str) -> Option<(&'static str, &str)> {
    LEADING_KINDS
        .iter()
        .find_map(|(kind, prefix)| line.strip_prefix(*prefix).map(|rest| (*kind, rest)))
}

/// The path in a `path:line:column` location, when it is well formed.
fn location_path(location: &str) -> Option<&str> {
    let (prefix, line) = location.rsplit_once(':')?;
    let (path, column) = prefix.rsplit_once(':')?;
    let numeric = line.parse::<u32>().is_ok() && column.parse::<u32>().is_ok();
    (numeric && !path.is_empty()).then_some(path)
}

/// Parse a direct `lean` header, `<path>:<line>:<column>: <kind>: <message>`.
fn lean_style_header(line: &str) -> Option<(&'static str, &str)> {
    let (location, message) = line.split_once(": ")?;
    let (kind, _) = leading_kind(message)?;
    let path = location_path(location)?;
    Some((kind, path))
}

/// Parse a Lake header, `<kind>: <path>:<line>:<column>: <message>`.
fn lake_style_header(line: &str) -> Option<(&'static str, Option<&str>)> {
    let (kind, rest) = leading_kind(line)?;
    let path = rest
        .split_once(": ")
        .and_then(|(location, _)| location_path(location));
    Some((kind, path))
}

/// The kind and located path of a diagnostic header line, if it is one.
fn header(line: &str) -> Option<(&'static str, Option<&str>)> {
    if let Some((kind, path)) = lean_style_header(line) {
        return Some((kind, Some(path)));
    }
    lake_style_header(line)
}

/// Split combined diagnostics into its records and keep the error records.
///
/// A record begins at a line carrying a diagnostic kind and located path, in
/// either the Lake or the direct `lean` order, and owns every line up to the
/// next diagnostic header. A guard-message mismatch's `- info:` and `+ info:`
/// lines therefore stay in the error record they belong to.
fn error_records(diagnostics: &str) -> Vec<ErrorRecord> {
    let mut records: Vec<ErrorRecord> = Vec::new();
    for line in diagnostics.lines() {
        if let Some((kind, path)) = header(line) {
            records.push(ErrorRecord {
                is_error: kind == "error",
                path: path.map(str::to_owned),
                text: String::new(),
            });
        }
        if let Some(record) = records.last_mut() {
            record.text.push_str(line);
            record.text.push('\n');
        }
    }
    records.retain(|record| record.is_error);
    records
}

/// Whether one error record both locates `control`'s source and carries every
/// expected substring.
fn diagnosed(control: &Control, diagnostics: &str) -> bool {
    error_records(diagnostics).iter().any(|record| {
        let located = record
            .path
            .as_deref()
            .is_some_and(|path| Path::new(path).ends_with(control.source));
        located
            && control
                .expects
                .iter()
                .all(|expected| record.text.contains(*expected))
    })
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
