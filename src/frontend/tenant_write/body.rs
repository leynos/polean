//! The profile walk over a rule's statements, and the atom lookup.
//!
//! These checks run after every module-level check in [`super::walk`] has
//! passed, so they may assume a module with the profile's package, import,
//! default, and rule heads. They still validate each statement's shape rather
//! than trust it: the decoder accepted the frontend's tree, not the profile's
//! subset.
//!
//! The statement checks run over every body before any atom is collected, so a
//! module with two defective statements reports the defect in the earlier
//! check rather than whichever statement comes first.

use super::atoms::atom_for;
use crate::{
    frontend::{
        ast::{Body, BoolOp, Expr, ExprKind, Literal, Stmt},
        diagnostic::{ReasonCode, Rejection},
        span::{ByteSpan, SpanBasis},
    },
    ir::Atom,
};

/// Render `code` at `span` on the frontend basis.
const fn frontend(code: ReasonCode, span: ByteSpan) -> Rejection {
    Rejection::new(code, span, SpanBasis::Frontend)
}

/// Check every statement's literal kind, modifiers, expression kind, and
/// operator, in that order.
///
/// # Errors
///
/// Returns the first rejection the checks produce.
pub(super) fn check_statements(bodies: &[&Body]) -> Result<(), Rejection> {
    check_literals(bodies)?;
    check_with(bodies)?;
    check_expressions(bodies)?;
    check_operators(bodies)
}

/// Check that every statement is an expression statement.
fn check_literals(bodies: &[&Body]) -> Result<(), Rejection> {
    for stmt in statements(bodies) {
        if matches!(&stmt.literal, Literal::Expr(_)) {
            continue;
        }
        return Err(frontend(ReasonCode::LiteralKind, stmt.span));
    }
    Ok(())
}

/// Check that no statement carries a `with` modifier.
fn check_with(bodies: &[&Body]) -> Result<(), Rejection> {
    for stmt in statements(bodies) {
        if stmt.with_mods.is_empty() {
            continue;
        }
        let span = stmt
            .with_mods
            .first()
            .map_or(stmt.span, |modifier| modifier.span);
        return Err(frontend(ReasonCode::WithModifier, span));
    }
    Ok(())
}

/// Check that every statement is a comparison over admissible operands.
fn check_expressions(bodies: &[&Body]) -> Result<(), Rejection> {
    for stmt in statements(bodies) {
        let Some(expr) = expression(stmt) else {
            continue;
        };
        let ExprKind::Compare { lhs, rhs, .. } = &expr.kind else {
            return Err(frontend(ReasonCode::ExprKind, expr.span));
        };
        for side in [lhs, rhs] {
            if is_rejected_operand(&side.kind) {
                return Err(frontend(ReasonCode::ExprKind, side.span));
            }
        }
    }
    Ok(())
}

/// Check that every comparison uses `==`.
fn check_operators(bodies: &[&Body]) -> Result<(), Rejection> {
    for stmt in statements(bodies) {
        match expression(stmt).map(|expr| (&expr.kind, expr.span)) {
            Some((ExprKind::Compare { op, .. }, span)) if *op != BoolOp::Eq => {
                return Err(frontend(ReasonCode::OperatorKind, span));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Map one body's statements to atoms, in order.
///
/// # Errors
///
/// Returns `atom.unknown` at the comparison when the ordered operand pair is
/// not registered.
pub(super) fn collect_atoms(body: &Body) -> Result<Vec<Atom>, Rejection> {
    let mut atoms = Vec::with_capacity(body.query.stmts.len());
    for stmt in &body.query.stmts {
        let Some(expr) = expression(stmt) else {
            continue;
        };
        let ExprKind::Compare { lhs, rhs, .. } = &expr.kind else {
            continue;
        };
        let atom =
            atom_for(lhs, rhs).ok_or_else(|| frontend(ReasonCode::AtomUnknown, expr.span))?;
        atoms.push(atom);
    }
    Ok(atoms)
}

/// Whether a comparison operand is an expression kind the profile excludes.
const fn is_rejected_operand(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::Call { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Bin { .. }
            | ExprKind::Arith { .. }
            | ExprKind::Assign { .. }
            | ExprKind::Membership { .. }
    )
}

/// Every statement of every body, in source order.
fn statements<'a>(bodies: &'a [&'a Body]) -> impl Iterator<Item = &'a Stmt> {
    bodies.iter().flat_map(|body| body.query.stmts.iter())
}

/// A statement's expression, when its literal is an expression statement.
const fn expression(stmt: &Stmt) -> Option<&Expr> {
    match &stmt.literal {
        Literal::Expr(expr) => Some(expr),
        Literal::SomeVars(_)
        | Literal::SomeIn { .. }
        | Literal::NotExpr(_)
        | Literal::Every { .. } => None,
    }
}
