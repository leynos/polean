//! Walk, lying-frontend, and recognizer refusal tests for the pipeline.

use serde_json::{Value as Json, json};

use super::support::{BASELINE, Fixed, at, baseline_ast, expect_code, ingest, mutated, rename_tag};
use crate::frontend::{
    diagnostic::{Disposition, ReasonCode, Stage},
    span::{ByteSpan, SpanBasis},
    tenant_write::admit_with,
};

#[test]
fn module_level_walk_rejections_surface_from_the_pipeline() {
    let package = mutated(|root| {
        *at(root, "/0/ast/package/refr/Var/value") = Json::from("other");
    });
    expect_code(package, ReasonCode::PackageShape, SpanBasis::Frontend);

    let import = mutated(|root| {
        *at(root, "/0/ast/imports/0/refr/RefDot/field/1") = Json::from("v0");
    });
    expect_code(import, ReasonCode::ImportShape, SpanBasis::Frontend);

    let absent_import = mutated(|root| {
        *at(root, "/0/ast/imports") = Json::Array(vec![]);
    });
    expect_code(
        absent_import,
        ReasonCode::ImportShape,
        SpanBasis::WholeSource,
    );

    let target = mutated(|root| {
        at(root, "/0/ast")
            .as_object_mut()
            .expect("the module is an object")
            .insert("target".to_owned(), Json::from("rego"));
    });
    expect_code(target, ReasonCode::ModuleTarget, SpanBasis::WholeSource);

    let default = mutated(|root| {
        *at(root, "/0/ast/rules/0/Default/op") = Json::from("Eq");
    });
    expect_code(default, ReasonCode::DefaultShape, SpanBasis::Frontend);

    let order = mutated(|root| {
        let rules = at(root, "/0/ast/rules")
            .as_array_mut()
            .expect("the rules are an array");
        rules.swap(0, 1);
    });
    expect_code(order, ReasonCode::OrderShape, SpanBasis::Frontend);
}

#[test]
fn rule_shape_walk_rejections_surface_from_the_pipeline() {
    let head = mutated(|root| {
        *at(root, "/0/ast/rules/1/Spec/head/Compr/refr/Var/value") = Json::from("other");
    });
    expect_code(head, ReasonCode::RuleHead, SpanBasis::Frontend);

    let extra_body = mutated(|root| {
        *at(root, "/0/ast/rules/1/Spec/bodies/0/is_else") = Json::from(true);
    });
    expect_code(extra_body, ReasonCode::RuleBody, SpanBasis::Frontend);

    let empty_body = mutated(|root| {
        *at(root, "/0/ast/rules/1/Spec/bodies/0/query/stmts") = Json::Array(vec![]);
    });
    expect_code(empty_body, ReasonCode::RuleBody, SpanBasis::Frontend);
}

#[test]
fn statement_walk_rejections_surface_from_the_pipeline() {
    let literal_kind = mutated(|root| {
        rename_tag(
            at(root, "/0/ast/rules/1/Spec/bodies/0/query/stmts/0/literal"),
            "Expr",
            "NotExpr",
        );
    });
    expect_code(literal_kind, ReasonCode::LiteralKind, SpanBasis::Frontend);

    let with_modifier = mutated(|root| {
        let span = at(root, "/0/ast/rules/1/Spec/bodies/0/query/stmts/0/span").clone();
        let refr = at(root, "/0/ast/package/refr").clone();
        let modifier = json!({
            "span": span,
            "refr": refr.clone(),
            "as": refr,
        });
        at(root, "/0/ast/rules/1/Spec/bodies/0/query/stmts/0")
            .as_object_mut()
            .expect("the statement is an object")
            .insert("with_mods".to_owned(), Json::Array(vec![modifier]));
    });
    expect_code(with_modifier, ReasonCode::WithModifier, SpanBasis::Frontend);

    let expr_kind = mutated(|root| {
        let refr = at(root, "/0/ast/package/refr").clone();
        *at(
            root,
            "/0/ast/rules/1/Spec/bodies/0/query/stmts/0/literal/Expr/expr",
        ) = refr;
    });
    expect_code(expr_kind, ReasonCode::ExprKind, SpanBasis::Frontend);

    let operator_kind = mutated(|root| {
        *at(
            root,
            "/0/ast/rules/1/Spec/bodies/0/query/stmts/0/literal/Expr/expr/BoolExpr/op",
        ) = Json::from("Ne");
    });
    expect_code(operator_kind, ReasonCode::OperatorKind, SpanBasis::Frontend);

    let atom_unknown = mutated(|root| {
        *at(
            root,
            "/0/ast/rules/1/Spec/bodies/0/query/stmts/1/literal/Expr/expr/BoolExpr/rhs/String/\
             value",
        ) = Json::from("read");
    });
    expect_code(atom_unknown, ReasonCode::AtomUnknown, SpanBasis::Frontend);
}

#[test]
fn limit_walk_rejections_surface_from_the_pipeline() {
    let body_limit = mutated(|root| {
        let stmt = at(root, "/0/ast/rules/1/Spec/bodies/0/query/stmts/0").clone();
        *at(root, "/0/ast/rules/1/Spec/bodies/0/query/stmts") = Json::Array(vec![stmt; 17]);
    });
    expect_code(body_limit, ReasonCode::BodyLimit, SpanBasis::Frontend);

    let rule_limit = mutated(|root| {
        let default = at(root, "/0/ast/rules/0").clone();
        let spec = at(root, "/0/ast/rules/1").clone();
        let mut rules = vec![default];
        rules.extend(std::iter::repeat_n(spec, 17));
        *at(root, "/0/ast/rules") = Json::Array(rules);
    });
    expect_code(rule_limit, ReasonCode::RuleLimit, SpanBasis::Frontend);
}

#[test]
fn a_lying_frontend_is_refused() {
    let changed = BASELINE.replacen("\"admin\"", "\"owner\"", 1);
    let source = ingest(&changed);
    let provider = Fixed {
        json: baseline_ast(),
    };
    match admit_with(&provider, &source) {
        Ok(admitted) => panic!("an unpatched echo must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(rejection.code(), ReasonCode::AstSourceMismatch);
            assert_eq!(rejection.stage(), Stage::Decode);
            assert_eq!(rejection.disposition(), Disposition::ToolError);
            assert_eq!(rejection.basis(), SpanBasis::WholeSource);
            assert_eq!(
                rejection.span(),
                ByteSpan::whole(&changed),
                "the echo mismatch covers the submitted source"
            );
        }
    }
    match super::support::admit_baseline_ast_for(&changed) {
        Ok(admitted) => panic!("a patched echo must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(
                rejection.code(),
                ReasonCode::TokenMismatch,
                "the recognizer refuses the different source"
            );
            assert_eq!(rejection.stage(), Stage::Recognizer);
            assert_eq!(rejection.disposition(), Disposition::Unsupported);
            assert_eq!(rejection.basis(), SpanBasis::Recognizer);
        }
    }
}

#[test]
fn metadata_and_parenthesis_are_refused_by_the_recognizer() {
    let metadata = format!("# METADATA\n{BASELINE}");
    match super::support::admit_baseline_ast_for(&metadata) {
        Ok(admitted) => panic!("the metadata comment must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(rejection.code(), ReasonCode::TriviaMetadata);
            assert_eq!(rejection.stage(), Stage::Recognizer);
            assert_eq!(rejection.disposition(), Disposition::Unsupported);
            assert_eq!(rejection.basis(), SpanBasis::Recognizer);
            assert_eq!(rejection.span().start(), 0, "the comment starts at zero");
        }
    }

    let parens = BASELINE.replacen(
        "input.action == \"write\"",
        "(input.action == \"write\")",
        1,
    );
    let paren = parens
        .find("(input.action")
        .expect("the parenthesized comparison is present");
    match super::support::admit_baseline_ast_for(&parens) {
        Ok(admitted) => panic!("the parenthesis must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(rejection.code(), ReasonCode::TokenMismatch);
            assert_eq!(rejection.stage(), Stage::Recognizer);
            assert_eq!(rejection.disposition(), Disposition::Unsupported);
            assert_eq!(rejection.basis(), SpanBasis::Recognizer);
            assert_eq!(
                usize::try_from(rejection.span().start()).ok(),
                Some(paren),
                "the span starts at the opening parenthesis"
            );
        }
    }
}

#[test]
fn a_non_ascii_comment_byte_is_refused_with_a_whole_character_span() {
    let non_ascii = format!("{BASELINE}# café\n");
    let accent = non_ascii
        .find('é')
        .expect("the non-ASCII character is present");
    match super::support::admit_baseline_ast_for(&non_ascii) {
        Ok(admitted) => panic!("the non-ASCII byte must be refused, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(rejection.code(), ReasonCode::TriviaByte);
            assert_eq!(rejection.stage(), Stage::Recognizer);
            assert_eq!(rejection.disposition(), Disposition::Unsupported);
            assert_eq!(rejection.basis(), SpanBasis::Recognizer);
            assert_eq!(
                usize::try_from(rejection.span().start()).ok(),
                Some(accent),
                "the span starts at the character"
            );
            assert_eq!(
                usize::try_from(rejection.span().end()).ok(),
                Some(accent + 'é'.len_utf8()),
                "the span covers the whole character"
            );
        }
    }
}
