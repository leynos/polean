//! Polean: bounded policy-source ingestion, the policy IR, and admission.
//!
//! What exists today is the trusted frontend and its admission pipeline, not
//! the checker:
//!
//! - [`profile`] restates the profile contract's constants;
//! - [`bounded`] reads at most a fixed number of bytes from any [`std::io::Read`];
//! - [`source`] ingests a policy source, checking only the ingestion bounds, so the bytes it hands
//!   on are exactly the bytes read;
//! - [`ir`] holds the closed policy representation and its canonical encoding;
//! - [`frontend`] parses a source with the pinned Regorus frontend, decodes its AST under closed
//!   tables, and admits it into `polean.tenant-write.v0`, returning the policy and a diagnostic
//!   source map derived from the verified canonical-token recognizer's token offsets.
//!
//! The Lean model, the evidence bundle, and the runtime oracles are later items.
//! Admission establishes profile membership only; nothing here proves a model
//! claim, translation correspondence, or agreement with any runtime.

pub mod bounded;
pub mod frontend;
pub mod ir;
pub mod profile;
pub mod source;

/// Human-readable status of the current crate.
pub const STATUS: &str = "admission frontend";

/// Return the project name.
///
/// # Examples
///
/// ```
/// assert_eq!(polean::project_name(), "Polean", "project identity");
/// ```
#[must_use]
pub const fn project_name() -> &'static str { "Polean" }
