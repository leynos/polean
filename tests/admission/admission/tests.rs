//! Tests for the profile walk's shape and precedence.
//!
//! Each test starts from the admitted baseline module and breaks exactly one
//! thing, so a failure says which check ran and which one did not. The whole
//! corpus is exercised by the O3 test in [`crate::corpus`]; these tests pin the
//! precedence itself, which one fixture per defect cannot observe.

use polean::{
    frontend::{
        ast::{AssignOp, Body, Expr, ExprKind, Head, Literal, Module, Rule},
        parse_module,
        span::ByteSpan,
    },
    source::PolicySource,
};

use super::walk;
use crate::{
    corpus::{self, ReasonCode},
    support::profile,
};

/// The baseline module, decoded from the admitted policy.
fn baseline() -> Module {
    let source = match corpus::read_text("examples/tenant-write/policy.rego") {
        Ok(source) => source,
        Err(error) => panic!("the baseline policy must be readable: {error}"),
    };
    let policy_source = match PolicySource::from_bytes(source.into_bytes()) {
        Ok(policy_source) => policy_source,
        Err(error) => panic!("the baseline policy must ingest: {error}"),
    };
    match parse_module(&policy_source) {
        Ok(module) => module,
        Err(rejection) => panic!("the baseline policy must parse and decode: {rejection}"),
    }
}

/// A variable expression reusing a node span.
fn var(span: ByteSpan, name: &str) -> Expr { Expr::new(span, ExprKind::Var(name.to_owned())) }

/// The first normal rule's first body.
fn first_body(module: &mut Module) -> &mut Body {
    let rule = module
        .rules
        .iter_mut()
        .find(|rule| matches!(rule, Rule::Spec { .. }));
    let Some(Rule::Spec { bodies, .. }) = rule else {
        panic!("the baseline must contain a normal rule");
    };
    let Some(body) = bodies.first_mut() else {
        panic!("the baseline rule must contain a body");
    };
    body
}

/// The first statement's expression.
fn first_expression(body: &mut Body) -> &mut Expr {
    let Some(stmt) = body.query.stmts.first_mut() else {
        panic!("the baseline body must contain a statement");
    };
    let Literal::Expr(expr) = &mut stmt.literal else {
        panic!("the baseline statement must be an expression");
    };
    expr
}

/// The rejection a broken module must produce.
fn rejection(module: &Module) -> super::Rejection {
    match walk::map(&profile(), module) {
        Ok(ir) => panic!("the walk must reject the module, admitted {ir:?}"),
        Err(rejection) => rejection,
    }
}

#[test]
fn the_baseline_walks_to_the_profile_ir() {
    let ir = match walk::map(&profile(), &baseline()) {
        Ok(ir) => ir,
        Err(rejection) => panic!("the baseline must be admitted: {}", rejection.describe()),
    };
    let expected = match corpus::ir_rules("examples/tenant-write/policy.json") {
        Ok(rules) => rules,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(ir, expected, "the walk must reproduce the hand-written IR");
}

#[test]
fn comparison_reads_no_file_and_uses_the_loaded_rules() {
    let source = match corpus::read_text("examples/tenant-write/policy.rego") {
        Ok(source) => source,
        Err(error) => panic!("the baseline policy must be readable: {error}"),
    };
    let classification = super::classify(&profile(), &source);
    let Some(super::Decision::Admitted(ir)) = &classification.decision else {
        panic!("the baseline must be admitted");
    };
    // The path is deliberately unusable: a comparison that still read the IR
    // would report a mismatch here instead of matching the loaded rules.
    let expected = crate::corpus::Expected::Admitted {
        ir: "no/such/ir.json".to_owned(),
        rules: ir.clone(),
    };
    assert_eq!(
        super::compare(&expected, &classification),
        super::Comparison::Match,
        "a comparison must use the pre-loaded rules and touch no file"
    );
}

#[test]
fn the_package_is_checked_before_the_import() {
    let mut module = baseline();
    module.package.refr = var(module.package.span, "other");
    module.imports.clear();
    let rejection = rejection(&module);
    assert_eq!(rejection.code, ReasonCode::PackageShape);
    assert_eq!(rejection.stage, corpus::Stage::Profile);
}

#[test]
fn the_target_is_checked_before_the_default() {
    let mut module = baseline();
    module.target = Some("rego".to_owned());
    module
        .rules
        .retain(|rule| !matches!(rule, Rule::Default { .. }));
    assert_eq!(rejection(&module).code, ReasonCode::ModuleTarget);
}

#[test]
fn the_rule_head_is_checked_before_the_body() {
    let mut module = baseline();
    let rule = module
        .rules
        .iter_mut()
        .find(|rule| matches!(rule, Rule::Spec { .. }));
    let Some(Rule::Spec { head, bodies, .. }) = rule else {
        panic!("the baseline must contain a normal rule");
    };
    let head_span = head.span();
    *head = Head::Compr {
        span: head_span,
        refr: var(head_span, "other"),
        assign: None,
    };
    bodies.clear();
    assert_eq!(rejection(&module).code, ReasonCode::RuleHead);
}

#[test]
fn a_comparison_whose_value_is_unregistered_is_an_unknown_atom() {
    let mut module = baseline();
    let expr = first_expression(first_body(&mut module));
    let ExprKind::Compare { rhs, .. } = &mut expr.kind else {
        panic!("the baseline statement must be a comparison");
    };
    rhs.kind = ExprKind::String("read".to_owned());
    assert_eq!(rejection(&module).code, ReasonCode::AtomUnknown);
}

#[test]
fn a_default_with_the_wrong_operator_is_a_default_shape_fault() {
    let mut module = baseline();
    let rule = module
        .rules
        .iter_mut()
        .find(|rule| matches!(rule, Rule::Default { .. }));
    let Some(Rule::Default { op, .. }) = rule else {
        panic!("the baseline must contain a default rule");
    };
    *op = AssignOp::Eq;
    assert_eq!(rejection(&module).code, ReasonCode::DefaultShape);
}
