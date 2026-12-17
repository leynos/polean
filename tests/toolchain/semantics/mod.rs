//! The private boundary for observing the pinned Lean semantic checks.
//!
//! Two layers live here. [`observation`] is a pure function over raw bytes and
//! runs under `make test` on any host; it decides whether a run may count as a
//! silent success. [`bounded`] runs one child under a deadline with a per-stream
//! cap, and is used only by the provisioned runner in `smoke::semantics`.
//!
//! Nothing in this module is a production evaluator, a public command, or a
//! reusable runtime library. It is shared by the unit tests, the property
//! tests and the real-tool runner, and it is not re-exported from `src/`.

pub mod bounded;
pub mod controls;
pub mod observation;
pub mod package;
pub mod report;
pub mod staging;
