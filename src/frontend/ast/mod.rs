//! Polean's own tree for the AST JSON the pinned frontend emits.
//!
//! The decoder that builds this tree is closed: every object it accepts has a
//! fixed, tabled key set and every externally tagged object has a fixed tag set.
//! A key the frontend does not emit, a missing key it always emits, a value of
//! the wrong JSON type, and a tag outside the table are all rejected with an
//! `ast.*` reason code before any profile decision is made.
//!
//! The tree mirrors the typed Regorus AST only where the profile walk or the
//! inventory guard needs it. Spans are kept on the nodes whose position may be
//! reported in a rejection, as [`ByteSpan`] ranges validated against the
//! submitted source; identifiers the frontend emits for its own use (`eidx`,
//! `sidx`, `qidx`, the statement counters, and span line and column numbers)
//! are validated and dropped.
//!
//! Nothing here decides admission. A decoded module is a statement about the
//! frontend's output, not about the source policy.
//!
//! Decoder constructors stay behind the AST boundary.
//!
//! ```compile_fail,E0624
//! let _ = polean::frontend::ast::Fault::new;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = polean::frontend::ast::schema::Ctx::new;
//! ```

mod decode;
mod decode_body;
mod decode_expr;
mod expr;
mod expr_variants;
mod module;
mod schema;

pub use decode::decode;
pub use expr::{ArithOp, AssignOp, BinOp, BoolOp, Expr, ExprKind, Member};
pub use module::{Assign, Body, Head, Literal, Module, Package, Query, Rule, Stmt, WithMod};
pub use schema::Fault;

use crate::frontend::span::ByteSpan;
