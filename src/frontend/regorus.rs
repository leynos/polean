//! The pinned Regorus frontend behind a crate-private seam.
//!
//! This is the only module under `src/` that names the `regorus` crate (C8),
//! and the only calls it makes are the four C6 permits: a fresh `Engine::new`,
//! `set_rego_v0(false)`, `add_policy`, and `get_ast_as_json`.
//!
//! No frontend message is echoed (C4). Exactly one read is made of a parse
//! refusal: the rendered error's final line is compared for equality with the
//! static strings recorded in the 2.1.2 `ExecPlan` from the `EP-M0` probe, to
//! choose between [`FrontendFault::Number`] and [`FrontendFault::Syntax`]. The
//! earlier lines quote the offending source, so they are never inspected,
//! parsed, stored, logged, or returned. A final line that matches no recorded
//! static string is a syntax refusal, which is the fail-closed direction.

use regorus::Engine;

use crate::source::PolicySource;

/// The source name the frontend records in its AST and diagnostics.
///
/// It is Polean's own constant, not caller input, so a final line that names
/// it is still a static string.
const POLICY_FILE: &str = "policy.rego";

/// Why the pinned frontend produced no AST JSON.
///
/// The variants are a closed set; a caller maps each one to its reason code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrontendFault {
    /// The pinned frontend refused the source's syntax or a frontend limit.
    Syntax,
    /// The pinned frontend refused a number literal.
    Number,
    /// The pinned frontend parsed the source but could not serialize its AST.
    Serialize,
}

/// The seam that turns a submitted source into the frontend's AST JSON.
///
/// Tests implement this trait to inject a parse, number, or serialization
/// refusal without changing the production frontend.
pub(crate) trait AstProvider {
    /// Parse `source` with the pinned frontend and serialize its AST.
    ///
    /// # Errors
    ///
    /// Returns the closed classification of a frontend refusal.
    fn ast_json(&self, source: &PolicySource) -> Result<String, FrontendFault>;
}

/// The pinned Regorus 0.13.0 frontend, configured as C6 requires.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pinned;

impl AstProvider for Pinned {
    fn ast_json(&self, source: &PolicySource) -> Result<String, FrontendFault> {
        let mut engine = Engine::new();
        engine.set_rego_v0(false);
        engine
            .add_policy(POLICY_FILE.to_owned(), source.as_str().to_owned())
            .map_err(|error| parse_fault(&error.to_string()))?;
        engine
            .get_ast_as_json()
            .map_err(|_| FrontendFault::Serialize)
    }
}

/// Classify a frontend parse refusal by its final line alone.
///
/// The message is rendered by the frontend; only the substring after its last
/// line feed is inspected, and only by equality against the static strings
/// `EP-M0` recorded. Everything before that line quotes the source and is
/// discarded unseen.
pub(super) fn parse_fault(message: &str) -> FrontendFault {
    let final_line = message.rsplit('\n').next().unwrap_or_default();
    if NUMBER_REFUSALS.contains(&final_line) {
        FrontendFault::Number
    } else {
        FrontendFault::Syntax
    }
}

/// The final lines the pinned frontend emits for a number refusal.
///
/// Recorded from the `EP-M0` probe (see the 2.1.2 `ExecPlan`, `Artefacts and
/// notes`); compared by equality so no source text can steer the choice.
const NUMBER_REFUSALS: [&str; 2] = [
    "error: invalid number",
    "error: invalid number. serde_json cannot parse number: out of range",
];
