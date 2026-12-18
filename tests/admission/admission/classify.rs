//! Classification of one source through the production frontend and the walk.
//!
//! The production pipeline ingests the source first, then parses and decodes it
//! with `polean::frontend`. The corpus harness keeps one deliberate exception:
//! a source refused only for a NUL byte is classified through the prefix the
//! pinned frontend reads, so the recognizer's raw-byte refusal stays comparable
//! with the manifest entry (D18).

use polean::{
    frontend::{self, ast, diagnostic::Rejection as FrontendRejection},
    source::{PolicySource, SourceError},
};

use super::{Classification, Decision, Frontend, Rejection, walk};
use crate::{
    corpus::{Profile, ReasonCode, Stage},
    recognizer,
};

/// Classify one source with the pinned frontend and admission.
///
/// # Panics
///
/// Panics when the source is neither ingestible nor refused only for a NUL
/// byte, which the corpus and property generators never produce.
#[must_use]
pub fn classify(profile: &Profile, source: &str) -> Classification {
    match PolicySource::from_bytes(source.as_bytes().to_vec()) {
        Ok(policy_source) => classify_ingested(profile, source, &policy_source),
        Err(SourceError::Nul { offset }) => classify_nul(profile, source, offset),
        Err(error) => panic!("the harness expects an ingestible source: {error}"),
    }
}

/// Classify a source that passed ingestion, running the production frontend.
fn classify_ingested(
    profile: &Profile,
    source: &str,
    policy_source: &PolicySource,
) -> Classification {
    match frontend::parse_module(policy_source) {
        Ok(module) => {
            let (decision, recognizer) = decide_module(profile, source, &module);
            Classification {
                frontend: Frontend::Parsed,
                decision: Some(decision),
                recognizer,
            }
        }
        Err(rejection) => classify_rejection(rejection),
    }
}

/// Classify a rejection the production frontend returned.
fn classify_rejection(rejection: FrontendRejection) -> Classification {
    match rejection.stage() {
        Stage::Parse => Classification {
            frontend: Frontend::Rejected {
                code: rejection.code(),
                message: rejection.to_string(),
            },
            decision: None,
            recognizer: None,
        },
        Stage::Serialize => Classification {
            frontend: Frontend::SerializeFailed {
                message: rejection.to_string(),
            },
            decision: None,
            recognizer: None,
        },
        Stage::Decode | Stage::Profile | Stage::Recognizer | Stage::Internal => Classification {
            frontend: Frontend::Parsed,
            decision: Some(Decision::Rejected(Rejection::from_production(rejection))),
            recognizer: None,
        },
    }
}

/// Classify a source ingestion refused for its NUL byte.
///
/// The production frontend never sees the source. The harness still classifies
/// the prefix before the NUL, which is what the pinned frontend reads, so the
/// walk and recognizer trace stays comparable with the manifest entry.
fn classify_nul(profile: &Profile, source: &str, offset: usize) -> Classification {
    let (decision, recognizer) = source.get(..offset).map_or_else(
        || {
            (
                Decision::Rejected(recognizer::rejection(source, offset)),
                None,
            )
        },
        |prefix| classify_prefix(profile, source, prefix, offset),
    );
    Classification {
        frontend: Frontend::NotIngested { offset },
        decision: Some(decision),
        recognizer,
    }
}

/// Classify the prefix before a refused NUL byte.
fn classify_prefix(
    profile: &Profile,
    source: &str,
    prefix: &str,
    offset: usize,
) -> (Decision, Option<Result<Vec<usize>, usize>>) {
    let Ok(prefix_source) = PolicySource::from_bytes(prefix.as_bytes().to_vec()) else {
        return (
            Decision::Rejected(recognizer::rejection(source, offset)),
            None,
        );
    };
    match frontend::parse_module(&prefix_source) {
        Ok(module) => decide_module(profile, source, &module),
        Err(rejection) => (
            Decision::Rejected(Rejection::from_production(rejection)),
            None,
        ),
    }
}

/// Admit one source from its AST JSON.
///
/// # Panics
///
/// Panics when the source is not ingestible and was not refused only for a
/// NUL byte.
#[must_use]
pub fn admit(profile: &Profile, source: &str, ast_json: &str) -> Decision {
    match PolicySource::from_bytes(source.as_bytes().to_vec()) {
        Ok(policy_source) => match ast::decode(&policy_source, ast_json) {
            Ok(module) => decide_module(profile, source, &module).0,
            Err(fault) => Decision::Rejected(Rejection::from_fault(&fault)),
        },
        Err(SourceError::Nul { offset }) => {
            Decision::Rejected(recognizer::rejection(source, offset))
        }
        Err(error) => panic!("the harness admits only ingestible sources: {error}"),
    }
}

/// Run admission on a decoded module, recording what the recognizer did.
///
/// The recognizer runs only on a module the walk admitted, so its trace is
/// absent exactly when the module never reached it.
fn decide_module(
    profile: &Profile,
    source: &str,
    module: &ast::Module,
) -> (Decision, Option<Result<Vec<usize>, usize>>) {
    let ir = match walk::map(profile, module) {
        Ok(ir) => ir,
        Err(rejection) => return (Decision::Rejected(rejection), None),
    };
    match recognizer::check(profile, source, &ir) {
        Ok(offsets) => (Decision::Admitted(ir), Some(Ok(offsets))),
        Err(recognizer::Refusal::Offset(offset)) => {
            let rejection = recognizer::rejection(source, offset);
            (Decision::Rejected(rejection), Some(Err(offset)))
        }
        // The walk rejects an unregistered atom before the recognizer runs, so
        // this branch is a defect in the walk. Reporting it as the profile
        // rejection the source would deserve keeps admission failing closed.
        Err(recognizer::Refusal::Harness(detail)) => (
            Decision::Rejected(Rejection::profile(ReasonCode::AtomUnknown, None, detail)),
            None,
        ),
    }
}
