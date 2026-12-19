//! The closed diagnostic vocabulary: wire names, dispositions, and display.

use std::collections::BTreeSet;

use super::{
    diagnostic::{Disposition, ReasonCode, Rejection, Stage},
    span::{ByteSpan, SpanBasis},
};

/// Render the whole table: wire name, stage, disposition, and message.
fn render_reason_code_table() -> String {
    ReasonCode::ALL
        .into_iter()
        .map(|code| {
            format!(
                "{:<24} {:<10} {:?} {}",
                code.as_wire(),
                code.stage().as_wire(),
                code.stage().disposition(),
                code.message()
            )
        })
        .collect::<Vec<String>>()
        .join("\n")
}

#[test]
fn reason_code_table() {
    insta::with_settings!(
        {prepend_module_to_snapshot => false, snapshot_path => "snapshots"},
        {
            insta::assert_snapshot!("reason_code_table", render_reason_code_table());
        }
    );
}

#[test]
fn every_reason_code_round_trips_through_its_wire_name() {
    for code in ReasonCode::ALL {
        assert_eq!(
            ReasonCode::from_wire(code.as_wire()),
            Some(code),
            "the wire name of {} must name it back",
            code.as_wire()
        );
    }
    assert_eq!(
        ReasonCode::ALL.len(),
        29,
        "the closed set holds the 28 carried codes and the internal code"
    );
}

#[test]
fn every_stage_round_trips_through_its_wire_name() {
    for stage in Stage::ALL {
        assert_eq!(
            Stage::from_wire(stage.as_wire()),
            Some(stage),
            "the wire name of {} must name it back",
            stage.as_wire()
        );
    }
    assert_eq!(Stage::ALL.len(), 6, "the closed set holds six stages");
}

#[test]
fn an_unknown_wire_name_is_refused() {
    assert!(
        ReasonCode::from_wire("profile.not_a_code").is_none(),
        "an unknown reason code is refused"
    );
    assert!(
        Stage::from_wire("nowhere").is_none(),
        "an unknown stage is refused"
    );
}

#[test]
fn wire_names_are_unique() {
    let codes: BTreeSet<&str> = ReasonCode::ALL
        .into_iter()
        .map(ReasonCode::as_wire)
        .collect();
    let stages: BTreeSet<&str> = Stage::ALL.into_iter().map(Stage::as_wire).collect();

    assert_eq!(codes.len(), 29, "no two reason codes share a wire name");
    assert_eq!(stages.len(), 6, "no two stages share a wire name");
}

#[test]
fn disposition_is_a_function_of_stage_alone() {
    for stage in Stage::ALL {
        for code in ReasonCode::ALL
            .into_iter()
            .filter(|code| code.stage() == stage)
        {
            assert_eq!(
                code.stage().disposition(),
                stage.disposition(),
                "every code of {} takes the stage's disposition",
                stage.as_wire()
            );
        }
    }
    assert_eq!(
        Stage::Parse.disposition(),
        Disposition::InvalidInput,
        "a frontend parse refusal is invalid input"
    );
    assert_eq!(
        Stage::Profile.disposition(),
        Disposition::Unsupported,
        "a profile refusal is unsupported"
    );
    assert_eq!(
        Stage::Recognizer.disposition(),
        Disposition::Unsupported,
        "a recognizer refusal is unsupported"
    );
    assert_eq!(
        Stage::Serialize.disposition(),
        Disposition::ToolError,
        "a serialization failure is a tool error"
    );
    assert_eq!(
        Stage::Decode.disposition(),
        Disposition::ToolError,
        "a decode fault is a tool error"
    );
    assert_eq!(
        Stage::Internal.disposition(),
        Disposition::ToolError,
        "an internal failure is a tool error"
    );
}

#[test]
fn every_stage_reports_at_least_one_code() {
    let used: BTreeSet<Stage> = ReasonCode::ALL.into_iter().map(ReasonCode::stage).collect();

    for stage in Stage::ALL {
        assert!(
            used.contains(&stage),
            "stage {} has a code",
            stage.as_wire()
        );
    }
}

/// A rejection with the given code, span, and basis.
fn rejection(code: ReasonCode, span: ByteSpan, basis: SpanBasis) -> Rejection {
    Rejection::new(code, span, basis)
}

#[test]
fn rejection_accessors_report_their_fields() {
    let span = ByteSpan::checked("package authz\n", 0, 7).expect("the range is valid");
    let value = rejection(ReasonCode::AtomUnknown, span, SpanBasis::Frontend);

    assert_eq!(value.code(), ReasonCode::AtomUnknown, "the code is kept");
    assert_eq!(value.stage(), Stage::Profile, "the stage follows the code");
    assert_eq!(
        value.disposition(),
        Disposition::Unsupported,
        "the disposition follows the stage"
    );
    assert_eq!(value.span(), span, "the span is kept");
    assert_eq!(value.basis(), SpanBasis::Frontend, "the basis is kept");
}

#[test]
fn equal_rejections_display_identically() {
    let span = ByteSpan::checked("x", 0, 1).expect("the range is valid");
    let first = rejection(ReasonCode::AtomUnknown, span, SpanBasis::Frontend);
    let second = rejection(ReasonCode::AtomUnknown, span, SpanBasis::Frontend);

    assert_eq!(
        first.to_string(),
        second.to_string(),
        "the display output is a function of code, span, and basis alone"
    );
}

/// Require `T` to be `Copy`, which a type owning a `String` cannot be.
fn assert_copy<T: Copy>() {}

#[test]
fn a_rejection_is_copy_and_holds_no_text() {
    assert_copy::<Rejection>();
    let span = ByteSpan::checked("x", 0, 1).expect("the range is valid");
    let value = rejection(ReasonCode::ParseSyntax, span, SpanBasis::WholeSource);
    let copied = value;
    assert_eq!(copied, value, "a copied rejection equals the original");
}

#[test]
fn display_names_code_span_basis_and_static_message() {
    let span = ByteSpan::checked("x", 0, 1).expect("the range is valid");
    let value = rejection(ReasonCode::AtomUnknown, span, SpanBasis::Frontend);

    assert_eq!(
        value.to_string(),
        "atom.unknown at bytes 0..1 (frontend): a comparison matches no atom of the profile",
        "display prints the wire code, byte range, basis, and static message"
    );
}

#[test]
fn a_whole_source_rejection_names_its_basis() {
    let span = ByteSpan::checked("ab", 0, 2).expect("the range is valid");
    let value = rejection(ReasonCode::ParseSyntax, span, SpanBasis::WholeSource);

    assert_eq!(
        value.to_string(),
        "parse.syntax at bytes 0..2 (whole source): the pinned frontend refused to parse the \
         source",
        "the whole-source basis is named"
    );
}

#[test]
fn display_echoes_no_source_text() {
    let attacker = "attacker-planted-phrase";
    let span = ByteSpan::checked(attacker, 0, 8).expect("the range is valid");
    let value = rejection(ReasonCode::AtomUnknown, span, SpanBasis::Frontend);

    assert!(
        !value.to_string().contains("attacker-planted"),
        "a rejection's display must not echo source text, got {value}"
    );
}
