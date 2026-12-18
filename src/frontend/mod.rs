//! Polean's frontend and the admission of `polean.tenant-write.v0` sources.
//!
//! The frontend is the trusted boundary that turns policy bytes into Polean's
//! own types. It is promoted layer by layer from the 1.2.2 admission
//! feasibility spike:
//!
//! - [`span`] holds the half-open byte range a diagnostic reports and what that range rests on;
//! - [`diagnostic`] holds the closed stages, dispositions, reason codes, and the text-free
//!   [`Rejection`](diagnostic::Rejection) value.
//!
//! Admission establishes profile membership only. It is not a proof that a
//! model claim holds, that translation or policy equivalence is correct, that
//! any runtime agrees with the model, or that tenant isolation holds in any
//! system.

pub mod diagnostic;
pub mod span;

#[cfg(test)]
mod diagnostic_tests;

#[cfg(test)]
mod span_tests;
