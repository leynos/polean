//! Unit tests for the renderer's layout groups (`INV-layout`) and the
//! sensitivity of the atom-span text check to a shifted layout group.

use super::{render, source_map};
use crate::{
    frontend::{
        recognizer::{Group, recognize_with_spans},
        span::ByteSpan,
    },
    ir::{Atom, Policy, Rule},
};

/// The fixed header groups every policy has.
const HEADER_GROUPS: [Group; 3] = [
    Group { first: 0, last: 1 },
    Group { first: 2, last: 3 },
    Group { first: 4, last: 7 },
];

/// Build a policy from the given rule atom lists.
fn policy_of(rules: &[Vec<Atom>]) -> Policy {
    let built: Vec<Rule> = rules
        .iter()
        .map(|atoms| match Rule::new(atoms.clone()) {
            Ok(rule) => rule,
            Err(error) => panic!("the test rule is outside the profile: {error}"),
        })
        .collect();
    match Policy::new(built) {
        Ok(policy) => policy,
        Err(error) => panic!("the test policy is outside the profile: {error}"),
    }
}

/// The canonical source for tokens and flags, using spaces and required line
/// feeds as trivia.
fn canonical_source(tokens: &[&[u8]], flags: &[bool]) -> String {
    let mut out = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 {
            out.push(if flags.get(index).copied().unwrap_or(false) {
                '\n'
            } else {
                ' '
            });
        }
        let text = match std::str::from_utf8(token) {
            Ok(text) => text,
            Err(error) => panic!("a canonical token must be UTF-8: {error}"),
        };
        out.push_str(text);
    }
    out
}

/// One policy's rendered layout, tokens, and source text.
struct Rendered {
    /// The canonical tokens and groups.
    layout: render::Layout,
    /// The token bytes in canonical order.
    tokens: Vec<&'static [u8]>,
    /// The source assembled from the tokens and their gaps.
    source: String,
}

impl Rendered {
    /// Render `policy` into its source and layout.
    fn new(policy: &Policy) -> Self {
        let layout = render::canonical_layout(policy);
        let tokens = layout.tokens.bytes();
        let source = canonical_source(&tokens, layout.tokens.needs_newline());
        Self {
            layout,
            tokens,
            source,
        }
    }

    /// The layout groups in canonical order.
    fn groups(&self) -> &[Group] { &self.layout.groups }

    /// Recognise the rendered source under `groups` and return its span pairs.
    fn pairs(&self, groups: &[Group]) -> Vec<(usize, usize)> {
        match recognize_with_spans(
            self.source.as_bytes(),
            &self.tokens,
            self.layout.tokens.needs_newline(),
            groups,
        ) {
            Ok((offsets, pairs)) => {
                assert_eq!(offsets.len(), self.tokens.len(), "one offset per token");
                pairs
            }
            Err(error) => panic!("the layout must be recognised: {error:?}"),
        }
    }
}

/// Build the source map for `policy` from `pairs`.
fn source_map_of(
    rendered: &Rendered,
    policy: &Policy,
    pairs: &[(usize, usize)],
) -> source_map::SourceMap {
    let Some(map) = source_map::build(&rendered.source, policy, pairs) else {
        panic!("the layout must build a source map");
    };
    map
}

/// Convert a checked span to platform offsets.
fn span_bounds(span: ByteSpan) -> (usize, usize) {
    let Ok(start) = usize::try_from(span.start()) else {
        panic!("the span start must fit a usize");
    };
    let Ok(end) = usize::try_from(span.end()) else {
        panic!("the span end must fit a usize");
    };
    (start, end)
}

/// Check one policy's layout groups and that the wrapper accepts them.
fn check_policy(atom_lists: &[Vec<Atom>]) {
    let policy = policy_of(atom_lists);
    let rendered = Rendered::new(&policy);
    check_groups(rendered.groups(), &policy);
    let pairs = rendered.pairs(rendered.groups());
    assert_eq!(pairs.len(), rendered.groups().len(), "one pair per group");
    for &(start, end) in &pairs {
        assert!(
            rendered.source.get(start..=end.saturating_sub(1)).is_some(),
            "a derived span lies inside the generated source"
        );
    }
}

/// Check the observed layout groups against `policy`.
fn check_groups(groups: &[Group], policy: &Policy) {
    let Some((header, rest)) = groups.split_at_checked(HEADER_GROUPS.len()) else {
        panic!("the layout has fewer than three header groups");
    };
    assert_eq!(header, HEADER_GROUPS.as_slice(), "the header groups");
    let mut index = 0;
    for (rule_index, rule) in policy.rules().iter().enumerate() {
        index = check_rule_groups(rest, index, rule_index, rule);
    }
    assert_eq!(index, rest.len(), "no group lies outside a rule");
}

/// Check one rule's group and atom groups, returning the next group index.
fn check_rule_groups(rest: &[Group], index: usize, rule_index: usize, rule: &Rule) -> usize {
    let Some(rule_group) = rest.get(index) else {
        panic!("rule {rule_index} has no rule group");
    };
    let atom_count = rule.atoms().len();
    assert!(
        rule_group.first < rule_group.last,
        "rule {rule_index} spans more than one token"
    );
    let Some(atom_groups) = rest.get(index + 1..index + 1 + atom_count) else {
        panic!("rule {rule_index} has too few atom groups");
    };
    check_atom_groups(atom_groups, rule_group, rule_index);
    index + 1 + atom_count
}

/// Check a rule's atom groups nest inside it and stay ordered.
fn check_atom_groups(atom_groups: &[Group], rule_group: &Group, rule_index: usize) {
    for (atom_index, atom_group) in atom_groups.iter().enumerate() {
        assert!(
            rule_group.first <= atom_group.first && atom_group.last <= rule_group.last,
            "rule {rule_index} atom {atom_index} is inside its rule group"
        );
        assert!(
            atom_group.first < atom_group.last,
            "an atom group spans its three tokens"
        );
    }
    for (first, second) in atom_groups.iter().zip(atom_groups.iter().skip(1)) {
        assert!(
            first.last < second.first,
            "sibling atom groups are ordered and disjoint"
        );
    }
}

#[test]
fn layout_groups_are_ordered_and_nested_for_representative_policies() {
    check_policy(&[]);
    for atom_count in 1..=3 {
        let atoms: Vec<Atom> = Atom::ALL.iter().copied().take(atom_count).collect();
        check_policy(std::slice::from_ref(&atoms));
        check_policy(&[atoms.clone(), atoms]);
    }
    let all_atoms = vec![Atom::ALL.to_vec(), vec![Atom::SameTenant; 16]];
    check_policy(&all_atoms);
}

/// The contract atom text for `atom`, read from `contracts/profile.json`.
fn contract_text(atom: Atom) -> String {
    let value: serde_json::Value =
        match serde_json::from_str(include_str!("../../../contracts/profile.json")) {
            Ok(value) => value,
            Err(error) => panic!("the contract must parse: {error}"),
        };
    let Some(text) = value
        .get("atoms")
        .and_then(|atoms| atoms.get(atom.name_str()))
        .and_then(serde_json::Value::as_str)
    else {
        panic!("the contract names atom {}", atom.name_str());
    };
    text.to_owned()
}

/// Collapse runs of spaces and tabs in `text` to one space.
fn collapse(text: &str) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' {
            if !in_run {
                out.push(' ');
                in_run = true;
            }
        } else {
            out.push(ch);
            in_run = false;
        }
    }
    out
}

/// The collapsed first atom text of `map` in its rendered source.
fn atom_text(rendered: &Rendered, map: &source_map::SourceMap) -> String {
    let Some(rule) = map.rules().first() else {
        panic!("the map must hold one rule");
    };
    let Some(span) = rule.atoms().first().copied() else {
        panic!("the map must hold one atom span");
    };
    let (start, end) = span_bounds(span);
    collapse(rendered.source.get(start..end).unwrap_or_default())
}

#[test]
fn a_shifted_layout_group_fails_the_atom_text_check() {
    let policy = policy_of(&[vec![Atom::SameTenant]]);
    let rendered = Rendered::new(&policy);
    let map = source_map_of(&rendered, &policy, &rendered.pairs(rendered.groups()));
    let expected = contract_text(Atom::SameTenant);
    assert_eq!(
        atom_text(&rendered, &map),
        expected,
        "the unmodified atom span spells the contract text"
    );

    let mut shifted = rendered.groups().to_vec();
    let Some(group) = shifted.get_mut(4) else {
        panic!("the layout must hold the first atom group");
    };
    group.first = group.first.saturating_add(1);
    let shifted_map = source_map_of(&rendered, &policy, &rendered.pairs(&shifted));
    assert_ne!(
        atom_text(&rendered, &shifted_map),
        expected,
        "a one-byte layout shift must fail the atom text check"
    );
}
