//! The closed decoder for rule bodies, queries, statements, and literals.
//!
//! A body owns a query; a query owns statements; a statement owns one literal
//! and its `with` modifiers. Comprehensions reuse [`query`] from this module,
//! so a query nested inside an expression is decoded by the same table as a
//! rule body's.
//!
//! The frontend's statement and query indices (`sidx`, `qidx`) are validated
//! and then dropped: vector order already is source order, and no decision
//! reads an index.

use serde_json::Value as Json;

pub(super) use super::decode_expr::expr;
use super::{
    Body,
    Literal,
    Query,
    Stmt,
    WithMod,
    decode::{each, nullable_assign, spans, untabled},
    schema::{
        Ctx,
        Fault,
        Field,
        Fields,
        Kind,
        Variant,
        as_boolean,
        as_number,
        nullable_span,
        object,
        opt,
        req,
        span as node_span,
        variant,
        variant_of,
    },
};
use crate::frontend::diagnostic::ReasonCode;

/// Decode one rule body.
///
/// # Errors
///
/// Returns a fault when the value is not a body the table names, when a member
/// is missing or of the wrong JSON kind, or when a span is not a range inside
/// the source.
pub(super) fn body(value: &Json, ctx: Ctx<'_>) -> Result<Body, Fault> {
    let fields = object(value, BODY_FIELDS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Body {
        span,
        assign: nullable_assign(fields.value("assign")?, inner)?,
        is_else: as_boolean(fields.value("is_else")?, inner)?,
        query: query(fields.value("query")?, inner)?,
    })
}

/// Decode one query.
///
/// # Errors
///
/// Returns a fault when the value is not a query the table names, when a member
/// is missing or of the wrong JSON kind, or when a span is not a range inside
/// the source.
pub(super) fn query(value: &Json, ctx: Ctx<'_>) -> Result<Query, Fault> {
    let fields = object(value, QUERY_FIELDS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    as_number(fields.value("qidx")?, inner)?;
    Ok(Query {
        span,
        stmts: each(fields.value("stmts")?, inner, stmt)?,
    })
}

/// Decode one statement.
fn stmt(value: &Json, ctx: Ctx<'_>) -> Result<Stmt, Fault> {
    let fields = object(value, STMT_FIELDS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    as_number(fields.value("sidx")?, inner)?;
    Ok(Stmt {
        span,
        literal: literal(fields.value("literal")?, inner)?,
        with_mods: optional_array(fields, "with_mods", inner, with_mod)?,
    })
}

/// Decode one `with` modifier.
fn with_mod(value: &Json, ctx: Ctx<'_>) -> Result<WithMod, Fault> {
    let fields = object(value, WITH_MOD_FIELDS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(WithMod {
        span,
        refr: expr(fields.value("refr")?, inner)?,
        target: expr(fields.value("as")?, inner)?,
    })
}

/// Decode one literal.
///
/// Every literal variant carries its own `span`. Reading it here rather than in
/// each arm keeps the object inside the closed walk: a mutated or malformed
/// range on the literal itself is a decoding fault, not a position a profile
/// stage might later trust.
fn literal(value: &Json, ctx: Ctx<'_>) -> Result<Literal, Fault> {
    let fields = variant(value, LITERAL_VARIANTS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    match fields.tag() {
        Some("SomeVars") => Ok(Literal::SomeVars(spans(fields.value("vars")?, inner)?)),
        Some("SomeIn") => Ok(Literal::SomeIn {
            key: nullable_expr(fields.value("key")?, inner)?,
            value: expr(fields.value("value")?, inner)?,
            collection: expr(fields.value("collection")?, inner)?,
        }),
        Some("Expr") => Ok(Literal::Expr(expr(fields.value("expr")?, inner)?)),
        Some("NotExpr") => Ok(Literal::NotExpr(expr(fields.value("expr")?, inner)?)),
        Some("Every") => Ok(Literal::Every {
            domain: expr(fields.value("domain")?, inner)?,
            query: every_query(fields, inner)?,
        }),
        _ => Err(untabled("literal", ctx)),
    }
}

/// Decode an `every` statement's quantified query.
///
/// The quantified variable and its optional key are reported as bare spans
/// rather than expressions; both are validated against the source and dropped,
/// because the quantified body is what a decision reads.
fn every_query(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Query, Fault> {
    nullable_span(fields.value("key")?, ctx)?;
    node_span(fields.value("value")?, ctx)?;
    query(fields.value("query")?, ctx)
}

/// Decode an expression the frontend may have written as null.
///
/// # Errors
///
/// Returns a fault when the value is neither null nor a decodable expression.
pub(super) fn nullable_expr(value: &Json, ctx: Ctx<'_>) -> Result<Option<super::Expr>, Fault> {
    if value.is_null() {
        return Ok(None);
    }
    expr(value, ctx).map(Some)
}

/// Decode an optional array member the frontend omits when it is empty.
///
/// Presence with an empty array is a shape the frontend never emits, so it is
/// rejected: a decoder that accepted it would admit two JSON spellings for one
/// module (O2).
fn optional_array<T>(
    fields: Fields<'_>,
    name: &str,
    ctx: Ctx<'_>,
    read: fn(&Json, Ctx<'_>) -> Result<T, Fault>,
) -> Result<Vec<T>, Fault> {
    let Some(value) = fields.optional(name) else {
        return Ok(Vec::new());
    };
    let items = each(value, ctx, read)?;
    if items.is_empty() {
        return Err(ctx.fault(ReasonCode::AstType));
    }
    Ok(items)
}

/// A rule body's keys.
const BODY_FIELDS: &[Field] = &[
    req("span", Kind::Object),
    req("assign", Kind::NullOrObject),
    req("is_else", Kind::Bool),
    req("query", Kind::Object),
];

/// A query's keys.
const QUERY_FIELDS: &[Field] = &[
    req("span", Kind::Object),
    req("stmts", Kind::Array),
    req("qidx", Kind::Number),
];

/// A statement's keys.
///
/// `with_mods` is optional because the frontend omits it when a statement has
/// no modifiers.
const STMT_FIELDS: &[Field] = &[
    req("span", Kind::Object),
    req("literal", Kind::Object),
    opt("with_mods", Kind::Array),
    req("sidx", Kind::Number),
];

/// A `with` modifier's keys.
const WITH_MOD_FIELDS: &[Field] = &[
    req("span", Kind::Object),
    req("refr", Kind::Object),
    req("as", Kind::Object),
];

/// Every literal variant the pinned frontend can emit.
const LITERAL_VARIANTS: &[Variant] = &[
    variant_of(
        "SomeVars",
        &[req("span", Kind::Object), req("vars", Kind::Array)],
    ),
    variant_of(
        "SomeIn",
        &[
            req("span", Kind::Object),
            req("key", Kind::NullOrObject),
            req("value", Kind::Object),
            req("collection", Kind::Object),
        ],
    ),
    variant_of(
        "Expr",
        &[req("span", Kind::Object), req("expr", Kind::Object)],
    ),
    variant_of(
        "NotExpr",
        &[req("span", Kind::Object), req("expr", Kind::Object)],
    ),
    variant_of(
        "Every",
        &[
            req("span", Kind::Object),
            req("key", Kind::NullOrObject),
            req("value", Kind::Object),
            req("domain", Kind::Object),
            req("query", Kind::Object),
        ],
    ),
];
