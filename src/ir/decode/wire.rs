//! Classifying visitors for the IR decoder's typed pass.
//!
//! `serde_json` owns JSON syntax: escapes, unpaired surrogates, and trailing
//! content. This module owns the *classification* of what it parsed, so every
//! fault the profile names has its own closed variant and the documented
//! precedence is honoured.
//!
//! Values are classified rather than deserialized into typed structs. A typed
//! derive would report the first wrong type it met, which is not the first
//! fault in the documented order, and it would also call `visit_seq` for a
//! JSON array presented where a struct is expected. Classifying through
//! `deserialize_any` keeps the top level's "must be an object" rule explicit:
//! an array is a `NotAnObject` fault, not a silently accepted struct.
//!
//! # Escapes
//!
//! `serde_json` calls `visit_borrowed_str` exactly when a string taken from a
//! `&str` input needed no unescaping, and `visit_str` or `visit_string` when it
//! had to unescape. The profile's identifiers are fixed ASCII, so an escaped
//! spelling is refused rather than unescaped and compared.

use std::fmt;

use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::{DecodeError, Field, rebuild_policy, rebuild_rule};
use crate::{
    ir::{Atom, Policy},
    profile::PROFILE_ID,
};

/// What one JSON value turned out to be, as far as the decoder cares.
pub(super) enum Value {
    /// A string `serde_json` did not have to unescape.
    Plain(String),
    /// A string that needed unescaping, so its spelling is not the source's.
    Escaped,
    /// An array, with each element classified.
    Array(Vec<Self>),
    /// A number, a boolean, `null`, or an object.
    Other,
}

/// A seed that classifies one JSON value.
struct ValueSeed;

impl<'de> serde::de::DeserializeSeed<'de> for ValueSeed {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(ValueVisitor)
    }
}

/// The visitor that classifies one JSON value in place.
struct ValueVisitor;

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_borrowed_str<E: serde::de::Error>(self, text: &'de str) -> Result<Value, E> {
        Ok(Value::Plain(text.to_owned()))
    }

    fn visit_str<E: serde::de::Error>(self, _text: &str) -> Result<Value, E> { Ok(Value::Escaped) }

    fn visit_string<E: serde::de::Error>(self, _text: String) -> Result<Value, E> {
        Ok(Value::Escaped)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = sequence.next_element_seed(ValueSeed)? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        // An object where a scalar or a list is expected is classified as
        // `Other`; its contents are consumed so parsing can continue.
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Value::Other)
    }

    fn visit_bool<E: serde::de::Error>(self, _value: bool) -> Result<Value, E> { Ok(Value::Other) }

    fn visit_i64<E: serde::de::Error>(self, _value: i64) -> Result<Value, E> { Ok(Value::Other) }

    fn visit_u64<E: serde::de::Error>(self, _value: u64) -> Result<Value, E> { Ok(Value::Other) }

    fn visit_f64<E: serde::de::Error>(self, _value: f64) -> Result<Value, E> { Ok(Value::Other) }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> { Ok(Value::Other) }

    fn visit_none<E: serde::de::Error>(self) -> Result<Value, E> { Ok(Value::Other) }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(Self)
    }
}

/// A key, classified by whether `serde_json` had to unescape it.
enum Key {
    /// A key that needed no unescaping.
    Plain(String),
    /// A key that needed unescaping.
    Escaped,
}

/// A seed that classifies one object key.
struct KeySeed;

impl<'de> serde::de::DeserializeSeed<'de> for KeySeed {
    type Value = Key;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Key, D::Error> {
        deserializer.deserialize_str(KeyVisitor)
    }
}

/// The visitor that classifies one object key in place.
struct KeyVisitor;

impl<'de> Visitor<'de> for KeyVisitor {
    type Value = Key;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object key")
    }

    fn visit_borrowed_str<E: serde::de::Error>(self, text: &'de str) -> Result<Key, E> {
        Ok(Key::Plain(text.to_owned()))
    }

    fn visit_str<E: serde::de::Error>(self, _text: &str) -> Result<Key, E> { Ok(Key::Escaped) }

    fn visit_string<E: serde::de::Error>(self, _text: String) -> Result<Key, E> { Ok(Key::Escaped) }
}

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
            Key::Escaped => {
                self.note_fault(KeyFault::Escaped);
                // The value is consumed untyped: multiplicity and key faults
                // outrank the value's type, so reading it would be wasted and
                // could report a fault out of order.
                map.next_value::<IgnoredAny>()?;
                return Ok(());
            }
            Key::Plain(name) => FieldName::classify(&name),
        };
        match field {
            FieldName::Profile => {
                if self.profile.is_some() {
                    self.note_fault(KeyFault::Duplicate(Field::Profile));
                    map.next_value::<IgnoredAny>()?;
                } else {
                    self.profile = Some(map.next_value_seed(ValueSeed)?);
                }
            }
            FieldName::Rules => {
                if self.rules.is_some() {
                    self.note_fault(KeyFault::Duplicate(Field::Rules));
                    map.next_value::<IgnoredAny>()?;
                } else {
                    self.rules = Some(map.next_value_seed(ValueSeed)?);
                }
            }
            FieldName::Unknown => {
                self.note_fault(KeyFault::Unknown);
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(())
    }

    /// Record `fault` unless an earlier key fault already won.
    const fn note_fault(&mut self, fault: KeyFault) {
        if self.key_fault.is_none() {
            self.key_fault = Some(fault);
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
