//! The canonical token renderer for an admitted policy.
//!
//! Rendering is total over `&Policy`: the IR's closed [`crate::ir::Atom`] enum means every
//! rule body names tokens from the compiled table, so no policy can fail to
//! render. The renderer emits the fixed header, then one rule group per rule
//! and one atom group per atom. The only gap constraint is that a body's second
//! and later literals begin after a line feed.

use super::tokens;
use crate::ir::Policy;

/// The canonical tokens of one policy, with the line-feed flag for each.
///
/// Each token is a static byte slice, so a caller cannot mutate the rendered
/// spelling. The accessors return the tokens and their flags in canonical
/// order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// The exact bytes of each token, in canonical order.
    bytes: Vec<&'static [u8]>,
    /// Whether the gap before the token must contain a line feed.
    needs_newline: Vec<bool>,
}

impl Tokens {
    /// The tokens as byte slices, in canonical order.
    #[must_use]
    pub fn bytes(&self) -> Vec<&'static [u8]> { self.bytes.clone() }

    /// Whether the gap before each token must contain a line feed.
    #[must_use]
    pub fn needs_newline(&self) -> &[bool] { &self.needs_newline }
}

/// Render the canonical tokens of `policy`.
///
/// The fixed header is followed by each rule in order; within a rule, the
/// second and later atoms are flagged as starting a new line.
///
/// # Examples
///
/// ```
/// use polean::{
///     frontend::tenant_write::canonical_tokens,
///     ir::{Atom, Policy, Rule},
/// };
///
/// let rule = Rule::new(vec![Atom::SameTenant]).expect("one atom is within bounds");
/// let policy = Policy::new(vec![rule]).expect("one rule is within bounds");
/// let tokens = canonical_tokens(&policy);
/// assert_eq!(tokens.bytes().len(), 15, "header, rule, atom, and close");
/// assert!(
///     tokens.needs_newline().iter().all(|flag| !flag),
///     "one literal needs no line break",
/// );
/// ```
#[must_use]
pub fn canonical_tokens(policy: &Policy) -> Tokens {
    let mut builder = Builder::new();
    builder.push_all(&tokens::HEADER);
    for rule in policy.rules() {
        builder.push_all(&tokens::RULE_OPEN);
        for (index, atom) in rule.atoms().iter().enumerate() {
            let parts = tokens::atom_tokens(*atom);
            for (part_index, token) in parts.into_iter().enumerate() {
                builder.push(token, index > 0 && part_index == 0);
            }
        }
        builder.push(tokens::RULE_CLOSE, false);
    }
    builder.finish()
}

/// Accumulates tokens and their gap flags.
struct Builder {
    /// The tokens rendered so far.
    bytes: Vec<&'static [u8]>,
    /// The gap flag for each token rendered so far.
    needs_newline: Vec<bool>,
}

impl Builder {
    /// An empty builder.
    const fn new() -> Self {
        Self {
            bytes: Vec::new(),
            needs_newline: Vec::new(),
        }
    }

    /// Append one token and its gap flag.
    fn push(&mut self, token: &'static [u8], needs_newline: bool) {
        self.bytes.push(token);
        self.needs_newline.push(needs_newline);
    }

    /// Append every token of `group`, each with a false gap flag.
    fn push_all(&mut self, group: &[&'static [u8]]) {
        for &token in group {
            self.push(token, false);
        }
    }

    /// Finish the token list.
    fn finish(self) -> Tokens {
        Tokens {
            bytes: self.bytes,
            needs_newline: self.needs_newline,
        }
    }
}
