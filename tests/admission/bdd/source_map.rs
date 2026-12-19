//! The `Then` steps about an admitted policy's diagnostic source map.

use polean::frontend::tenant_write::Admitted;
use rstest_bdd_macros::then;

use super::{AdmissionState, recorded_source, then::recorded_outcome};
use crate::support::Outcome;

/// The outcome as an admission, or a failure naming what happened instead.
fn admitted_outcome(state: &AdmissionState) -> Result<Admitted, String> {
    match recorded_outcome(state)? {
        Outcome::Admitted(admitted) => Ok(admitted),
        other => Err(format!("the source was not admitted: {other:?}")),
    }
}

/// The source map has one rule entry per rule and one span per atom.
#[then("the source map has one rule entry per rule and one span per atom")]
fn source_map_aligns_with_policy(state: &AdmissionState) -> Result<(), String> {
    let admitted = admitted_outcome(state)?;
    let rules = admitted.policy().rules();
    let maps = admitted.source_map().rules();
    if rules.len() != maps.len() {
        return Err(format!(
            "the source map has {} rule entries for {} rules",
            maps.len(),
            rules.len()
        ));
    }
    for (index, (rule, map)) in rules.iter().zip(maps).enumerate() {
        if rule.atoms().len() != map.atoms().len() {
            return Err(format!(
                "rule {index} has {} atom spans for {} atoms",
                map.atoms().len(),
                rule.atoms().len()
            ));
        }
    }
    Ok(())
}

/// The only atom's span covers exactly the comparison.
#[then("the atom span covers exactly the comparison")]
fn atom_span_covers_comparison(state: &AdmissionState) -> Result<(), String> {
    let admitted = admitted_outcome(state)?;
    let source = recorded_source(state)?;
    let comparison = state
        .comparison
        .with_ref(String::clone)
        .ok_or_else(|| "no comparison was recorded before the assertion".to_owned())?;
    let offset = source
        .find(&comparison)
        .ok_or_else(|| format!("the source does not contain `{comparison}`"))?;
    let expected_end = offset
        .checked_add(comparison.len())
        .ok_or_else(|| "the comparison range overflows".to_owned())?;
    let maps = admitted.source_map().rules();
    let [rule] = maps else {
        return Err(format!("expected one rule map, got {} entries", maps.len()));
    };
    let [span] = rule.atoms() else {
        return Err(format!(
            "expected one atom span, got {} spans",
            rule.atoms().len()
        ));
    };
    let actual = (
        usize::try_from(span.start()).ok(),
        usize::try_from(span.end()).ok(),
    );
    if actual != (Some(offset), Some(expected_end)) {
        return Err(format!(
            "the atom span is [{}..{}), expected the comparison [{offset}..{expected_end})",
            span.start(),
            span.end()
        ));
    }
    Ok(())
}

/// The two admitted sources have different source maps.
#[then("the two source maps differ")]
fn source_maps_differ(state: &AdmissionState) -> Result<(), String> {
    let first = admitted_outcome(state)?;
    let second = match state.other_outcome.with_ref(Clone::clone) {
        Some(Outcome::Admitted(admitted)) => admitted,
        Some(other) => return Err(format!("the second source was not admitted: {other:?}")),
        None => return Err("no second outcome was recorded before admission".to_owned()),
    };
    if first.source_map() == second.source_map() {
        return Err("the two source maps are equal".to_owned());
    }
    Ok(())
}
