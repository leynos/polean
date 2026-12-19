//! The diagnostic source map of an admitted policy.
//!
//! A [`SourceMap`] holds the byte span of the package clause, the import, the
//! default rule, and each rule and atom of an admitted policy. It is a
//! sidecar: it aligns with [`crate::ir::Policy`] by position, but neither type
//! refers to the other, and a policy cannot be changed through its spans.
//!
//! The spans come from the verified recognizer's token offsets, not from the
//! pinned frontend's AST spans. A span that would not fit a [`ByteSpan`] is
//! refused by [`build`], which the pipeline reports as an internal
//! inconsistency.

use crate::{frontend::span::ByteSpan, ir::Policy};

/// A rule's source span and the spans of its atoms.
///
/// The `atoms` slice aligns by position with the rule's literals: the span at
/// index `i` covers the comparison of atom `i`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleMap {
    /// The span of the rule, from its head through its closing brace.
    span: ByteSpan,
    /// One span per atom, in rule order.
    atoms: Vec<ByteSpan>,
}

impl RuleMap {
    /// The span of the rule, from its head through its closing brace.
    #[must_use]
    pub const fn span(&self) -> ByteSpan { self.span }

    /// The span of each atom, in rule order.
    #[must_use]
    pub fn atoms(&self) -> &[ByteSpan] { &self.atoms }
}

/// The source map of an admitted policy.
///
/// The map aligns by position with [`crate::ir::Policy::rules`] and each
/// rule's `atoms()`. It holds spans only, never source text, and is not part
/// of the policy IR.
///
/// # Examples
///
/// ```
/// use polean::{
///     frontend::tenant_write::admit,
///     source::PolicySource,
/// };
///
/// let source = PolicySource::from_bytes(
///     b"package authz\n\nimport rego.v1\n\ndefault allow := false\n\nallow if {\n\tinput.action == \"write\"\n}\n"
///         .to_vec(),
/// )
/// .expect("the source ingests");
/// let admitted = admit(&source).expect("the source is admitted");
/// let map = admitted.source_map();
/// assert!(!map.package().is_empty(), "the package clause has a span");
/// assert_eq!(map.rules().len(), admitted.policy().rules().len());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceMap {
    /// The span of the package clause.
    package: ByteSpan,
    /// The span of the import clause.
    import: ByteSpan,
    /// The span of the default rule.
    default_rule: ByteSpan,
    /// One map per non-default rule, in policy order.
    rules: Vec<RuleMap>,
}

impl SourceMap {
    /// The span of the package clause.
    #[must_use]
    pub const fn package(&self) -> ByteSpan { self.package }

    /// The span of the import clause.
    #[must_use]
    pub const fn import(&self) -> ByteSpan { self.import }

    /// The span of the default rule.
    #[must_use]
    pub const fn default_rule(&self) -> ByteSpan { self.default_rule }

    /// The rule maps, in policy order.
    #[must_use]
    pub fn rules(&self) -> &[RuleMap] { &self.rules }
}

/// Build the source map of `policy` from the recognizer's group spans.
///
/// `pairs` must hold one `(start, end)` pair per layout group, in the layout's
/// order. Returns `None` when the number of pairs does not match the policy or
/// when any pair does not narrow to a checked [`ByteSpan`], which the pipeline
/// reports as an internal inconsistency.
#[must_use]
pub(super) fn build(source: &str, policy: &Policy, pairs: &[(usize, usize)]) -> Option<SourceMap> {
    let expected = 3 + policy
        .rules()
        .iter()
        .map(|rule| rule.atoms().len() + 1)
        .sum::<usize>();
    if pairs.len() != expected {
        return None;
    }
    let mut spans = Vec::with_capacity(pairs.len());
    for &(start, end) in pairs {
        spans.push(ByteSpan::checked(source, start, end)?);
    }
    let mut cursor = spans.iter().copied();
    let package = cursor.next()?;
    let import = cursor.next()?;
    let default_rule = cursor.next()?;
    let mut rules = Vec::with_capacity(policy.rules().len());
    for rule in policy.rules() {
        let span = cursor.next()?;
        let mut atoms = Vec::with_capacity(rule.atoms().len());
        for _ in rule.atoms() {
            atoms.push(cursor.next()?);
        }
        rules.push(RuleMap { span, atoms });
    }
    Some(SourceMap {
        package,
        import,
        default_rule,
        rules,
    })
}
