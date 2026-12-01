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
pub(super) struct ValueSeed;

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
pub(super) enum Key {
    /// A key that needed no unescaping.
    Plain(String),
    /// A key that needed unescaping.
    Escaped,
}

/// A seed that classifies one object key.
pub(super) struct KeySeed;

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
