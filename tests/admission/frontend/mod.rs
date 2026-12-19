//! The pinned Regorus frontend, configured exactly as admission requires.
//!
//! One function builds the engine so that every observation, every decoder test,
//! and every mutation is made against the same configuration: a fresh engine per
//! source, with Rego v0 disabled because the profile is Rego v1. The frontend is
//! trusted input (axiom X1 in the plan); this module only fixes its settings and
//! normalizes its diagnostics to strings.

use regorus::Engine;

/// The policy name every source is registered under.
///
/// Regorus reports it in parse diagnostics, and the decoder sees it echoed in
/// the AST JSON's `source.file`, so it is named once here.
pub const FILE: &str = "fixture.rego";

/// Parse one source with the pinned frontend.
///
/// # Errors
///
/// Returns the frontend's diagnostic when the source does not parse. The
/// message is Regorus's own text; the admission pipeline classifies it.
pub fn parse(source: &str) -> Result<Engine, String> {
    let mut engine = Engine::new();
    engine.set_rego_v0(false);
    engine
        .add_policy(FILE.to_owned(), source.to_owned())
        .map_err(|error| error.to_string())?;
    Ok(engine)
}

/// Parse one source and serialize its AST JSON with the pinned frontend.
///
/// # Errors
///
/// Returns the frontend's diagnostic when the source does not parse, or the
/// serialization error when its AST cannot be serialized.
pub fn ast_json(source: &str) -> Result<String, String> {
    let engine = parse(source)?;
    engine.get_ast_as_json().map_err(|error| error.to_string())
}

/// Parse one source with the pinned frontend configured as Rego v0.
///
/// Used only to show that the v0-sensitive corpus fixture distinguishes the
/// engine configuration admission requires.
///
/// # Errors
///
/// Returns the frontend's diagnostic when the source does not parse as v0.
pub fn parse_v0(source: &str) -> Result<Engine, String> {
    let mut engine = Engine::new();
    engine.set_rego_v0(true);
    engine
        .add_policy(FILE.to_owned(), source.to_owned())
        .map_err(|error| error.to_string())?;
    Ok(engine)
}
