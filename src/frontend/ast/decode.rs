//! The closed decoder for modules, imports, rules, and rule heads.
//!
//! The entry point checks the outer envelope first: the AST JSON must parse, the
//! top-level value must be an array of exactly one entry, that entry must carry
//! a source and a version of 1, and the source text it echoes must be the text
//! that was submitted. Only then is the module decoded.
//!
//! Each node's key set and tag set is a fixed table in this file; see
//! [`super::schema`] for the reader that enforces them. A node's own span is
//! validated before its children are decoded, and becomes their enclosing
//! context, so a fault reports the narrowest validated span around it.

use serde_json::Value as Json;

use super::{
    ByteSpan,
    Module,
    Package,
    Rule,
    decode_body::{body, expr, nullable_expr},
    expr::AssignOp,
    module::{Head, Import},
    schema::{
        Ctx,
        Fault,
        Field,
        Fields,
        Kind,
        Variant,
        as_array,
        as_boolean,
        as_number,
        as_string,
        object,
        opt,
        req,
        span as node_span,
        variant,
        variant_of,
    },
};
use crate::{frontend::diagnostic::ReasonCode, source::PolicySource};

/// Decode one module from the frontend's AST JSON.
///
/// `source` is the source text that was submitted to the frontend; the echoes
/// in the AST and every reported span are checked against it.
///
/// # Errors
///
/// Returns a fault when the JSON is not an AST for `source`, when any object
/// carries an unknown or missing key, when a value has the wrong JSON kind,
/// when a tag is outside the table, or when a span is not a range inside
/// `source`. A fault reports the narrowest validated span around it, or the
/// whole source when no node span encloses it.
pub fn decode(source: &PolicySource, ast_json: &str) -> Result<Module, Fault> {
    let ctx = Ctx::new(source.as_str());
    let root = parsed(ast_json, ctx)?;
    let fields = object(single_entry(&root, ctx)?, ENTRY_FIELDS, ctx)?;
    check_version(fields.value("version")?, ctx)?;
    check_source(fields.value("source")?, ctx)?;
    module(object(fields.value("ast")?, MODULE_FIELDS, ctx)?, ctx)
}

/// Parse the frontend's AST JSON, reporting a serialization fault.
fn parsed(ast_json: &str, ctx: Ctx<'_>) -> Result<Json, Fault> {
    serde_json::from_str(ast_json).map_err(|_| ctx.fault(ReasonCode::AstSerialize))
}

/// Require the document to hold exactly one module entry.
fn single_entry<'a>(root: &'a Json, ctx: Ctx<'_>) -> Result<&'a Json, Fault> {
    let Json::Array(entries) = root else {
        return Err(ctx.fault(ReasonCode::AstModuleCount));
    };
    let [entry] = entries.as_slice() else {
        return Err(ctx.fault(ReasonCode::AstModuleCount));
    };
    Ok(entry)
}

/// Require the only AST version the pinned frontend emits.
fn check_version(value: &Json, ctx: Ctx<'_>) -> Result<(), Fault> {
    let version = as_number(value, ctx)?;
    if version == SUPPORTED_VERSION {
        return Ok(());
    }
    Err(ctx.fault(ReasonCode::AstType))
}

/// Require the AST's echoed source text to be the text that was submitted.
fn check_source(value: &Json, ctx: Ctx<'_>) -> Result<(), Fault> {
    let echo = object(value, SOURCE_FIELDS, ctx)?;
    as_string(echo.value("file")?, ctx)?;
    if as_string(echo.value("contents")?, ctx)? == ctx.source() {
        return Ok(());
    }
    Err(ctx.fault(ReasonCode::AstSourceMismatch))
}

/// The only AST version the pinned frontend is known to emit.
const SUPPORTED_VERSION: u32 = 1;

/// The envelope of one serialized module.
const ENTRY_FIELDS: &[Field] = &[
    req("source", Kind::Object),
    req("version", Kind::Number),
    req("ast", Kind::Object),
];

/// The source text the frontend echoes back.
const SOURCE_FIELDS: &[Field] = &[req("file", Kind::String), req("contents", Kind::String)];

/// The module's own keys.
///
/// `rules` is the frontend's serialized name for the rule list; the counters
/// are validated and dropped because no decision reads them.
const MODULE_FIELDS: &[Field] = &[
    req("package", Kind::Object),
    req("imports", Kind::Array),
    req("rules", Kind::Array),
    req("rego_v1", Kind::Bool),
    opt("target", Kind::String),
    req("num_expressions", Kind::Number),
    req("num_statements", Kind::Number),
    req("num_queries", Kind::Number),
];

/// A package declaration's keys.
const PACKAGE_FIELDS: &[Field] = &[req("span", Kind::Object), req("refr", Kind::Object)];

/// An import declaration's keys.
const IMPORT_FIELDS: &[Field] = &[
    req("span", Kind::Object),
    req("refr", Kind::Object),
    opt("as", Kind::Object),
];

/// A rule's variants.
const RULE_VARIANTS: &[Variant] = &[
    variant_of(
        "Spec",
        &[
            req("span", Kind::Object),
            req("head", Kind::Object),
            req("bodies", Kind::Array),
        ],
    ),
    variant_of(
        "Default",
        &[
            req("span", Kind::Object),
            req("refr", Kind::Object),
            req("args", Kind::Array),
            req("op", Kind::String),
            req("value", Kind::Object),
        ],
    ),
];

/// A rule head's variants.
///
/// `assign` and `key` are required even when null: the frontend always emits
/// them, and a body without an assignment is how it spells "no assignment".
const HEAD_VARIANTS: &[Variant] = &[
    variant_of(
        "Compr",
        &[
            req("span", Kind::Object),
            req("refr", Kind::Object),
            req("assign", Kind::NullOrObject),
        ],
    ),
    variant_of(
        "Set",
        &[
            req("span", Kind::Object),
            req("refr", Kind::Object),
            req("key", Kind::NullOrObject),
        ],
    ),
    variant_of(
        "Func",
        &[
            req("span", Kind::Object),
            req("refr", Kind::Object),
            req("args", Kind::Array),
            req("assign", Kind::NullOrObject),
        ],
    ),
];

/// Check the module's boolean and counter fields have the right JSON types.
fn module_header(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<(), Fault> {
    as_boolean(fields.value("rego_v1")?, ctx)?;
    as_number(fields.value("num_expressions")?, ctx)?;
    as_number(fields.value("num_statements")?, ctx)?;
    as_number(fields.value("num_queries")?, ctx)?;
    Ok(())
}

/// Decode the module body.
fn module(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Module, Fault> {
    module_header(fields, ctx)?;
    Ok(Module {
        package: package(object(fields.value("package")?, PACKAGE_FIELDS, ctx)?, ctx)?,
        imports: each(fields.value("imports")?, ctx, import)?,
        rules: each(fields.value("rules")?, ctx, rule)?,
        target: target(fields, ctx)?,
    })
}

/// Decode the module's optional `__target__`.
///
/// The frontend omits `target` when the module sets none, so a present but
/// empty target is rejected rather than accepted as "no target" (O2).
fn target(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Option<String>, Fault> {
    let Some(value) = fields.optional("target") else {
        return Ok(None);
    };
    let target = as_string(value, ctx)?;
    if target.is_empty() {
        return Err(ctx.fault(ReasonCode::AstType));
    }
    Ok(Some(target.to_owned()))
}

/// Decode a package declaration.
fn package(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Package, Fault> {
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Package {
        span,
        refr: expr(fields.value("refr")?, inner)?,
    })
}

/// Decode one import declaration.
fn import(value: &Json, ctx: Ctx<'_>) -> Result<Import, Fault> {
    let fields = object(value, IMPORT_FIELDS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Import {
        span,
        refr: expr(fields.value("refr")?, inner)?,
        alias: fields
            .optional("as")
            .map(|alias| node_span(alias, inner))
            .transpose()?,
    })
}

/// Decode one rule.
fn rule(value: &Json, ctx: Ctx<'_>) -> Result<Rule, Fault> {
    let fields = variant(value, RULE_VARIANTS, ctx)?;
    match fields.tag() {
        Some("Spec") => spec_rule(fields, ctx),
        Some("Default") => default_rule(fields, ctx),
        _ => Err(untabled("rule", ctx)),
    }
}

/// Decode the members of a `Spec` rule.
fn spec_rule(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Rule, Fault> {
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Rule::Spec {
        span,
        head: head(fields.value("head")?, inner)?,
        bodies: each(fields.value("bodies")?, inner, body)?,
    })
}

/// Decode the members of a `Default` rule.
fn default_rule(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Rule, Fault> {
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Rule::Default {
        span,
        refr: expr(fields.value("refr")?, inner)?,
        args: each(fields.value("args")?, inner, expr)?,
        op: assign_op(fields.value("op")?, inner)?,
        value: expr(fields.value("value")?, inner)?,
    })
}

/// Decode one rule head.
fn head(value: &Json, ctx: Ctx<'_>) -> Result<Head, Fault> {
    let fields = variant(value, HEAD_VARIANTS, ctx)?;
    match fields.tag() {
        Some("Compr") => compr_head(fields, ctx),
        Some("Set") => set_head(fields, ctx),
        Some("Func") => func_head(fields, ctx),
        _ => Err(untabled("rule head", ctx)),
    }
}

/// Decode the members of a comprehension head.
fn compr_head(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Head, Fault> {
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Head::Compr {
        span,
        refr: expr(fields.value("refr")?, inner)?,
        assign: nullable_assign(fields.value("assign")?, inner)?,
    })
}

/// Decode the members of a set head.
fn set_head(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Head, Fault> {
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Head::Set {
        span,
        refr: expr(fields.value("refr")?, inner)?,
        key: nullable_expr(fields.value("key")?, inner)?,
    })
}

/// Decode the members of a function head.
fn func_head(fields: Fields<'_>, ctx: Ctx<'_>) -> Result<Head, Fault> {
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(Head::Func {
        span,
        refr: expr(fields.value("refr")?, inner)?,
        args: each(fields.value("args")?, inner, expr)?,
        assign: nullable_assign(fields.value("assign")?, inner)?,
    })
}

/// Decode an optional value assignment the frontend writes as null.
pub(super) fn nullable_assign(value: &Json, ctx: Ctx<'_>) -> Result<Option<super::Assign>, Fault> {
    if value.is_null() {
        return Ok(None);
    }
    assign(value, ctx).map(Some)
}

/// Decode a value assignment.
pub(super) fn assign(value: &Json, ctx: Ctx<'_>) -> Result<super::Assign, Fault> {
    let fields = object(value, ASSIGN_FIELDS, ctx)?;
    let span = node_span(fields.value("span")?, ctx)?;
    let inner = ctx.within(span);
    Ok(super::Assign {
        span,
        op: assign_op(fields.value("op")?, inner)?,
        value: expr(fields.value("value")?, inner)?,
    })
}

/// A value assignment's keys.
const ASSIGN_FIELDS: &[Field] = &[
    req("span", Kind::Object),
    req("op", Kind::String),
    req("value", Kind::Object),
];

/// Decode an assignment operator tag.
fn assign_op(value: &Json, ctx: Ctx<'_>) -> Result<AssignOp, Fault> {
    let tag = as_string(value, ctx)?;
    AssignOp::from_tag(tag).ok_or_else(|| ctx.fault(ReasonCode::AstUnknownTag))
}

/// Decode every element of an array with `read`.
pub(super) fn each<T>(
    value: &Json,
    ctx: Ctx<'_>,
    read: fn(&Json, Ctx<'_>) -> Result<T, Fault>,
) -> Result<Vec<T>, Fault> {
    as_array(value, ctx)?
        .iter()
        .map(|item| read(item, ctx))
        .collect()
}

/// Decode an array of spans.
pub(super) fn spans(value: &Json, ctx: Ctx<'_>) -> Result<Vec<ByteSpan>, Fault> {
    as_array(value, ctx)?
        .iter()
        .map(|item| node_span(item, ctx))
        .collect()
}

/// The fault for a tag the table matched but the decoder did not handle.
///
/// Unreachable through [`variant`], which only accepts tags the table lists;
/// reporting it as a decoding fault keeps the decoder closed even if the table
/// and the dispatch are edited apart.
pub(super) fn untabled(_what: &str, ctx: Ctx<'_>) -> Fault { ctx.fault(ReasonCode::AstUnknownTag) }
