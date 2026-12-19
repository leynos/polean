//! The profile walk over a decoded module.
//!
//! The walk decides whether a decoded module is the module `polean.tenant-write.v0`
//! admits, and builds its [`Policy`]. The checks run in a fixed order so a
//! source with more than one defect always reports the same one: package,
//! import, `__target__`, default, order, rule head, rule body shape, literal
//! kind, `with` modifier, expression kind, operator kind, atom lookup, then
//! the IR's own bounds. Each check is a small function over an already-decoded
//! tree; none of it looks at the source text.
//!
//! The walk admits nothing the decoder did not first validate. A rejection
//! points at the offending node on a [`SpanBasis::Frontend`] basis, or covers
//! the whole source on a [`SpanBasis::WholeSource`] basis when the construct
//! it names is absent and so has no locus. The walk's admission is a statement
//! about the frontend's AST, not about the source; the recognizer is the
//! second conjunct.
//!
//! The module-level checks live here; the checks over a rule's statements, and
//! the atom lookup, live in [`super::body`].

use super::{body, tokens};
use crate::{
    frontend::{
        ast::{AssignOp, Body, Expr, ExprKind, Head, Module, Rule as AstRule},
        diagnostic::{ReasonCode, Rejection},
        span::{ByteSpan, SpanBasis},
    },
    ir::{Policy, PolicyError, Rule, RuleError},
    profile::RULES_MAX,
};

/// Render `code` at `span` on the frontend basis.
const fn frontend(code: ReasonCode, span: ByteSpan) -> Rejection {
    Rejection::new(code, span, SpanBasis::Frontend)
}

/// Render `code` on the frontend basis at `span`, or over the whole source
/// when the construct has no locus.
fn at_or_whole(source: &str, code: ReasonCode, span: Option<ByteSpan>) -> Rejection {
    span.map_or_else(
        || Rejection::new(code, ByteSpan::whole(source), SpanBasis::WholeSource),
        |locus| frontend(code, locus),
    )
}

/// Check a decoded module and build its policy.
///
/// # Errors
///
/// Returns the first profile-stage rejection, in the order the module
/// documentation states.
pub(super) fn map(source: &str, module: &Module) -> Result<Policy, Rejection> {
    check_package(module)?;
    check_imports(source, module)?;
    check_target(source, module)?;
    check_default(source, module)?;
    check_order(module)?;
    let specs = specs(module);
    check_heads(&specs)?;
    let bodies = only_bodies(&specs)?;
    body::check_statements(&bodies)?;
    let rules = collect_rules(&bodies)?;
    build_policy(source, &specs, rules)
}

/// Build the policy, mapping the IR's rule bound to `rule.limit`.
fn build_policy(source: &str, specs: &[Spec<'_>], rules: Vec<Rule>) -> Result<Policy, Rejection> {
    Policy::new(rules).map_err(|error| match error {
        PolicyError::TooManyRules { .. } => at_or_whole(
            source,
            ReasonCode::RuleLimit,
            specs.get(RULES_MAX).map(|spec| spec.span),
        ),
    })
}

/// The parts of a normal rule the walk reads.
struct Spec<'a> {
    /// The rule's source range.
    span: ByteSpan,
    /// The rule head.
    head: &'a Head,
    /// The rule bodies, in source order.
    bodies: &'a [Body],
}

/// Collect every normal rule, in source order.
fn specs(module: &Module) -> Vec<Spec<'_>> {
    module
        .rules
        .iter()
        .filter_map(|rule| match rule {
            AstRule::Spec { span, head, bodies } => Some(Spec {
                span: *span,
                head,
                bodies,
            }),
            AstRule::Default { .. } => None,
        })
        .collect()
}

/// Check that the module declares the profile's package.
fn check_package(module: &Module) -> Result<(), Rejection> {
    if is_var(&module.package.refr, tokens::PACKAGE) {
        return Ok(());
    }
    Err(frontend(ReasonCode::PackageShape, module.package.span))
}

/// Check that the module declares the profile's one import, unaliased.
fn check_imports(source: &str, module: &Module) -> Result<(), Rejection> {
    let [only] = module.imports.as_slice() else {
        let second = module.imports.get(1).map(|import| import.span);
        return Err(at_or_whole(source, ReasonCode::ImportShape, second));
    };
    if only.alias.is_some() || !is_import_ref(&only.refr) {
        return Err(frontend(ReasonCode::ImportShape, only.span));
    }
    Ok(())
}

/// Whether `expr` is the dotted reference the profile's import names.
fn is_import_ref(expr: &Expr) -> bool {
    let Some((root, field)) = tokens::IMPORT.split_once('.') else {
        return false;
    };
    matches!(
        &expr.kind,
        ExprKind::RefDot { refr, field: actual } if actual == field && is_var(refr, root)
    )
}

/// Check that the module does not set `__target__`.
///
/// The decoder keeps only the target's text, not a span, and the construct is
/// absent from the admitted profile, so a rejection covers the whole source.
fn check_target(source: &str, module: &Module) -> Result<(), Rejection> {
    if module.target.is_some() {
        return Err(at_or_whole(source, ReasonCode::ModuleTarget, None));
    }
    Ok(())
}

/// Check that the module declares exactly the profile's default rule.
fn check_default(source: &str, module: &Module) -> Result<(), Rejection> {
    let defaults: Vec<&AstRule> = module
        .rules
        .iter()
        .filter(|rule| matches!(rule, AstRule::Default { .. }))
        .collect();
    let [only] = defaults.as_slice() else {
        let second = defaults.get(1).map(|rule| rule.span());
        return Err(at_or_whole(source, ReasonCode::DefaultShape, second));
    };
    let AstRule::Default {
        span,
        refr,
        args,
        op,
        value,
    } = only
    else {
        return Err(frontend(ReasonCode::DefaultShape, only.span()));
    };
    let matches_default = is_var(refr, tokens::RULE_NAME)
        && args.is_empty()
        && *op == AssignOp::ColEq
        && matches!(&value.kind, ExprKind::Bool(actual) if *actual == tokens::DEFAULT);
    if matches_default {
        Ok(())
    } else {
        Err(frontend(ReasonCode::DefaultShape, *span))
    }
}

/// Check that the default rule is the module's first rule.
fn check_order(module: &Module) -> Result<(), Rejection> {
    match module.rules.first() {
        Some(AstRule::Default { .. }) | None => Ok(()),
        Some(rule) => Err(frontend(ReasonCode::OrderShape, rule.span())),
    }
}

/// Check that every rule head is the profile's bare complete-rule head.
fn check_heads(specs: &[Spec<'_>]) -> Result<(), Rejection> {
    for spec in specs {
        let bare = matches!(
            spec.head,
            Head::Compr {
                refr,
                assign: None,
                ..
            } if is_var(refr, tokens::RULE_NAME)
        );
        if !bare {
            return Err(frontend(ReasonCode::RuleHead, spec.head.span()));
        }
    }
    Ok(())
}

/// Require exactly one non-`else` body with no assignment per rule.
fn only_bodies<'a>(specs: &'a [Spec<'a>]) -> Result<Vec<&'a Body>, Rejection> {
    let mut bodies = Vec::with_capacity(specs.len());
    for spec in specs {
        match spec.bodies {
            [body] if !body.is_else && body.assign.is_none() => bodies.push(body),
            _ => return Err(frontend(ReasonCode::RuleBody, spec.span)),
        }
    }
    Ok(bodies)
}

/// Build one IR rule per checked body, mapping the IR's body bounds.
fn collect_rules(bodies: &[&Body]) -> Result<Vec<Rule>, Rejection> {
    bodies
        .iter()
        .map(|body| {
            let atoms = body::collect_atoms(body)?;
            Rule::new(atoms).map_err(|error| match error {
                RuleError::Empty => frontend(ReasonCode::RuleBody, body.span),
                RuleError::TooManyAtoms { .. } => frontend(ReasonCode::BodyLimit, body.span),
            })
        })
        .collect()
}

/// Whether an expression is a variable named `name`.
fn is_var(expr: &Expr, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::Var(value) if value == name)
}
