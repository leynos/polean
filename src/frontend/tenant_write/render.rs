//! The canonical token renderer for an admitted policy.
//!
//! Rendering is total over `&Policy`: the IR's closed [`crate::ir::Atom`] enum means every
//! rule body names tokens from the compiled table, so no policy can fail to
//! render. The renderer emits the fixed header, then one rule group per rule
//! and one atom group per atom. The only gap constraint is that a body's second
//! and later literals begin after a line feed.

use super::tokens;
use crate::{frontend::recognizer::Group, ir::Policy};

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

/// The canonical tokens of one policy with the token groups that form its
/// constructs.
///
/// `groups` contains the package, import, and default-rule groups, then for
/// each rule its rule group followed by one atom group per atom. Every group
/// names inclusive token indices and the atoms of a rule sit inside the rule's
/// group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Layout {
    /// The canonical tokens and their line-feed flags.
    pub(super) tokens: Tokens,
    /// The token groups, in header, rule, and atom order.
    pub(super) groups: Vec<Group>,
}

/// The fixed header groups, in the order [`tokens::HEADER`] lays them out.
const PACKAGE_GROUP: Group = Group { first: 0, last: 1 };
/// The import group: the `import rego.v1` clause's two tokens.
const IMPORT_GROUP: Group = Group { first: 2, last: 3 };
/// The default-rule group: the `default allow := false` clause's four tokens.
const DEFAULT_GROUP: Group = Group { first: 4, last: 7 };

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
pub fn canonical_tokens(policy: &Policy) -> Tokens { canonical_layout(policy).tokens }

/// Render `policy` as tokens and the groups that name its constructs.
#[must_use]
pub(super) fn canonical_layout(policy: &Policy) -> Layout {
    let mut builder = Builder::new();
    builder.push_all(&tokens::HEADER);
    builder.push_group(PACKAGE_GROUP);
    builder.push_group(IMPORT_GROUP);
    builder.push_group(DEFAULT_GROUP);
    for rule in policy.rules() {
        let rule_first = builder.token_count();
        let rule_group_index = builder.group_count();
        builder.push_all(&tokens::RULE_OPEN);
        for (index, atom) in rule.atoms().iter().enumerate() {
            let atom_first = builder.token_count();
            let parts = tokens::atom_tokens(*atom);
            let atom_last = atom_first + parts.len() - 1;
            for (part_index, token) in parts.into_iter().enumerate() {
                builder.push(token, index > 0 && part_index == 0);
            }
            builder.push_group(Group {
                first: atom_first,
                last: atom_last,
            });
        }
        builder.push(tokens::RULE_CLOSE, false);
        let rule_last = builder.token_count() - 1;
        builder.insert_group(
            rule_group_index,
            Group {
                first: rule_first,
                last: rule_last,
            },
        );
    }
    builder.finish()
}

/// Accumulates tokens, their gap flags, and their construct groups.
struct Builder {
    /// The tokens rendered so far.
    bytes: Vec<&'static [u8]>,
    /// The gap flag for each token rendered so far.
    needs_newline: Vec<bool>,
    /// The groups rendered so far.
    groups: Vec<Group>,
}

impl Builder {
    /// An empty builder.
    const fn new() -> Self {
        Self {
            bytes: Vec::new(),
            needs_newline: Vec::new(),
            groups: Vec::new(),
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

    /// The number of tokens rendered so far.
    const fn token_count(&self) -> usize { self.bytes.len() }

    /// The number of groups recorded so far.
    const fn group_count(&self) -> usize { self.groups.len() }

    /// Append one group.
    fn push_group(&mut self, group: Group) { self.groups.push(group); }

    /// Insert one group at `index`.
    fn insert_group(&mut self, index: usize, group: Group) { self.groups.insert(index, group); }

    /// Finish the token list and layout.
    fn finish(self) -> Layout {
        Layout {
            tokens: Tokens {
                bytes: self.bytes,
                needs_newline: self.needs_newline,
            },
            groups: self.groups,
        }
    }
}
