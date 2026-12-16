//! Tests for [`super::replace_once`], the guard that keeps a control honest.
//!
//! A control whose anchor has drifted must fail closed rather than silently
//! replacing nothing, and an ambiguous anchor must not be replaced at all.

use super::replace_once;

/// An anchor that occurs once is replaced, and the rest is preserved.
#[test]
fn a_unique_anchor_is_replaced() -> Result<(), String> {
    let edited = replace_once("a b c", "b", "B")?;
    if edited == "a B c" {
        return Ok(());
    }
    Err(format!("expected `a B c`, got {edited:?}"))
}

/// An absent anchor is reported, not silently accepted.
#[test]
fn an_absent_anchor_is_reported() {
    let error = replace_once("a b c", "x", "X").err();
    assert!(error.is_some(), "an absent anchor must be rejected");
}

/// An ambiguous anchor is rejected rather than replacing the first occurrence.
#[test]
fn an_ambiguous_anchor_is_rejected() {
    let error = replace_once("b b", "b", "B").err();
    assert!(error.is_some(), "an ambiguous anchor must be rejected");
}
