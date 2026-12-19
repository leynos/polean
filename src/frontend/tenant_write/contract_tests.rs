//! Contract tests tying the compiled tables to `contracts/profile.json`
//! (`INV-tables`).
//!
//! The contract file is read at compile time, so the test needs no I/O. Each
//! test derives its expected text with its own printer and compares it with the
//! contract and with the compiled tables.

use super::{
    atoms::{Shape, TABLE},
    tokens,
};
use crate::ir::Atom;

/// The contract file, parsed as JSON.
fn contract() -> serde_json::Value {
    match serde_json::from_str(include_str!("../../../contracts/profile.json")) {
        Ok(value) => value,
        Err(error) => panic!("the contract must parse: {error}"),
    }
}

/// A string field of `object`.
fn field<'a>(object: &'a serde_json::Value, name: &str) -> &'a str {
    let Some(value) = object.get(name).and_then(serde_json::Value::as_str) else {
        panic!("the contract has string field {name}");
    };
    value
}

/// The contract's atom text for `atom`.
fn contract_atom_text(contract: &serde_json::Value, atom: Atom) -> String {
    let Some(text) = contract
        .get("atoms")
        .and_then(|atoms| atoms.get(atom.name_str()))
        .and_then(serde_json::Value::as_str)
    else {
        panic!("the contract names atom {}", atom.name_str());
    };
    text.to_owned()
}

#[test]
fn header_constants_equal_the_contract() {
    let contract = contract();
    assert_eq!(
        tokens::PACKAGE,
        field(&contract, "package"),
        "the package constant equals the contract's package"
    );
    assert_eq!(
        tokens::IMPORT,
        field(&contract, "import"),
        "the import constant equals the contract's import"
    );
    assert_eq!(
        tokens::RULE_NAME,
        "allow",
        "the rule name is the entrypoint's rule"
    );
    assert_eq!(
        field(&contract, "entrypoint"),
        format!("data.{}.{}", tokens::PACKAGE, tokens::RULE_NAME),
        "the entrypoint names the profile's package and rule"
    );
    assert_eq!(
        Some(tokens::DEFAULT),
        contract.get("default").and_then(serde_json::Value::as_bool),
        "the default constant equals the contract's default"
    );
    assert_eq!(
        field(&contract, "rego_language"),
        "v1",
        "the profile is Rego v1"
    );
}

#[test]
fn token_table_matches_the_contract_atom_text() {
    let contract = contract();
    for atom in Atom::ALL {
        let rendered: Vec<String> = tokens::atom_tokens(atom)
            .iter()
            .map(|token| match String::from_utf8(token.to_vec()) {
                Ok(text) => text,
                Err(error) => panic!("token is not UTF-8: {error}"),
            })
            .collect();
        let joined = rendered.join(" ");
        assert_eq!(
            joined,
            contract_atom_text(&contract, atom),
            "the token table spells {} as the contract does",
            atom.name_str()
        );
    }
}

/// Render one shape with the test's own printer.
fn render_shape(shape: Shape) -> String {
    match shape {
        Shape::Ref { root, path } => {
            let mut text = root.to_owned();
            for segment in path {
                text.push('.');
                text.push_str(segment);
            }
            text
        }
        Shape::String(value) => format!("\"{value}\""),
        Shape::Bool(value) => value.to_string(),
    }
}

#[test]
fn operand_shape_table_matches_the_contract_atom_text() {
    let contract = contract();
    for entry in TABLE {
        let rendered = format!(
            "{} == {}",
            render_shape(entry.left),
            render_shape(entry.right)
        );
        assert_eq!(
            rendered,
            contract_atom_text(&contract, entry.atom),
            "the operand-shape table renders {} as the contract does",
            entry.atom.name_str()
        );
    }
}

#[test]
fn the_two_atom_tables_agree() {
    assert_eq!(
        TABLE.len(),
        Atom::ALL.len(),
        "the shape table names every atom once"
    );
    for atom in Atom::ALL {
        let Some(entry) = TABLE.iter().find(|entry| entry.atom == atom) else {
            panic!("the shape table names {}", atom.name_str());
        };
        let rendered = format!(
            "{} == {}",
            render_shape(entry.left),
            render_shape(entry.right)
        );
        let tokens: Vec<String> = tokens::atom_tokens(atom)
            .iter()
            .map(|token| match String::from_utf8(token.to_vec()) {
                Ok(text) => text,
                Err(error) => panic!("token is not UTF-8: {error}"),
            })
            .collect();
        assert_eq!(
            tokens.join(" "),
            rendered,
            "the two tables agree on {}",
            atom.name_str()
        );
    }
}
