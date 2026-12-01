//! The top-level policy document: its keys, values, and validation.
//!
//! The classifying primitives live in [`super::wire`]. This module records what
//! the top-level object held and turns it into a [`Policy`] in the decoder's
//! documented precedence. Splitting it out keeps each file inside the module
//! length limit and separates "what did the parser see" from "is it a policy".

use std::fmt;

use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::{
    DecodeError,
    Field,
    rebuild_policy,
    rebuild_rule,
    wire::{Key, KeySeed, Value, ValueSeed},
};
use crate::{
    ir::{Atom, Policy},
    profile::PROFILE_ID,
};

/// A fault found in a key, recorded in document order.
#[derive(Clone, Copy)]
enum KeyFault {
    /// The key needed unescaping.
    Escaped,
    /// The key named a field already seen.
    Duplicate(Field),
    /// The key is not one the profile defines.
    Unknown,
}

impl KeyFault {
    /// The error this fault becomes once no earlier fault has won.
    const fn into_error(self) -> DecodeError {
        match self {
            Self::Escaped => DecodeError::EscapedText,
            Self::Duplicate(field) => DecodeError::DuplicateField(field),
            Self::Unknown => DecodeError::UnknownField,
        }
    }
}

/// What the top-level object held, still to be validated.
pub(super) struct PolicyWire {
    /// Whether the top-level value was something other than an object.
    ///
    /// This outranks every key fault, because a non-object has no keys to
    /// fault on.
    not_object: bool,
    /// The first key fault in document order, if one was found.
    key_fault: Option<KeyFault>,
    /// The `profile` value, if the key was present.
    profile: Option<Value>,
    /// The `rules` value, if the key was present.
    rules: Option<Value>,
}

impl<'de> serde::Deserialize<'de> for PolicyWire {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(PolicyVisitor)
    }
}

/// The visitor that reads the top-level object.
struct PolicyVisitor;

impl<'de> Visitor<'de> for PolicyVisitor {
    type Value = PolicyWire;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a policy object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<PolicyWire, A::Error> {
        let mut wire = PolicyWire {
            not_object: false,
            key_fault: None,
            profile: None,
            rules: None,
        };
        while let Some(key) = map.next_key_seed(KeySeed)? {
            wire.absorb(key, &mut map)?;
        }
        Ok(wire)
    }

    fn visit_bool<E: serde::de::Error>(self, _value: bool) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_i64<E: serde::de::Error>(self, _value: i64) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_u64<E: serde::de::Error>(self, _value: u64) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_f64<E: serde::de::Error>(self, _value: f64) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_str<E: serde::de::Error>(self, _text: &str) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_borrowed_str<E: serde::de::Error>(self, _text: &'de str) -> Result<PolicyWire, E> {
        Ok(PolicyWire::not_an_object())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<PolicyWire, A::Error> {
        // An array cannot stand in for the object. Consume it so the parse
        // completes, then report the shape fault.
        while sequence.next_element::<IgnoredAny>()?.is_some() {}
        Ok(PolicyWire::not_an_object())
    }
}

impl PolicyWire {
    /// A wire value for a top-level that is not an object.
    const fn not_an_object() -> Self {
        Self {
            not_object: true,
            key_fault: None,
            profile: None,
            rules: None,
        }
    }

    /// Record one key and its value.
    fn absorb<'de, A: MapAccess<'de>>(&mut self, key: Key, map: &mut A) -> Result<(), A::Error> {
        let field = match key {
            // A key fault outranks every value fault, so the value is consumed
            // untyped: reading it could report a fault out of order.
            Key::Escaped => return skip(map, &mut self.key_fault, KeyFault::Escaped),
            Key::Plain(name) => FieldName::classify(&name),
        };
        match field {
            FieldName::Profile => read(map, &mut self.key_fault, &mut self.profile, Field::Profile),
            FieldName::Rules => read(map, &mut self.key_fault, &mut self.rules, Field::Rules),
            FieldName::Unknown => skip(map, &mut self.key_fault, KeyFault::Unknown),
        }
    }

    /// Validate the recorded values into a policy, in the documented order.
    pub(super) fn into_policy(self) -> Result<Policy, DecodeError> {
        if self.not_object {
            return Err(DecodeError::NotAnObject);
        }
        if let Some(fault) = self.key_fault {
            return Err(fault.into_error());
        }
        let profile = self
            .profile
            .ok_or(DecodeError::MissingField(Field::Profile))?;
        let rules = self.rules.ok_or(DecodeError::MissingField(Field::Rules))?;
        check_profile(profile)?;
        let built = check_rules(rules)?;
        rebuild_policy(built)
    }
}

/// Record `fault` unless an earlier key fault already won.
const fn note(faults: &mut Option<KeyFault>, fault: KeyFault) {
    if faults.is_none() {
        *faults = Some(fault);
    }
}

/// Record `fault` and consume the key's value untyped.
fn skip<'de, A: MapAccess<'de>>(
    map: &mut A,
    faults: &mut Option<KeyFault>,
    fault: KeyFault,
) -> Result<(), A::Error> {
    note(faults, fault);
    map.next_value::<IgnoredAny>()?;
    Ok(())
}

/// Read `field`'s value, or record a duplicate and consume it untyped.
fn read<'de, A: MapAccess<'de>>(
    map: &mut A,
    faults: &mut Option<KeyFault>,
    slot: &mut Option<Value>,
    field: Field,
) -> Result<(), A::Error> {
    if slot.is_some() {
        return skip(map, faults, KeyFault::Duplicate(field));
    }
    *slot = Some(map.next_value_seed(ValueSeed)?);
    Ok(())
}

/// A key's meaning to the profile.
enum FieldName {
    /// The `profile` key.
    Profile,
    /// The `rules` key.
    Rules,
    /// Any other key.
    Unknown,
}

impl FieldName {
    /// Classify a key that needed no unescaping.
    fn classify(name: &str) -> Self {
        match name {
            "profile" => Self::Profile,
            "rules" => Self::Rules,
            _ => Self::Unknown,
        }
    }
}

/// Check the `profile` value against the profile identifier.
fn check_profile(value: Value) -> Result<(), DecodeError> {
    match value {
        Value::Plain(text) if text == PROFILE_ID => Ok(()),
        Value::Plain(_) => Err(DecodeError::WrongProfile),
        Value::Escaped => Err(DecodeError::EscapedText),
        Value::Array(_) | Value::Other => Err(DecodeError::ProfileNotString),
    }
}

/// Check the `rules` value and build the rule list.
fn check_rules(value: Value) -> Result<Vec<crate::ir::Rule>, DecodeError> {
    let items = match value {
        Value::Array(items) => items,
        Value::Plain(_) | Value::Escaped | Value::Other => {
            return Err(DecodeError::RulesNotArray);
        }
    };
    if items.len() > crate::profile::RULES_MAX {
        return Err(DecodeError::TooManyRules { count: items.len() });
    }
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| check_rule(index, item))
        .collect()
}

/// Check one rule's value and build it.
fn check_rule(index: usize, value: Value) -> Result<crate::ir::Rule, DecodeError> {
    let items = match value {
        Value::Array(items) => items,
        Value::Plain(_) | Value::Escaped | Value::Other => {
            return Err(DecodeError::RuleNotArray { rule: index });
        }
    };
    if items.is_empty() {
        return Err(DecodeError::EmptyBody { rule: index });
    }
    if items.len() > crate::profile::BODY_ATOMS_MAX {
        return Err(DecodeError::TooManyAtoms {
            rule: index,
            count: items.len(),
        });
    }
    let atoms = items
        .into_iter()
        .enumerate()
        .map(|(position, item)| check_atom(index, position, item))
        .collect::<Result<Vec<_>, _>>()?;
    rebuild_rule(atoms, index)
}

/// Check one atom's value and resolve it to an [`Atom`].
fn check_atom(rule: usize, position: usize, value: Value) -> Result<Atom, DecodeError> {
    match value {
        Value::Plain(name) => Atom::ALL
            .iter()
            .copied()
            .find(|atom| atom.name_str() == name)
            .ok_or(DecodeError::UnknownAtom { rule, position }),
        Value::Escaped => Err(DecodeError::EscapedText),
        Value::Array(_) | Value::Other => Err(DecodeError::AtomNotString { rule, position }),
    }
}
