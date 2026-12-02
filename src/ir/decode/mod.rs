//! Strict decoding of a policy IR document.
//!
//! Two decoders share this module. [`Policy::from_json_slice`] accepts any JSON
//! layout: either key order, and any whitespace between tokens. It is what
//! reads the committed pretty-printed fixtures. [`Policy::from_canonical_bytes`]
//! additionally requires the input to be exactly the canonical form, and
//! returns [`DecodeError::NonCanonical`] for any other valid encoding. Evidence
//! paths (roadmap 4.1.x) must use the strict reader, because a lenient decoder
//! at a binding boundary would let one policy have many bundle digests.
//!
//! # What decoding establishes
//!
//! Only that the bytes have the profile's shape. It says nothing about whether a
//! Rego source produced them, whether a model claim holds, or whether a runtime
//! agrees. It is not admission.
//!
//! # Diagnostics
//!
//! No variant holds text from the document. `serde_json`'s own error is not
//! retained, because its message can quote the input, so a diagnostic would
//! become a channel for attacker-chosen content.
//!
//! # Precedence
//!
//! One deterministic answer per input keeps diagnostics and tests stable, so the
//! first applicable fault wins in this fixed order: size, UTF-8, JSON syntax, a
//! top-level value that is not an object, key faults in document order, missing
//! fields, the `profile` value, the `rules` value, then each rule and each atom
//! in order. A single typed pass cannot give that order, because `serde_json`
//! reports a wrong type where it meets it; the syntax is therefore settled in a
//! first pass and classified in a second.
//!
//! Two parser verdicts are reported as JSON faults even though they concern a
//! value rather than the document's grammar. An out-of-range number such as
//! `1e999` is refused while the pinned parser reads it, and nesting beyond the
//! parser's recursion limit is refused as it descends. Neither can be
//! classified by a typed pass, because no typed value is ever produced, and the
//! recursion limit is the guard that keeps a hostile document from exhausting
//! the stack. Both fail closed. D29 in the 2.1.1 `ExecPlan` records the
//! precedence refinement.

mod document;
mod wire;

#[cfg(test)]
mod edge_tests;

#[cfg(test)]
mod tests;

use std::{error::Error, fmt};

use serde_json::{error::Category, from_str};

use self::document::PolicyWire;
use super::{IR_DOCUMENT_BYTES_MAX, Policy, Rule};
use crate::profile::{BODY_ATOMS_MAX, RULES_MAX};

/// The kind of JSON fault, without the text `serde_json` would quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonErrorClass {
    /// The document is not well-formed JSON, or carries trailing content.
    Syntax,
    /// The document ended before the JSON value did.
    Eof,
}

impl fmt::Display for JsonErrorClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax => write!(formatter, "malformed"),
            Self::Eof => write!(formatter, "truncated"),
        }
    }
}

/// One of the two fields the profile document must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The profile identifier.
    Profile,
    /// The rule list.
    Rules,
}

impl fmt::Display for Field {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Profile => write!(formatter, "profile"),
            Self::Rules => write!(formatter, "rules"),
        }
    }
}

/// Why bytes are not a policy.
///
/// The variants name the fault and its position; none holds text from the
/// document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The document holds more bytes than the profile allows.
    TooLarge {
        /// The inclusive limit, which is [`IR_DOCUMENT_BYTES_MAX`].
        limit: usize,
    },
    /// The document is not well-formed UTF-8.
    InvalidUtf8 {
        /// The length of the longest prefix that is valid UTF-8.
        valid_up_to: usize,
    },
    /// The document is not well-formed JSON.
    Json {
        /// Whether the document was malformed or truncated.
        class: JsonErrorClass,
        /// The line `serde_json` stopped on.
        line: usize,
        /// The column `serde_json` stopped on.
        column: usize,
    },
    /// The top-level value is not an object.
    NotAnObject,
    /// A key, the profile, or an atom was written with a JSON escape.
    EscapedText,
    /// A field appeared more than once.
    DuplicateField(Field),
    /// The object held a key the profile does not define.
    UnknownField,
    /// A required field was absent.
    MissingField(Field),
    /// `profile` was present but not a string.
    ProfileNotString,
    /// `profile` is a string but not this profile's identifier.
    WrongProfile,
    /// `rules` was present but not an array.
    RulesNotArray,
    /// The rule list held more rules than the profile allows.
    TooManyRules {
        /// The number of rules the document held.
        count: usize,
    },
    /// A rule was not an array.
    RuleNotArray {
        /// The rule's position in the list, counting from zero.
        rule: usize,
    },
    /// A rule body held no atoms.
    EmptyBody {
        /// The rule's position in the list, counting from zero.
        rule: usize,
    },
    /// A rule body held more atoms than the profile allows.
    TooManyAtoms {
        /// The rule's position in the list, counting from zero.
        rule: usize,
        /// The number of atoms the body held.
        count: usize,
    },
    /// An atom was not a string.
    AtomNotString {
        /// The rule's position in the list, counting from zero.
        rule: usize,
        /// The atom's position in the body, counting from zero.
        position: usize,
    },
    /// An atom named a value outside the six the profile fixes.
    UnknownAtom {
        /// The rule's position in the list, counting from zero.
        rule: usize,
        /// The atom's position in the body, counting from zero.
        position: usize,
    },
    /// The bytes decode to a policy but are not its canonical encoding.
    NonCanonical,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { limit } => {
                write!(
                    formatter,
                    "the policy document exceeds the {limit}-byte limit"
                )
            }
            Self::InvalidUtf8 { valid_up_to } => write!(
                formatter,
                "the policy document is not valid UTF-8: the first invalid byte is at offset \
                 {valid_up_to}"
            ),
            Self::Json {
                class,
                line,
                column,
            } => write!(
                formatter,
                "the policy document is {class} JSON at line {line}, column {column}"
            ),
            Self::NotAnObject => write!(formatter, "the policy document is not a JSON object"),
            Self::EscapedText => write!(
                formatter,
                "a key, the profile, or an atom was written with a JSON escape"
            ),
            Self::DuplicateField(field) => {
                write!(formatter, "the `{field}` field appears more than once")
            }
            Self::UnknownField => write!(
                formatter,
                "the policy document has a field the profile does not define"
            ),
            Self::MissingField(field) => write!(formatter, "the `{field}` field is required"),
            Self::ProfileNotString => write!(formatter, "the `profile` field is not a string"),
            Self::WrongProfile => write!(formatter, "the `profile` field names another profile"),
            Self::RulesNotArray => write!(formatter, "the `rules` field is not an array"),
            Self::TooManyRules { count } => write!(
                formatter,
                "the policy holds {count} rules, over the {RULES_MAX} the profile allows"
            ),
            Self::RuleNotArray { rule } => write!(formatter, "rule {rule} is not an array"),
            Self::EmptyBody { rule } => write!(formatter, "rule {rule} has an empty body"),
            Self::TooManyAtoms { rule, count } => write!(
                formatter,
                "rule {rule} holds {count} atoms, over the {BODY_ATOMS_MAX} the profile allows"
            ),
            Self::AtomNotString { rule, position } => {
                write!(
                    formatter,
                    "the atom at rule {rule}, position {position} is not a string"
                )
            }
            Self::UnknownAtom { rule, position } => write!(
                formatter,
                "the atom at rule {rule}, position {position} is not one of the profile's six"
            ),
            Self::NonCanonical => {
                write!(formatter, "the policy document is not in canonical form")
            }
        }
    }
}

impl Error for DecodeError {}

impl Policy {
    /// Decode a policy from `bytes`, accepting any JSON layout.
    ///
    /// # Errors
    ///
    /// Returns the first applicable [`DecodeError`] in the order this module
    /// documents.
    ///
    /// # Examples
    ///
    /// ```
    /// use polean::ir::{Atom, Policy, Rule};
    ///
    /// let document = br#"{
    ///   "profile": "polean.tenant-write.v0",
    ///   "rules": [["same_tenant", "write_action"]]
    /// }"#;
    ///
    /// let policy = Policy::from_json_slice(document).expect("the document is well formed");
    /// assert_eq!(
    ///     policy.rules().first(),
    ///     Some(&Rule::new(vec![Atom::SameTenant, Atom::WriteAction]).expect("two atoms fit"))
    /// );
    /// ```
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, DecodeError> {
        let text = checked_text(bytes)?;
        // Settle the syntax first, so a later type fault cannot be reported
        // ahead of a syntax fault that appears later in the document.
        from_str::<serde::de::IgnoredAny>(text).map_err(|error| json_error(&error))?;
        from_str::<PolicyWire>(text)
            .map_err(|error| json_error(&error))?
            .into_policy()
    }

    /// Decode a policy that must be in canonical form.
    ///
    /// # Errors
    ///
    /// Returns what [`Policy::from_json_slice`] would, and
    /// [`DecodeError::NonCanonical`] when the bytes decode to a well-formed
    /// policy but are not that policy's canonical encoding.
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, DecodeError> {
        let policy = Self::from_json_slice(bytes)?;
        if policy.to_canonical_bytes().as_bytes() == bytes {
            Ok(policy)
        } else {
            Err(DecodeError::NonCanonical)
        }
    }
}

/// The document as text, after the size and encoding checks.
fn checked_text(bytes: &[u8]) -> Result<&str, DecodeError> {
    if bytes.len() > IR_DOCUMENT_BYTES_MAX {
        return Err(DecodeError::TooLarge {
            limit: IR_DOCUMENT_BYTES_MAX,
        });
    }
    std::str::from_utf8(bytes).map_err(|error| DecodeError::InvalidUtf8 {
        valid_up_to: error.valid_up_to(),
    })
}

/// The decoder's classification of a `serde_json` fault.
///
/// `Data` and `Io` cannot arise from an `IgnoredAny` pass over a `&str`: the
/// first needs a typed deserialization, which this pass does not perform, and
/// the second needs a reader. Both map to `Syntax` so the mapping is total
/// without an unreachable arm.
fn json_error(error: &serde_json::Error) -> DecodeError {
    let class = match error.classify() {
        Category::Eof => JsonErrorClass::Eof,
        Category::Io | Category::Syntax | Category::Data => JsonErrorClass::Syntax,
    };
    DecodeError::Json {
        class,
        line: error.line(),
        column: error.column(),
    }
}

/// Rebuild a [`Rule`] whose bounds the decoder has already checked.
///
/// The constructor cannot fail after those checks; mapping its error keeps the
/// invariant explicit rather than asserting it.
pub(crate) fn rebuild_rule(atoms: Vec<super::Atom>, rule: usize) -> Result<Rule, DecodeError> {
    Rule::new(atoms).map_err(|error| match error {
        super::RuleError::Empty => DecodeError::EmptyBody { rule },
        super::RuleError::TooManyAtoms { count } => DecodeError::TooManyAtoms { rule, count },
    })
}

/// Rebuild a [`Policy`] whose bounds the decoder has already checked.
pub(crate) fn rebuild_policy(rules: Vec<Rule>) -> Result<Policy, DecodeError> {
    Policy::new(rules).map_err(|error| match error {
        super::PolicyError::TooManyRules { count } => DecodeError::TooManyRules { count },
    })
}
