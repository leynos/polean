//! Unit tests for the renderer's layout groups (`INV-layout`) and the
//! sensitivity of the atom-span text check to a shifted layout group.

use super::{render, source_map};
use crate::{
    frontend::recognizer::{Group, recognize_with_spans},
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

/// Check one policy's layout groups and that the wrapper accepts them.
fn check_policy(atom_lists: &[Vec<Atom>]) {
    let policy = policy_of(atom_lists);
    let layout = render::canonical_layout(&policy);
    let groups = layout.groups.as_slice();
    let Some((header, rest)) = groups.split_at_checked(HEADER_GROUPS.len()) else {
        panic!("the layout has fewer than three header groups");
    };
    assert_eq!(header, HEADER_GROUPS.as_slice(), "the header groups");
    let mut index = 0;
    for (rule_index, rule) in policy.rules().iter().enumerate() {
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
        for pair in atom_groups.windows(2) {
            let Some(first) = pair.first() else {
                continue;
            };
            let Some(second) = pair.get(1) else {
                continue;
            };
            assert!(
                first.last < second.first,
                "sibling atom groups are ordered and disjoint"
            );
        }
        index += 1 + atom_count;
    }
    assert_eq!(index, rest.len(), "no group lies outside a rule");

    let tokens = layout.tokens.bytes();
    let flags = layout.tokens.needs_newline();
    let source = canonical_source(&tokens, flags);
    let result = recognize_with_spans(source.as_bytes(), &tokens, flags, groups);
    let Ok((offsets, pairs)) = result else {
        panic!("the wrapper must accept rendered tokens and groups: {result:?}");
    };
    assert_eq!(pairs.len(), groups.len(), "one pair per group");
    assert_eq!(offsets.len(), tokens.len(), "one offset per token");
    for (start, end) in pairs {
        assert!(
            source.get(start..=end.saturating_sub(1)).is_some(),
            "a derived span lies inside the generated source"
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

#[test]
fn a_shifted_layout_group_fails_the_atom_text_check() {
    let policy = policy_of(&[vec![Atom::SameTenant]]);
    let layout = render::canonical_layout(&policy);
    let tokens = layout.tokens.bytes();
    let flags = layout.tokens.needs_newline();
    let source = canonical_source(&tokens, flags);
    let original = match recognize_with_spans(source.as_bytes(), &tokens, flags, &layout.groups) {
        Ok((_, pairs)) => pairs,
        Err(error) => panic!("the unmodified layout must be accepted: {error:?}"),
    };
    let Some(map) = source_map::build(&source, &policy, &original) else {
        panic!("the unmodified layout must build a source map");
    };
    let atom = Atom::SameTenant;
    let expected = contract_text(atom);
    let Some(original_span) = map
        .rules()
        .first()
        .and_then(|rule| rule.atoms().first())
        .copied()
    else {
        panic!("the map must hold one atom span");
    };
    let Ok(start) = usize::try_from(original_span.start()) else {
        panic!("the span start fits a usize");
    };
    let Ok(end) = usize::try_from(original_span.end()) else {
        panic!("the span end fits a usize");
    };
    assert_eq!(
        collapse(source.get(start..end).unwrap_or_default()),
        expected,
        "the unmodified atom span spells the contract text"
    );

    let mut shifted = layout.groups.clone();
    if let Some(group) = shifted.get_mut(4) {
        group.first = group.first.saturating_add(1);
    }
    let shifted_pairs = match recognize_with_spans(source.as_bytes(), &tokens, flags, &shifted) {
        Ok((_, pairs)) => pairs,
        Err(error) => panic!("the shifted group is still well-formed: {error:?}"),
    };
    let Some(shifted_map) = source_map::build(&source, &policy, &shifted_pairs) else {
        panic!("the shifted layout must still build a map");
    };
    let Some(shifted_span) = shifted_map
        .rules()
        .first()
        .and_then(|rule| rule.atoms().first())
        .copied()
    else {
        panic!("the shifted map must hold one atom span");
    };
    let Ok(shifted_start) = usize::try_from(shifted_span.start()) else {
        panic!("the shifted start fits a usize");
    };
    let Ok(shifted_end) = usize::try_from(shifted_span.end()) else {
        panic!("the shifted end fits a usize");
    };
    assert_ne!(
        collapse(source.get(shifted_start..shifted_end).unwrap_or_default()),
        expected,
        "a one-byte layout shift must fail the atom text check"
    );
}
