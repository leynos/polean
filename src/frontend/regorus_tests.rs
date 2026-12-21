//! Tests for the pinned frontend seam and its fault classification.
//!
//! The seam is exercised only through [`Pinned`] and [`parse_module_with`], so
//! the tests cannot reach an API outside the four permits of C6. Fault
//! injection replaces the frontend provider so each refusal arm of the closed
//! vocabulary is reached without depending on a source that provokes it.

use super::{
    diagnostic::{Disposition, ReasonCode, Rejection, Stage},
    parse_module,
    parse_module_with,
    regorus::{AstProvider, FrontendFault, Pinned, parse_fault},
    span::{ByteSpan, SpanBasis},
};
use crate::source::PolicySource;

/// The admitted baseline, embedded so the test needs no filesystem access.
const BASELINE: &str = include_str!("../../examples/tenant-write/policy.rego");

/// Ingest a source the tests expect to satisfy the ingestion bounds.
fn ingest(text: &str) -> PolicySource {
    match PolicySource::from_bytes(text.as_bytes().to_vec()) {
        Ok(source) => source,
        Err(error) => panic!("the test source must ingest: {error}"),
    }
}

/// A provider that refuses every source with one injected fault.
struct Faulty {
    /// The fault the provider returns for every source.
    fault: FrontendFault,
}

impl AstProvider for Faulty {
    fn ast_json(&self, _source: &PolicySource) -> Result<String, FrontendFault> { Err(self.fault) }
}

/// Assert a rejection carries the whole source on the whole-source basis.
fn assert_whole_source(rejection: Rejection, source: &PolicySource) {
    assert_eq!(
        rejection.span(),
        ByteSpan::whole(source.as_str()),
        "a frontend refusal has no locus, so it reports the whole source"
    );
    assert_eq!(
        rejection.basis(),
        SpanBasis::WholeSource,
        "a frontend refusal rests on the whole source"
    );
}

#[test]
fn the_baseline_parses_and_decodes() {
    let source = ingest(BASELINE);
    match parse_module(&source) {
        Ok(module) => {
            assert_eq!(module.rules.len(), 3, "a default and two normal rules");
        }
        Err(rejection) => panic!("the baseline must parse and decode: {rejection}"),
    }
}

/// Require `text` to be refused by the parser with `code` over the whole source.
fn assert_parse_refusal(text: &str, code: ReasonCode) {
    let source = ingest(text);
    let Err(rejection) = parse_module(&source) else {
        panic!("the source must be refused with {code:?}");
    };
    assert_eq!(rejection.code(), code, "the parse refusal code");
    assert_eq!(rejection.stage(), Stage::Parse, "the parse stage");
    assert_eq!(
        rejection.disposition(),
        Disposition::InvalidInput,
        "a parse refusal is invalid input"
    );
    assert_whole_source(rejection, &source);
}

#[test]
fn a_syntax_refusal_is_parse_syntax_over_the_whole_source() {
    assert_parse_refusal(
        "package authz\n\nallow if { input.action == }\n",
        ReasonCode::ParseSyntax,
    );
}

#[test]
fn a_number_refusal_is_parse_number_over_the_whole_source() {
    assert_parse_refusal(
        "package authz\n\nimport rego.v1\n\nallow if { input.action == 1e400 }\n",
        ReasonCode::ParseNumber,
    );
}

#[test]
fn a_planted_phrase_in_the_offending_line_does_not_choose_parse_number() {
    let source = ingest(
        "package authz\n\nimport rego.v1\n\ndefault allow := false\n\nallow if { input.action == \
         \"invalid number\" == }\n",
    );
    let Err(rejection) = parse_module(&source) else {
        panic!("the syntax-error source must be refused");
    };
    assert_eq!(
        rejection.code(),
        ReasonCode::ParseSyntax,
        "the source phrases its syntax error with `invalid number`; only the final line may \
         choose the code"
    );
    assert_whole_source(rejection, &source);
}

#[test]
fn parse_fault_reads_only_the_final_line() {
    let planted = "error: syntax error\n --> policy.rego:6:1\n  |\n6 | allow if { input.action == \
                   \"invalid number\" == }\n  |\nerror: unexpected token `==`";
    assert!(
        planted.contains("invalid number"),
        "the planted phrase must appear in the message, as it would from the frontend"
    );
    assert_eq!(
        parse_fault(planted),
        FrontendFault::Syntax,
        "a phrase in a quoted source line must not choose the number refusal"
    );
    assert_eq!(
        parse_fault("error: invalid number"),
        FrontendFault::Number,
        "the short number line is one of the two static number refusals"
    );
    assert_eq!(
        parse_fault("error: invalid number. serde_json cannot parse number: out of range"),
        FrontendFault::Number,
        "the out-of-range number line is the second static number refusal"
    );
    assert_eq!(
        parse_fault(
            "error: invalid number. serde_json cannot parse number: EOF while parsing a value at \
             line 1 column 2"
        ),
        FrontendFault::Syntax,
        "an EOF line carries a column and is not one of the static number refusals"
    );
}

#[test]
fn injected_frontend_faults_map_to_the_closed_codes() {
    let source = ingest(BASELINE);
    let cases = [
        (
            FrontendFault::Syntax,
            ReasonCode::ParseSyntax,
            Stage::Parse,
            Disposition::InvalidInput,
        ),
        (
            FrontendFault::Number,
            ReasonCode::ParseNumber,
            Stage::Parse,
            Disposition::InvalidInput,
        ),
        (
            FrontendFault::Serialize,
            ReasonCode::AstSerialize,
            Stage::Serialize,
            Disposition::ToolError,
        ),
    ];
    for (fault, code, stage, disposition) in cases {
        let Err(rejection) = parse_module_with(&Faulty { fault }, &source) else {
            panic!("an injected {fault:?} fault must refuse the source");
        };
        assert_eq!(
            rejection.code(),
            code,
            "the injected fault maps to its code"
        );
        assert_eq!(rejection.stage(), stage, "the code fixes the stage");
        assert_eq!(
            rejection.disposition(),
            disposition,
            "the stage fixes the disposition"
        );
        assert_whole_source(rejection, &source);
    }
}

#[test]
fn the_pinned_provider_is_the_production_seam() {
    let source = ingest(BASELINE);
    assert!(
        Pinned.ast_json(&source).is_ok(),
        "the pinned provider must parse the baseline"
    );
}
