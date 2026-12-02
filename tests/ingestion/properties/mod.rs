//! Properties that quantify over generated inputs.
//!
//! Each module names the invariant it checks and the oracle it compares
//! against, so a failure report says which relation broke rather than only
//! which input was generated.

mod canonical;
mod source;
