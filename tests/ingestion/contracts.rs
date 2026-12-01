//! The profile constants agree with the machine-readable contracts.
//!
//! `contracts/profile.json` is the authority for the profile identifier and the
//! size and rule bounds; `contracts/policy.schema.json` is the authority for the
//! atom names and order. A constant that drifts from either would make the
//! library enforce a bound the profile does not state, so each comparison names
//! the field it reads and a missing field is a failure rather than a default.

use polean::profile::{
    BODY_ATOMS_MAX,
    BODY_ATOMS_MIN,
    INPUT_BYTES_MAX,
    PROFILE_ID,
    RULES_MAX,
    SOURCE_BYTES_MAX,
};
use serde_json::Value;

use crate::support::fixture_text;

/// The profile contract, parsed.
fn profile_contract() -> Value {
    let text = fixture_text("contracts/profile.json").expect("the profile contract is readable");
    serde_json::from_str(&text).expect("the profile contract is JSON")
}

/// A contract field that must be present.
///
/// A missing field is a failure rather than a default: the comparison would
/// otherwise pass against a value the contract does not state.
fn required<T>(value: Option<T>, field: &str) -> T {
    // `let ... else` keeps the panic out of a combinator closure, which is the
    // shape Whitaker's `no_unwrap_or_else_panic` targets, while still naming
    // the missing field.
    let Some(found) = value else {
        panic!("contracts/profile.json has no `{field}`");
    };
    found
}

/// A string member that must be present.
fn required_text(value: &Value) -> &str {
    // As with `required`, `let ... else` keeps the panic out of a combinator
    // closure, which is the shape Whitaker targets.
    let Some(text) = value.as_str() else {
        panic!("a schema enum member is not a string");
    };
    text
}

/// A JSON number that a `usize` constant is compared against.
///
/// `field` names the contract field in the failure, so a missing or non-integer
/// value says which field is wrong rather than only that one is.
fn as_usize(value: &Value, field: &str) -> usize {
    let Some(number) = value.as_u64() else {
        panic!("the contract field `{field}` is not a non-negative integer");
    };
    usize::try_from(number).expect("a contract count fits a usize")
}

#[test]
fn the_profile_identifier_agrees_with_the_contract() {
    let contract = profile_contract();

    assert_eq!(
        contract.get("id").and_then(Value::as_str),
        Some(PROFILE_ID),
        "the profile identifier in src/profile.rs must equal contracts/profile.json's `id`"
    );
}

#[test]
fn the_source_limit_agrees_with_the_contract() {
    let contract = profile_contract();
    let limit = required(
        contract
            .get("limits")
            .and_then(|limits| limits.get("source_bytes")),
        "limits.source_bytes",
    );

    assert_eq!(
        as_usize(limit, "limits.source_bytes"),
        SOURCE_BYTES_MAX,
        "the source limit in src/profile.rs must equal the contract's"
    );
}

#[test]
fn the_input_limit_agrees_with_the_contract() {
    let contract = profile_contract();
    let limit = required(
        contract
            .get("limits")
            .and_then(|limits| limits.get("input_bytes")),
        "limits.input_bytes",
    );

    assert_eq!(
        as_usize(limit, "limits.input_bytes"),
        INPUT_BYTES_MAX,
        "the input limit in src/profile.rs must equal the contract's"
    );
}

#[test]
fn the_rule_and_body_bounds_agree_with_the_contract() {
    let contract = profile_contract();
    let rules = required(contract.get("rules"), "rules");
    let field = |name: &str| required(rules.get(name), name);

    assert_eq!(
        as_usize(field("max"), "rules.max"),
        RULES_MAX,
        "the rule limit in src/profile.rs must equal the contract's"
    );
    assert_eq!(
        as_usize(field("body_min"), "rules.body_min"),
        BODY_ATOMS_MIN,
        "the body minimum in src/profile.rs must equal the contract's"
    );
    assert_eq!(
        as_usize(field("body_max"), "rules.body_max"),
        BODY_ATOMS_MAX,
        "the body maximum in src/profile.rs must equal the contract's"
    );
}

/// The policy IR schema, parsed.
fn policy_schema() -> Value {
    let text = fixture_text("contracts/policy.schema.json").expect("the schema is readable");
    serde_json::from_str(&text).expect("the schema is JSON")
}

#[test]
fn the_atom_names_agree_with_the_profile() {
    // The profile's `atoms` is a JSON object, whose member order carries no
    // meaning and which serde_json returns alphabetically. Its *set* of names
    // is the contract; the order is fixed by the schema's `enum`, which the
    // next test compares as a sequence.
    let contract = profile_contract();
    let atoms = required(contract.get("atoms").and_then(Value::as_object), "atoms");
    let mut names: Vec<&str> = atoms.keys().map(String::as_str).collect();
    let mut expected = polean::ir::ATOM_NAMES.to_vec();
    names.sort_unstable();
    expected.sort_unstable();

    assert_eq!(
        names, expected,
        "the atom names must equal the profile's `atoms` keys"
    );
}

#[test]
fn the_schema_restates_the_atom_names_in_the_same_order() {
    let schema = policy_schema();
    let names: Vec<&str> = schema
        .pointer("/properties/rules/items/items/enum")
        .and_then(Value::as_array)
        .expect("the schema has a rule atom `enum`")
        .iter()
        .map(required_text)
        .collect();

    assert_eq!(
        names,
        polean::ir::ATOM_NAMES.to_vec(),
        "the schema's atom enum, in order, must equal the profile's atom names"
    );
}

#[test]
fn the_enum_and_its_names_agree_with_the_profile() {
    // `Atom::ALL` is the value set; `name_str` is what the encoder writes. The
    // contract fixes both, so both are compared with it.
    let by_value: Vec<&str> = polean::ir::Atom::ALL
        .iter()
        .map(|atom| atom.name_str())
        .collect();

    assert_eq!(
        by_value,
        polean::ir::ATOM_NAMES.to_vec(),
        "every atom's name must appear, in the same order, in ATOM_NAMES"
    );
}

#[test]
fn the_schema_bounds_agree_with_the_profile() {
    let contract = profile_contract();
    let schema = policy_schema();
    let limit = |pointer: &str| {
        schema
            .pointer(pointer)
            .unwrap_or_else(|| panic!("the schema has no `{pointer}`"))
    };
    let rule_max = contract
        .get("rules")
        .and_then(|rules| rules.get("max"))
        .expect("the profile has `rules.max`");

    assert_eq!(
        as_usize(limit("/properties/rules/maxItems"), "rules.maxItems"),
        as_usize(rule_max, "rules.max"),
        "the schema's rule bound must equal the profile's"
    );
    assert_eq!(
        as_usize(
            limit("/properties/rules/items/minItems"),
            "rules.items.minItems"
        ),
        polean::profile::BODY_ATOMS_MIN,
        "the schema's body minimum must equal the profile's"
    );
    assert_eq!(
        as_usize(
            limit("/properties/rules/items/maxItems"),
            "rules.items.maxItems"
        ),
        polean::profile::BODY_ATOMS_MAX,
        "the schema's body maximum must equal the profile's"
    );
    assert_eq!(
        limit("/properties/profile/const").as_str(),
        Some(polean::profile::PROFILE_ID),
        "the schema's profile constant must equal the profile identifier"
    );
}
