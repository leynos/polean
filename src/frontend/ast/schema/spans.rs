//! Span readers.
//!
//! A span is a fixed four-number object. The line and column are decoded and
//! type-checked and then dropped; the byte range is checked against the
//! submitted text here, once, so no later stage has to wonder whether a
//! reported position is usable.

use serde_json::Value as Json;

use super::{Ctx, Fault, Field, Kind, as_number, object, req};
use crate::frontend::{diagnostic::ReasonCode, span::ByteSpan};

/// Read a span object.
///
/// # Errors
///
/// Returns a fault when the object is malformed or the range is not a range
/// inside the context's source on character boundaries.
pub fn span(value: &Json, ctx: Ctx<'_>) -> Result<ByteSpan, Fault> {
    let fields = object(value, SPAN, ctx)?;
    as_number(fields.value("line")?, ctx)?;
    as_number(fields.value("col")?, ctx)?;
    let start = as_number(fields.value("start")?, ctx)?;
    let end = as_number(fields.value("end")?, ctx)?;
    let range = usize::try_from(start).ok().zip(usize::try_from(end).ok());
    range
        .and_then(|(lo, hi)| ByteSpan::checked(ctx.source(), lo, hi))
        .ok_or_else(|| ctx.fault(ReasonCode::AstSpan))
}

/// Read a span object that the frontend may have written as null.
///
/// # Errors
///
/// Returns a fault when the value is neither null nor a valid span.
pub fn nullable_span(value: &Json, ctx: Ctx<'_>) -> Result<Option<ByteSpan>, Fault> {
    if value.is_null() {
        return Ok(None);
    }
    span(value, ctx).map(Some)
}

/// The four members of a serialized span.
const SPAN: &[Field] = &[
    req("line", Kind::Number),
    req("col", Kind::Number),
    req("start", Kind::Number),
    req("end", Kind::Number),
];
