//! Walk precedence and profile-shape tests.
//!
//! Each test decodes the baseline module and breaks exactly one thing in the
//! decoded tree, so a failure says which check ran and which one did not. These
//! tests keep the regression coverage the retired spike's `admission/tests.rs`
//! held, including the `Rule::new` and `Policy::new` bound errors.

use super::walk;
use crate::{
    frontend::{
        ast::{AssignOp, Body, BoolOp, Expr, ExprKind, Head, Literal, Module, Rule, WithMod},
        diagnostic::{ReasonCode, Rejection, Stage},
        parse_module,
        span::ByteSpan,
    },
    ir::Policy,
    source::PolicySource,
};

/// The baseline source, embedded so the test needs no filesystem access.
const BASELINE: &str = include_str!("../../../examples/tenant-write/policy.rego");

/// The baseline module, decoded from the admitted policy.
fn baseline() -> Module {
    let source = match PolicySource::from_bytes(BASELINE.as_bytes().to_vec()) {
        Ok(source) => source,
        Err(error) => panic!("the baseline must ingest: {error}"),
    };
    match parse_module(&source) {
        Ok(module) => module,
        Err(rejection) => panic!("the baseline must parse and decode: {rejection}"),
    }
}

/// Walk `module` against the baseline source text.
fn decide(module: &Module) -> Result<Policy, Rejection> { walk::map(BASELINE, module) }

/// The rejection a broken module must produce.
fn rejection(module: &Module) -> Rejection {
    match decide(module) {
        Ok(policy) => panic!("the walk must reject the module, admitted {policy:?}"),
        Err(rejection) => rejection,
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

/// The atom names of `policy`, one vector per rule.
fn names(policy: &Policy) -> Vec<Vec<&'static str>> {
    policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().iter().map(|atom| atom.name_str()).collect())
        .collect()
}

#[test]
fn the_baseline_walks_to_its_policy() {
    let module = baseline();
    let policy = decide(&module).expect("the baseline must walk");
    assert_eq!(
        names(&policy),
        vec![
            vec!["same_tenant", "write_action", "admin_role"],
            vec!["same_tenant", "write_action", "owns_resource", "unlocked",],
        ],
        "the baseline is two rules in source order"
    );
}

#[test]
fn the_package_is_checked_before_the_import() {
    let mut module = baseline();
    module.package.refr = var(module.package.span, "other");
    module.imports.clear();
    let fault = rejection(&module);
    assert_eq!(fault.code(), ReasonCode::PackageShape);
    assert_eq!(fault.stage(), Stage::Profile);
}

#[test]
fn the_target_is_checked_before_the_default() {
    let mut module = baseline();
    module.target = Some("rego".to_owned());
    module
        .rules
        .retain(|rule| !matches!(rule, Rule::Default { .. }));
    assert_eq!(rejection(&module).code(), ReasonCode::ModuleTarget);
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
    assert_eq!(rejection(&module).code(), ReasonCode::RuleHead);
}

#[test]
fn a_missing_import_covers_the_whole_source() {
    let mut module = baseline();
    module.imports.clear();
    let fault = rejection(&module);
    assert_eq!(fault.code(), ReasonCode::ImportShape);
    assert_eq!(fault.span(), ByteSpan::whole(BASELINE));
}

#[test]
fn an_aliased_import_reports_import_shape() {
    let mut module = baseline();
    let Some(import) = module.imports.first_mut() else {
        panic!("the baseline must contain an import");
    };
    import.alias = Some(import.span);
    assert_eq!(rejection(&module).code(), ReasonCode::ImportShape);
}

#[test]
fn a_missing_default_covers_the_whole_source() {
    let mut module = baseline();
    module
        .rules
        .retain(|rule| !matches!(rule, Rule::Default { .. }));
    let fault = rejection(&module);
    assert_eq!(fault.code(), ReasonCode::DefaultShape);
    assert_eq!(fault.span(), ByteSpan::whole(BASELINE));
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
    assert_eq!(rejection(&module).code(), ReasonCode::DefaultShape);
}

#[test]
fn a_rule_before_the_default_reports_order_shape() {
    let mut module = baseline();
    module.rules.swap(0, 1);
    assert_eq!(rejection(&module).code(), ReasonCode::OrderShape);
}

#[test]
fn a_two_body_rule_is_rule_body() {
    let mut module = baseline();
    let rule = module
        .rules
        .iter_mut()
        .find(|rule| matches!(rule, Rule::Spec { .. }));
    let Some(Rule::Spec { bodies, .. }) = rule else {
        panic!("the baseline must contain a normal rule");
    };
    let first = bodies.first().cloned().expect("the baseline has a body");
    bodies.push(first);
    assert_eq!(rejection(&module).code(), ReasonCode::RuleBody);
}

#[test]
fn an_empty_body_maps_to_rule_body() {
    let mut module = baseline();
    first_body(&mut module).query.stmts.clear();
    let fault = rejection(&module);
    assert_eq!(
        fault.code(),
        ReasonCode::RuleBody,
        "Rule::new's Empty maps to rule.body"
    );
}

#[test]
fn too_many_atoms_report_body_limit() {
    let mut module = baseline();
    let body = first_body(&mut module);
    let stmt = body
        .query
        .stmts
        .first()
        .cloned()
        .expect("the baseline body has a statement");
    body.query.stmts = vec![stmt; 17];
    let fault = rejection(&module);
    assert_eq!(fault.code(), ReasonCode::BodyLimit);
    assert_eq!(
        fault.span(),
        body_span(&baseline()),
        "the span is the offending body"
    );
}

/// The first normal rule's first body span.
fn body_span(module: &Module) -> ByteSpan {
    let rule = module
        .rules
        .iter()
        .find(|rule| matches!(rule, Rule::Spec { .. }));
    let Some(Rule::Spec { bodies, .. }) = rule else {
        panic!("the module must contain a normal rule");
    };
    let Some(body) = bodies.first() else {
        panic!("the rule must contain a body");
    };
    body.span
}

#[test]
fn too_many_rules_report_rule_limit() {
    let mut module = baseline();
    let rule = module
        .rules
        .iter()
        .find(|rule| matches!(rule, Rule::Spec { .. }))
        .cloned()
        .expect("the baseline has a normal rule");
    module.rules.extend(std::iter::repeat_n(rule, 17));
    let fault = rejection(&module);
    assert_eq!(fault.code(), ReasonCode::RuleLimit);
}

#[test]
fn a_comparison_whose_value_is_unregistered_is_an_unknown_atom() {
    let mut module = baseline();
    let expr = first_expression(first_body(&mut module));
    let ExprKind::Compare { rhs, .. } = &mut expr.kind else {
        panic!("the baseline statement must be a comparison");
    };
    rhs.kind = ExprKind::String("read".to_owned());
    assert_eq!(rejection(&module).code(), ReasonCode::AtomUnknown);
}

#[test]
fn a_negated_literal_reports_literal_kind() {
    let mut module = baseline();
    let body = first_body(&mut module);
    let stmt = body
        .query
        .stmts
        .first_mut()
        .expect("the baseline body has a statement");
    let Literal::Expr(expr) = &stmt.literal else {
        panic!("the baseline statement must be an expression");
    };
    stmt.literal = Literal::NotExpr(expr.clone());
    assert_eq!(rejection(&module).code(), ReasonCode::LiteralKind);
}

#[test]
fn a_with_modifier_reports_with_modifier() {
    let mut module = baseline();
    let body = first_body(&mut module);
    let stmt = body
        .query
        .stmts
        .first_mut()
        .expect("the baseline body has a statement");
    let span = stmt.span;
    stmt.with_mods.push(WithMod {
        span,
        refr: var(span, "input"),
        target: Expr::new(span, ExprKind::Null),
    });
    assert_eq!(rejection(&module).code(), ReasonCode::WithModifier);
}

#[test]
fn a_non_comparison_reports_expr_kind() {
    let mut module = baseline();
    let expr = first_expression(first_body(&mut module));
    expr.kind = ExprKind::Var("input.action".to_owned());
    assert_eq!(rejection(&module).code(), ReasonCode::ExprKind);
}

#[test]
fn a_non_equality_operator_reports_operator_kind() {
    let mut module = baseline();
    let expr = first_expression(first_body(&mut module));
    let ExprKind::Compare { op, .. } = &mut expr.kind else {
        panic!("the baseline statement must be a comparison");
    };
    *op = BoolOp::Ne;
    assert_eq!(rejection(&module).code(), ReasonCode::OperatorKind);
}
