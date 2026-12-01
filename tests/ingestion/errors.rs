//! Every error renders without echoing the input.
//!
//! The snapshot is reviewed rather than merely generated: it is the record that
//! no diagnostic quotes document text, which the profile requires so a message
//! cannot become a channel for attacker-chosen content.

use std::io;

use polean::{
    ir::{DecodeError, Field, JsonErrorClass, PolicyError, RuleError},
    source::SourceError,
};

/// One value of every error variant, in a fixed order.
fn every_error() -> Vec<String> {
    let mut rendered = Vec::new();
    let mut push = |text: String| rendered.push(text);

    push(SourceError::TooLarge { limit: 65_536 }.to_string());
    push(SourceError::InvalidUtf8 { valid_up_to: 10 }.to_string());
    push(SourceError::Nul { offset: 20 }.to_string());
    push(SourceError::Read(io::Error::other("attacker-chosen text")).to_string());

    push(RuleError::Empty.to_string());
    push(RuleError::TooManyAtoms { count: 17 }.to_string());
    push(PolicyError::TooManyRules { count: 17 }.to_string());

    push(DecodeError::TooLarge { limit: 65_536 }.to_string());
    push(DecodeError::InvalidUtf8 { valid_up_to: 3 }.to_string());
    push(
        DecodeError::Json {
            class: JsonErrorClass::Syntax,
            line: 1,
            column: 4,
        }
        .to_string(),
    );
    push(
        DecodeError::Json {
            class: JsonErrorClass::Eof,
            line: 2,
            column: 5,
        }
        .to_string(),
    );
    push(DecodeError::NotAnObject.to_string());
    push(DecodeError::EscapedText.to_string());
    push(DecodeError::DuplicateField(Field::Profile).to_string());
    push(DecodeError::DuplicateField(Field::Rules).to_string());
    push(DecodeError::UnknownField.to_string());
    push(DecodeError::MissingField(Field::Profile).to_string());
    push(DecodeError::MissingField(Field::Rules).to_string());
    push(DecodeError::ProfileNotString.to_string());
    push(DecodeError::WrongProfile.to_string());
    push(DecodeError::RulesNotArray.to_string());
    push(DecodeError::TooManyRules { count: 17 }.to_string());
    push(DecodeError::RuleNotArray { rule: 2 }.to_string());
    push(DecodeError::EmptyBody { rule: 3 }.to_string());
    push(DecodeError::TooManyAtoms { rule: 4, count: 17 }.to_string());
    push(
        DecodeError::AtomNotString {
            rule: 5,
            position: 6,
        }
        .to_string(),
    );
    push(
        DecodeError::UnknownAtom {
            rule: 7,
            position: 8,
        }
        .to_string(),
    );
    push(DecodeError::NonCanonical.to_string());

    rendered
}

#[test]
fn every_error_renders() {
    insta::assert_debug_snapshot!("every_error", every_error());
}

#[test]
fn no_error_quotes_the_reader() {
    for rendered in every_error() {
        assert!(
            !rendered.contains("attacker-chosen"),
            "a diagnostic must not echo input text: {rendered}"
        );
    }
}
