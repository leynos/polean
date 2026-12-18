//! Admission for `polean.tenant-write.v0`.
//!
//! Admission is a conjunction of three checks. The closed decoder turns the
//! frontend's AST JSON into a Polean-owned tree, the profile walk decides
//! whether that tree is the profile's module, and the canonical-token
//! recognizer decides whether the source is written as that module. Only the
//! last can see what the AST discards.
//!
//! Two outcomes are distinguished from a harness failure. [`Decision`] is what
//! admission decided about a source; [`Classification`] also records what the
//! frontend itself did and what the recognizer did, so a caller can tell
//! "Regorus refused this" from "the walk refused this" from "the recognizer
//! refused this". A contract or fixture that cannot be read is neither: those
//! surface as `Err(String)` from the corpus module.

use polean::frontend::{ast, diagnostic::Rejection as FrontendRejection};

use crate::corpus::{Expected, ReasonCode, Stage};

mod classify;
mod walk;

pub use classify::{admit, classify};

/// A source range, as a rejection reports it.
pub type ByteSpan = (usize, usize);

/// Why admission rejected a source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rejection {
    /// The stage that rejected the source.
    pub stage: Stage,
    /// The reason code that stage reported.
    pub code: ReasonCode,
    /// The source range the rejection points at, when one was available.
    pub span: Option<ByteSpan>,
    /// A reviewable description of the first failed check.
    pub detail: String,
}

impl Rejection {
    /// Build a rejection.
    #[must_use]
    pub fn new(
        stage: Stage,
        code: ReasonCode,
        span: Option<ByteSpan>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            stage,
            code,
            span,
            detail: detail.into(),
        }
    }

    /// Build a profile-stage rejection.
    #[must_use]
    pub(super) fn profile(
        code: ReasonCode,
        span: Option<ByteSpan>,
        detail: impl Into<String>,
    ) -> Self {
        Self::new(Stage::Profile, code, span, detail)
    }

    /// Build a decode-stage rejection from a decoder fault.
    #[must_use]
    pub fn from_fault(fault: &ast::Fault) -> Self {
        let span = fault.span();
        Self::new(
            fault.code().stage(),
            fault.code(),
            Some(span_range(span)),
            fault.code().message(),
        )
    }

    /// Build a rejection from a rejection the production frontend returned.
    #[must_use]
    pub fn from_production(rejection: FrontendRejection) -> Self {
        let span = rejection.span();
        Self::new(
            rejection.stage(),
            rejection.code(),
            Some(span_range(span)),
            rejection.code().message(),
        )
    }

    /// Render the rejection for a snapshot or a failure message.
    #[must_use]
    pub fn describe(&self) -> String {
        let span = self
            .span
            .map_or_else(String::new, |(start, end)| format!(" [{start}, {end})"));
        format!(
            "{} {}{span}: {}",
            self.stage.as_wire(),
            self.code.as_wire(),
            self.detail
        )
    }
}

/// What admission decided about a source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    /// The module is the profile's module, with one atom name per literal.
    Admitted(Vec<Vec<String>>),
    /// The module is not the profile's module, or was not decodable.
    Rejected(Rejection),
}

/// What the pinned frontend did with one source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Frontend {
    /// The frontend parsed the source and serialized its AST.
    Parsed,
    /// Ingestion refused the source before the frontend ran.
    ///
    /// Only a NUL byte reaches this arm in the corpus: the production
    /// [`polean::source::PolicySource`] refuses it, while the harness still
    /// classifies the prefix the pinned frontend would read so the manifest
    /// stays comparable.
    NotIngested {
        /// The byte offset of the refused NUL.
        offset: usize,
    },
    /// The frontend refused the source's syntax.
    Rejected {
        /// The reason code the refusal maps to.
        code: ReasonCode,
        /// The frontend's own diagnostic.
        message: String,
    },
    /// The frontend parsed the source but could not serialize its AST.
    SerializeFailed {
        /// The frontend's own diagnostic.
        message: String,
    },
}

/// The full classification of one source: the frontend, then admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Classification {
    /// What the frontend did.
    pub frontend: Frontend,
    /// What admission decided, when the frontend produced AST JSON.
    pub decision: Option<Decision>,
    /// What the recognizer did, when the walk admitted the module.
    ///
    /// `Some(Ok)` gives every canonical token's start offset; `Some(Err)` gives
    /// the offset at which recognition stopped. `None` means the recognizer did
    /// not run, because the module never reached it.
    pub recognizer: Option<Result<Vec<usize>, usize>>,
}

/// A validated production span as the harness's tuple form.
fn span_range(span: polean::frontend::span::ByteSpan) -> ByteSpan {
    (
        usize::try_from(span.start()).unwrap_or(usize::MAX),
        usize::try_from(span.end()).unwrap_or(usize::MAX),
    )
}

/// How one classification compares with its manifest entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Comparison {
    /// The classification is exactly what the manifest states.
    Match,
    /// The classification is something else; the string describes the
    /// disagreement.
    Mismatch(String),
}

/// Compare one classification with the outcome the manifest states.
#[must_use]
pub fn compare(expected: &Expected, classification: &Classification) -> Comparison {
    match (expected, &classification.frontend) {
        (Expected::Rejected { stage, code }, Frontend::Rejected { code: actual, .. })
            if *stage == Stage::Parse =>
        {
            matched(*code == *actual, || {
                format!(
                    "expected parse/{} but the frontend reported {}",
                    code.as_wire(),
                    actual.as_wire()
                )
            })
        }
        (Expected::Rejected { stage, code }, Frontend::SerializeFailed { .. })
            if *stage == Stage::Serialize =>
        {
            matched(*code == ReasonCode::AstSerialize, || {
                "expected serialize/ast.serialize".to_owned()
            })
        }
        (declared, Frontend::Rejected { code, .. }) => Comparison::Mismatch(format!(
            "expected {declared:?} but the frontend rejected the source with {}",
            code.as_wire()
        )),
        (declared, Frontend::SerializeFailed { message }) => Comparison::Mismatch(format!(
            "expected {declared:?} but the frontend could not serialize its AST: {message}"
        )),
        (declared, Frontend::Parsed | Frontend::NotIngested { .. }) => {
            compare_decision(declared, classification)
        }
    }
}

/// Compare the walk's decision with the manifest entry.
fn compare_decision(expected: &Expected, classification: &Classification) -> Comparison {
    match (expected, &classification.decision) {
        (_, None) => Comparison::Mismatch(
            "the frontend parsed the source but no decision was recorded".to_owned(),
        ),
        (Expected::Admitted { rules, .. }, Some(Decision::Admitted(actual))) => {
            compare_admitted(rules, actual)
        }
        (Expected::Admitted { .. }, Some(Decision::Rejected(rejection))) => {
            Comparison::Mismatch(format!(
                "expected admission but the walk rejected: {}",
                rejection.describe()
            ))
        }
        (Expected::Rejected { stage, code }, Some(Decision::Rejected(rejection))) => {
            compare_rejection(*stage, *code, rejection)
        }
        (Expected::Rejected { stage, code }, Some(Decision::Admitted(ir))) => {
            Comparison::Mismatch(format!(
                "expected {}/{} but admission admitted {ir:?}",
                stage.as_wire(),
                code.as_wire()
            ))
        }
    }
}

/// Compare an admitted decision with the entry's pre-loaded IR rules.
///
/// The rules arrive already parsed from [`crate::corpus::entries`], so this
/// comparison performs no I/O and cannot turn a fixture fault into a
/// mismatch.
fn compare_admitted(want: &[Vec<String>], actual: &[Vec<String>]) -> Comparison {
    if want == actual {
        Comparison::Match
    } else {
        Comparison::Mismatch(format!(
            "expected IR {want:?} but the walk admitted {actual:?}"
        ))
    }
}

/// Compare a rejected decision with the entry's declared stage and code.
fn compare_rejection(stage: Stage, code: ReasonCode, rejection: &Rejection) -> Comparison {
    if rejection.stage == stage && rejection.code == code {
        Comparison::Match
    } else {
        Comparison::Mismatch(format!(
            "expected {}/{} but admission reported {}",
            stage.as_wire(),
            code.as_wire(),
            rejection.describe()
        ))
    }
}

/// Turn a boolean comparison into a [`Comparison`], naming the fault if false.
fn matched<F>(ok: bool, fault: F) -> Comparison
where
    F: FnOnce() -> String,
{
    if ok {
        Comparison::Match
    } else {
        Comparison::Mismatch(fault())
    }
}

#[cfg(test)]
mod tests;
