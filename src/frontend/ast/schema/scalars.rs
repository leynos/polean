//! Scalar readers with a fixed expected JSON kind.
//!
//! Each reader reports [`ReasonCode::AstType`] at the context's span for a
//! value of another kind, so a decoder that expects a string never silently
//! accepts a number. Numbers are read two ways: [`as_number`] for the
//! frontend's indices, which must fit a 32-bit unsigned integer, and
//! [`as_number_text`] for literal values, which returns `serde_json`'s
//! normalized text, not the frontend's original spelling.

use serde_json::Value as Json;

use super::{Ctx, Fault};
use crate::frontend::diagnostic::ReasonCode;

/// Read a JSON array.
///
/// # Errors
///
/// Returns a fault when the value is not an array.
pub fn as_array<'a>(value: &'a Json, ctx: Ctx<'_>) -> Result<&'a [Json], Fault> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| ctx.fault(ReasonCode::AstType))
}

/// Read a JSON string.
///
/// # Errors
///
/// Returns a fault when the value is not a string.
pub fn as_string<'a>(value: &'a Json, ctx: Ctx<'_>) -> Result<&'a str, Fault> {
    value.as_str().ok_or_else(|| ctx.fault(ReasonCode::AstType))
}

/// Read a JSON boolean.
///
/// # Errors
///
/// Returns a fault when the value is not a boolean.
pub fn as_boolean(value: &Json, ctx: Ctx<'_>) -> Result<bool, Fault> {
    value
        .as_bool()
        .ok_or_else(|| ctx.fault(ReasonCode::AstType))
}

/// Read a JSON number that fits a 32-bit index.
///
/// # Errors
///
/// Returns a fault when the value is not a number or does not fit.
pub fn as_number(value: &Json, ctx: Ctx<'_>) -> Result<u32, Fault> {
    let number = value
        .as_u64()
        .ok_or_else(|| ctx.fault(ReasonCode::AstType))?;
    u32::try_from(number).map_err(|_| ctx.fault(ReasonCode::AstType))
}

/// Read a JSON number as `serde_json`'s normalized text.
///
/// # Errors
///
/// Returns a fault when the value is not a number.
pub fn as_number_text(value: &Json, ctx: Ctx<'_>) -> Result<String, Fault> {
    value
        .as_number()
        .map(ToString::to_string)
        .ok_or_else(|| ctx.fault(ReasonCode::AstType))
}

#[test]
fn wrong_kinds_and_invalid_indices_report_the_context_fault() {
    let ctx = Ctx::new("source");
    let fault = ctx.fault(ReasonCode::AstType);
    assert_eq!(as_array(&Json::Null, ctx), Err(fault));
    assert_eq!(as_string(&Json::Null, ctx), Err(fault));
    assert_eq!(as_boolean(&Json::Null, ctx), Err(fault));
    assert_eq!(as_number_text(&Json::Null, ctx), Err(fault));
    for value in [
        Json::Null,
        Json::from(-1),
        Json::from(1.5),
        Json::from(1_u64 << 32),
    ] {
        assert_eq!(as_number(&value, ctx), Err(fault), "index {value}");
    }
    assert_eq!(as_number(&Json::from(u32::MAX), ctx), Ok(u32::MAX));
}
