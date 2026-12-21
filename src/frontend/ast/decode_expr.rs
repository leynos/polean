//! The closed decoder for expressions.
//!
//! The variant table in [`super::expr_variants`] names every tag the pinned
//! frontend can emit and the fields of each tag's body. Two tags need special
//! care because their bodies are tuples rather than objects: a dotted
//! reference's `field` is a `[span, name]` pair, and an object literal's
//! `fields` are `[span, key, value]` triples. Both are matched as slices, so a
//! wrong arity is a decoding fault instead of a mis-read position.

use serde_json::Value as Json;

use super::{
    ArithOp,
    AssignOp,
    BinOp,
    BoolOp,
    ByteSpan,
    Expr,
    ExprKind,
    Member,
    decode::untabled,
    expr_variants::EXPR_VARIANTS,
    schema::{
        Ctx,
        Fault,
        Fields,
        as_array,
        as_boolean,
        as_number,
        as_number_text,
        as_string,
        span as node_span,
        variant,
    },
};
use crate::frontend::diagnostic::ReasonCode;

/// Decode one expression.
///
/// # Errors
///
/// Returns a fault when the value is not an expression the table names, when a
/// member is missing or of the wrong JSON kind, when a tuple array has the
/// wrong arity, or when a span is not a range inside the source.
pub(super) fn expr(value: &Json, ctx: Ctx<'_>) -> Result<Expr, Fault> {
    let fields = variant(value, EXPR_VARIANTS, ctx)?;
    let Some(tag) = fields.tag() else {
        return Err(untabled("expression", ctx));
    };
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    as_number(fields.value("eidx")?, inner)?;
    match tag {
        "String" => text(fields, span, inner, ExprKind::String),
        "RawString" => text(fields, span, inner, ExprKind::RawString),
        "Var" => text(fields, span, inner, ExprKind::Var),
        "Number" => number(fields, span, inner),
        "Bool" => boolean(fields, span, inner),
        "Null" => Ok(Expr::new(span, ExprKind::Null)),
        "Array" => collection(fields, inner, span, ExprKind::Array),
        "Set" => collection(fields, inner, span, ExprKind::Set),
        "Object" => literal_object(fields, inner, span),
        "ArrayCompr" | "SetCompr" => comprehension(fields, inner, span, tag),
        "ObjectCompr" => object_comprehension(fields, inner, span),
        "Call" => call(fields, inner, span),
        "UnaryExpr" => unary(fields, inner, span),
        "RefDot" => ref_dot(fields, inner, span),
        "RefBrack" => ref_brack(fields, inner, span),
        "BinExpr" | "BoolExpr" | "ArithExpr" | "AssignExpr" => operator(fields, inner, span, tag),
        "Membership" => membership(fields, inner, span),
        _ => Err(untabled("expression", ctx)),
    }
}

/// Decode a string-shaped value.
fn text(
    fields: Fields<'_>,
    span: ByteSpan,
    ctx: Ctx<'_>,
    ctor: fn(String) -> ExprKind,
) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ctor(as_string(fields.value("value")?, ctx)?.to_owned()),
    ))
}

/// Decode a number, keeping the frontend's spelling.
fn number(fields: Fields<'_>, span: ByteSpan, ctx: Ctx<'_>) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ExprKind::Number(as_number_text(fields.value("value")?, ctx)?),
    ))
}

/// Decode a boolean.
fn boolean(fields: Fields<'_>, span: ByteSpan, ctx: Ctx<'_>) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ExprKind::Bool(as_boolean(fields.value("value")?, ctx)?),
    ))
}

/// Decode an array or set literal.
fn collection(
    fields: Fields<'_>,
    ctx: Ctx<'_>,
    span: ByteSpan,
    ctor: fn(Vec<Expr>) -> ExprKind,
) -> Result<Expr, Fault> {
    let items = super::decode::each(fields.value("items")?, ctx, expr)?;
    Ok(Expr::new(span, ctor(items)))
}

/// Decode an object literal.
fn literal_object(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan) -> Result<Expr, Fault> {
    let members = super::decode::each(fields.value("fields")?, ctx, member)?;
    Ok(Expr::new(span, ExprKind::Object(members)))
}

/// Decode one `[span, key, value]` triple of an object literal.
fn member(node: &Json, ctx: Ctx<'_>) -> Result<Member, Fault> {
    let [reported, key, value] = as_array(node, ctx)? else {
        return Err(ctx.fault(ReasonCode::AstArity));
    };
    node_span(reported, ctx)?;
    Ok(Member {
        key: expr(key, ctx)?,
        value: expr(value, ctx)?,
    })
}

/// Decode an array or set comprehension.
fn comprehension(
    fields: Fields<'_>,
    ctx: Ctx<'_>,
    span: ByteSpan,
    tag: &str,
) -> Result<Expr, Fault> {
    let term = Box::new(expr(fields.value("term")?, ctx)?);
    let query = super::decode_body::query(fields.value("query")?, ctx)?;
    let kind = if tag == "ArrayCompr" {
        ExprKind::ArrayCompr { term, query }
    } else {
        ExprKind::SetCompr { term, query }
    };
    Ok(Expr::new(span, kind))
}

/// Decode an object comprehension.
fn object_comprehension(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ExprKind::ObjectCompr {
            key: Box::new(expr(fields.value("key")?, ctx)?),
            value: Box::new(expr(fields.value("value")?, ctx)?),
            query: super::decode_body::query(fields.value("query")?, ctx)?,
        },
    ))
}

/// Decode a call.
fn call(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ExprKind::Call {
            fcn: Box::new(expr(fields.value("fcn")?, ctx)?),
            params: super::decode::each(fields.value("params")?, ctx, expr)?,
        },
    ))
}

/// Decode a unary expression.
fn unary(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ExprKind::Unary {
            expr: Box::new(expr(fields.value("expr")?, ctx)?),
        },
    ))
}

/// Decode a dotted reference, including its `[span, name]` field tuple.
fn ref_dot(fields: Fields<'_>, ctx: Ctx<'_>, at: ByteSpan) -> Result<Expr, Fault> {
    let [reported, name] = as_array(fields.value("field")?, ctx)? else {
        return Err(ctx.fault(ReasonCode::AstArity));
    };
    node_span(reported, ctx)?;
    Ok(Expr::new(
        at,
        ExprKind::RefDot {
            refr: Box::new(expr(fields.value("refr")?, ctx)?),
            field: as_string(name, ctx)?.to_owned(),
        },
    ))
}

/// Decode a bracketed reference.
fn ref_brack(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan) -> Result<Expr, Fault> {
    Ok(Expr::new(
        span,
        ExprKind::RefBrack {
            refr: Box::new(expr(fields.value("refr")?, ctx)?),
            index: Box::new(expr(fields.value("index")?, ctx)?),
        },
    ))
}

/// Decode a binary, comparison, arithmetic, or assignment expression.
fn operator(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan, tag: &str) -> Result<Expr, Fault> {
    let lhs = Box::new(expr(fields.value("lhs")?, ctx)?);
    let rhs = Box::new(expr(fields.value("rhs")?, ctx)?);
    let text = as_string(fields.value("op")?, ctx)?;
    let kind =
        operator_kind(tag, text, lhs, rhs).ok_or_else(|| ctx.fault(ReasonCode::AstUnknownTag))?;
    Ok(Expr::new(span, kind))
}

/// Pick the expression kind for an operator tag and parse its operator text.
fn operator_kind(tag: &str, text: &str, lhs: Box<Expr>, rhs: Box<Expr>) -> Option<ExprKind> {
    match tag {
        "BinExpr" => BinOp::from_tag(text).map(|op| ExprKind::Bin { op, lhs, rhs }),
        "BoolExpr" => BoolOp::from_tag(text).map(|op| ExprKind::Compare { op, lhs, rhs }),
        "ArithExpr" => ArithOp::from_tag(text).map(|op| ExprKind::Arith { op, lhs, rhs }),
        _ => AssignOp::from_tag(text).map(|op| ExprKind::Assign { op, lhs, rhs }),
    }
}

/// Decode a membership test.
fn membership(fields: Fields<'_>, ctx: Ctx<'_>, span: ByteSpan) -> Result<Expr, Fault> {
    let declared = fields.value("key")?;
    let key = if declared.is_null() {
        None
    } else {
        Some(Box::new(expr(declared, ctx)?))
    };
    Ok(Expr::new(
        span,
        ExprKind::Membership {
            key,
            value: Box::new(expr(fields.value("value")?, ctx)?),
            collection: Box::new(expr(fields.value("collection")?, ctx)?),
        },
    ))
}
