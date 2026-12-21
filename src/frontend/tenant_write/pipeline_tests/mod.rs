//! Fault-injection tests for the admission pipeline (`INV-fail-closed`,
//! `INV-lying-frontend`).
//!
//! Every `Err` arm of the pipeline is exercised through [`super::admit_with`]
//! with a test [`AstProvider`], so a parse, number, serialization, decoder,
//! walk, or recognizer refusal is reached without depending on a real source
//! that provokes it. The same harness admits the baseline when nothing is
//! injected.

use serde_json::Value as Json;

use super::{RecognizerInput, admit, admit_with, finish_admission, render, source_map};
use crate::{
    frontend::{
        diagnostic::{Disposition, ReasonCode, Rejection, Stage},
        regorus::{FrontendFault, Pinned},
        span::SpanBasis,
        tenant_write::Admitted,
    },
    ir::Policy,
    source::PolicySource,
};

mod support;
mod walk;

use support::{BASELINE, Refusing, at, baseline_source, expect_code, ingest, mutated, rename_tag};

#[test]
fn the_harness_admits_the_baseline_with_no_fault() {
    let admitted = match admit_with(&Pinned, &baseline_source()) {
        Ok(admitted) => admitted,
        Err(rejection) => panic!("the baseline must be admitted: {rejection}"),
    };
    assert_eq!(
        admitted.policy().rules().len(),
        2,
        "the baseline is two rules"
    );
}

#[test]
fn frontend_faults_map_to_their_stage_and_code() {
    let cases = [
        (FrontendFault::Syntax, ReasonCode::ParseSyntax),
        (FrontendFault::Number, ReasonCode::ParseNumber),
        (FrontendFault::Serialize, ReasonCode::AstSerialize),
    ];
    for (fault, code) in cases {
        let provider = Refusing { fault };
        match admit_with(&provider, &baseline_source()) {
            Ok(admitted) => panic!("an injected {fault:?} must reject, admitted {admitted:?}"),
            Err(rejection) => {
                assert_eq!(rejection.code(), code, "the frontend fault's code");
                assert_eq!(
                    rejection.stage(),
                    code.stage(),
                    "the stage follows the code"
                );
                assert_eq!(
                    rejection.disposition(),
                    support::disposition(code.stage()),
                    "the disposition follows the stage"
                );
                assert_eq!(
                    rejection.basis(),
                    SpanBasis::WholeSource,
                    "a frontend refusal has no locus"
                );
                let span = rejection.span();
                assert_eq!(span.start(), 0, "the span starts at byte zero");
                assert_eq!(
                    usize::try_from(span.end()).ok(),
                    Some(BASELINE.len()),
                    "the span covers the whole source"
                );
            }
        }
    }
}

#[test]
fn module_shape_faults_reject_at_the_decode_stage() {
    let unknown_tag = mutated(|root| {
        rename_tag(at(root, "/0/ast/rules/0"), "Default", "Mutant");
    });
    expect_code(
        unknown_tag,
        ReasonCode::AstUnknownTag,
        SpanBasis::WholeSource,
    );

    let unknown_key = mutated(|root| {
        at(root, "/0/ast")
            .as_object_mut()
            .expect("the module is an object")
            .insert("surprise".to_owned(), Json::Null);
    });
    expect_code(
        unknown_key,
        ReasonCode::AstUnknownKey,
        SpanBasis::WholeSource,
    );

    let missing_key = mutated(|root| {
        at(root, "/0/ast")
            .as_object_mut()
            .expect("the module is an object")
            .remove("rego_v1");
    });
    expect_code(
        missing_key,
        ReasonCode::AstMissingKey,
        SpanBasis::WholeSource,
    );

    let wrong_type = mutated(|root| {
        *at(root, "/0/ast/rego_v1") = Json::from("yes");
    });
    expect_code(wrong_type, ReasonCode::AstType, SpanBasis::WholeSource);

    let wrong_version = mutated(|root| {
        *at(root, "/0/version") = Json::from(2);
    });
    expect_code(wrong_version, ReasonCode::AstType, SpanBasis::WholeSource);
}

#[test]
fn envelope_and_span_faults_reject_at_the_decode_stage() {
    let wrong_arity = mutated(|root| {
        *at(root, "/0/ast/imports/0/refr/RefDot/field") = Json::Array(vec![]);
    });
    expect_code(wrong_arity, ReasonCode::AstArity, SpanBasis::Frontend);

    let bad_span = mutated(|root| {
        *at(root, "/0/ast/package/span/end") = Json::from(u32::MAX);
    });
    expect_code(bad_span, ReasonCode::AstSpan, SpanBasis::WholeSource);

    let two_modules = mutated(|root| {
        let entries = root.as_array_mut().expect("the root is an array");
        let first = entries.first().cloned().expect("one entry");
        entries.push(first);
    });
    expect_code(
        two_modules,
        ReasonCode::AstModuleCount,
        SpanBasis::WholeSource,
    );

    let source_mismatch = mutated(|root| {
        *at(root, "/0/source/contents") = Json::from("package authz");
    });
    expect_code(
        source_mismatch,
        ReasonCode::AstSourceMismatch,
        SpanBasis::WholeSource,
    );

    expect_code(
        "{".to_owned(),
        ReasonCode::AstSerialize,
        SpanBasis::WholeSource,
    );
}

#[test]
fn a_pinned_parse_refusal_is_invalid_input() {
    let source = ingest("package authz\n\nallow if { input.action == }\n");
    match admit(&source) {
        Ok(admitted) => panic!("the syntax error must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(rejection.code(), ReasonCode::ParseSyntax);
            assert_eq!(rejection.stage(), Stage::Parse);
            assert_eq!(rejection.disposition(), Disposition::InvalidInput);
            assert_eq!(rejection.basis(), SpanBasis::WholeSource);
        }
    }
}

/// The baseline policy, obtained through production admission.
fn baseline_policy() -> Policy {
    match admit(&baseline_source()) {
        Ok(admitted) => admitted.into_parts().0,
        Err(rejection) => panic!("the baseline must be admitted: {rejection}"),
    }
}

/// Require the pipeline's internal-inconsistency rejection.
fn assert_internal(result: Result<Admitted, Rejection>) {
    match result {
        Ok(admitted) => panic!("the defect must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(
                rejection.code(),
                ReasonCode::InternalInconsistency,
                "the rejection code"
            );
            assert_eq!(rejection.stage(), Stage::Internal, "the stage");
            assert_eq!(
                rejection.disposition(),
                Disposition::ToolError,
                "the disposition is a tool error"
            );
            assert_eq!(rejection.basis(), SpanBasis::WholeSource, "the basis");
            assert_eq!(rejection.span().start(), 0, "the span starts at zero");
            assert_eq!(
                usize::try_from(rejection.span().end()).ok(),
                Some(BASELINE.len()),
                "the span covers the whole source"
            );
        }
    }
}

#[test]
fn wrapper_and_span_defects_are_internal_inconsistencies() {
    let source = baseline_source();
    let policy = baseline_policy();
    let layout = render::canonical_layout(&policy);
    let bytes = layout.tokens.bytes();
    let flags = layout.tokens.needs_newline().to_vec();

    let malformed_token: [&[u8]; 1] = [b"a#b"];
    assert_internal(finish_admission(
        &source,
        policy.clone(),
        RecognizerInput {
            tokens: &malformed_token,
            needs_newline: &[false],
            groups: &[],
        },
    ));
    assert_internal(finish_admission(
        &source,
        policy.clone(),
        RecognizerInput {
            tokens: &bytes,
            needs_newline: &[],
            groups: &layout.groups,
        },
    ));

    let mut reversed_groups = layout.groups.clone();
    if let Some(group) = reversed_groups.first_mut() {
        group.first = 1;
        group.last = 0;
    }
    assert_internal(finish_admission(
        &source,
        policy.clone(),
        RecognizerInput {
            tokens: &bytes,
            needs_newline: &flags,
            groups: &reversed_groups,
        },
    ));

    let short_groups: Vec<_> = layout.groups.first().copied().into_iter().collect();
    assert_internal(finish_admission(
        &source,
        policy.clone(),
        RecognizerInput {
            tokens: &bytes,
            needs_newline: &flags,
            groups: &short_groups,
        },
    ));

    let expected = 3 + policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().len() + 1)
        .sum::<usize>();
    assert_span_narrowing_is_internal(&source, &policy, expected);
}

/// Require a span pair that does not narrow to a `ByteSpan` to be reported as
/// an internal inconsistency.
fn assert_span_narrowing_is_internal(source: &PolicySource, policy: &Policy, expected: usize) {
    let mut pairs = vec![(0_usize, 0_usize); expected];
    if let Some(first) = pairs.first_mut() {
        *first = (0, usize::MAX);
    }
    assert!(
        source_map::build(source.as_str(), policy, &pairs).is_none(),
        "a span that does not narrow to a ByteSpan must not build a source map"
    );
    let rejection = super::internal_rejection(source);
    assert_eq!(
        rejection.code(),
        ReasonCode::InternalInconsistency,
        "the narrowing failure maps to internal.inconsistency"
    );
    assert_eq!(rejection.stage(), Stage::Internal, "the internal stage");
    assert_eq!(
        rejection.basis(),
        SpanBasis::WholeSource,
        "the whole source"
    );
}

#[test]
fn admitted_returns_its_policy_and_source_map() {
    let admitted = match admit(&baseline_source()) {
        Ok(admitted) => admitted,
        Err(rejection) => panic!("the baseline must be admitted: {rejection}"),
    };
    assert_eq!(
        admitted.source_map().rules().len(),
        admitted.policy().rules().len(),
        "the accessor agrees with the policy"
    );
    let (policy, map) = admitted.into_parts();
    assert_eq!(
        map.rules().len(),
        policy.rules().len(),
        "into_parts returns the same map"
    );
}
