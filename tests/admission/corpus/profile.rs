//! The parts of `contracts/profile.json` the harness reads.
//!
//! The contract is a machine-readable input, so it is read strictly: a missing
//! key, a mistyped value, or an atom that is not a non-empty string is an error
//! rather than something quietly defaulted. Only the sections the property
//! generator and the corpus tests need are decoded here, so this reader neither
//! claims nor widens the contract's other sections.
//!
//! The atoms are keyed by their canonical source text. The property generator's
//! source assembler reads that table, so the contract is its single source of
//! truth (D13). The production walk deliberately does not: it carries its own
//! hand-written shape table in
//! [`polean::frontend::tenant_write`], so the two conjuncts cannot agree on a
//! wrong text-to-name association by sharing it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value as Json};

/// The subset of the profile the walk enforces.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    /// The only package the module may declare.
    pub package: String,
    /// The only import the module may declare, written dot-separated.
    pub import: String,
    /// The rule the profile's entrypoint names, without its package path.
    pub rule_name: String,
    /// The only value the default rule may assign.
    pub default: bool,
    /// The fewest non-default rules a module may declare.
    pub rule_min: usize,
    /// The most non-default rules a module may declare.
    pub rule_max: usize,
    /// The fewest literals one rule body may declare.
    pub body_min: usize,
    /// The most literals one rule body may declare.
    pub body_max: usize,
    /// Every registered atom, keyed by its canonical source text.
    pub atoms: BTreeMap<String, String>,
}

impl Profile {
    /// The registered atom names, without their canonical texts.
    #[must_use]
    pub fn atom_names(&self) -> BTreeSet<String> { self.atoms.values().cloned().collect() }

    /// The canonical source text registered for `name`, if there is one.
    ///
    /// The contract keys the table by canonical text, so this reverses it. The
    /// recognizer renders tokens from the contract rather than from a table of
    /// its own (D13), which is why the lookup lives here.
    #[must_use]
    pub fn atom_text(&self, name: &str) -> Option<&str> {
        self.atoms
            .iter()
            .find(|(_, registered)| registered.as_str() == name)
            .map(|(canonical, _)| canonical.as_str())
    }
}

/// A member name of a contract object.
#[derive(Clone, Copy)]
struct Member(&'static str);

impl Member {
    /// Read this required member from `map`.
    fn get(self, map: &Map<String, Json>) -> Result<&Json, String> {
        map.get(self.0)
            .ok_or_else(|| format!("the profile has no `{}` key", self.0))
    }

    /// Read this member as a string.
    fn string(self, map: &Map<String, Json>) -> Result<&str, String> {
        self.get(map)?
            .as_str()
            .ok_or_else(|| format!("`{}` is not a string", self.0))
    }

    /// Read this member as a boolean.
    fn boolean(self, map: &Map<String, Json>) -> Result<bool, String> {
        self.get(map)?
            .as_bool()
            .ok_or_else(|| format!("`{}` is not a boolean", self.0))
    }

    /// Read this member as a non-negative platform count.
    fn count(self, map: &Map<String, Json>) -> Result<usize, String> {
        let value = self
            .get(map)?
            .as_u64()
            .ok_or_else(|| format!("`{}` is not a non-negative integer", self.0))?;
        usize::try_from(value).map_err(|error| format!("`{}` is too large: {error}", self.0))
    }
}

/// A diagnostic label for a JSON object's role in the contract.
#[derive(Clone, Copy)]
struct Label(&'static str);

/// Read the contract's enforceable subset.
///
/// # Errors
///
/// Returns a description of the first missing, mistyped, or contradictory key.
pub fn profile(text: &str) -> Result<Profile, String> {
    let value: Json =
        serde_json::from_str(text).map_err(|error| format!("the profile is not JSON: {error}"))?;
    profile_of(object(&value, Label("the profile"))?)
}

/// Read the profile from its root object.
fn profile_of(root: &Map<String, Json>) -> Result<Profile, String> {
    // The reads keep the contract's original diagnostic order: the `rules`
    // object, the package, the import, entrypoint and default, the four counts,
    // then the atoms, so a contract with several faults reports the same first one.
    let rules = object(Member("rules").get(root)?, Label("`rules`"))?;
    let package = Member("package").string(root)?;
    let (import, rule_name, default) = import_entrypoint_default(root, package)?;
    let ((rule_min, rule_max), (body_min, body_max)) = rule_limits(rules)?;
    let atoms = atoms(root)?;
    Ok(Profile {
        package: package.to_owned(),
        import,
        rule_name,
        default,
        rule_min,
        rule_max,
        body_min,
        body_max,
        atoms,
    })
}

/// A lower and an upper bound on a count.
type Bounds = (usize, usize);

/// Read the rule-count and body-length bounds as `(min, max)` pairs.
fn rule_limits(rules: &Map<String, Json>) -> Result<(Bounds, Bounds), String> {
    Ok((
        count_pair(rules, Member("min"), Member("max"))?,
        count_pair(rules, Member("body_min"), Member("body_max"))?,
    ))
}

/// Read a lower and an upper count member.
fn count_pair(map: &Map<String, Json>, low: Member, high: Member) -> Result<Bounds, String> {
    Ok((low.count(map)?, high.count(map)?))
}

/// Read the import, the entrypoint's rule name and the default rule's value.
fn import_entrypoint_default(
    root: &Map<String, Json>,
    package: &str,
) -> Result<(String, String, bool), String> {
    let import = Member("import").string(root)?.to_owned();
    let rule = rule_name(Member("entrypoint").string(root)?, package)?;
    Ok((import, rule, Member("default").boolean(root)?))
}

/// Read the rule name from the entrypoint's `data.<package>.<rule>` path.
fn rule_name(entrypoint: &str, package: &str) -> Result<String, String> {
    let path = entrypoint
        .strip_prefix("data.")
        .ok_or_else(|| format!("the entrypoint `{entrypoint}` is not a `data.` path"))?;
    let suffix = path
        .strip_prefix(package)
        .and_then(|rest| rest.strip_prefix('.'))
        .ok_or_else(|| format!("the entrypoint `{entrypoint}` is not under `data.{package}`"))?;
    if suffix.is_empty() || suffix.contains('.') {
        return Err(format!(
            "the entrypoint `{entrypoint}` does not name one rule in `{package}`"
        ));
    }
    Ok(suffix.to_owned())
}

/// Read the atom table, rejecting an empty text or name.
fn atoms(root: &Map<String, Json>) -> Result<BTreeMap<String, String>, String> {
    let table = object(Member("atoms").get(root)?, Label("`atoms`"))?;
    let mut atoms = BTreeMap::new();
    for (name, value) in table {
        let canonical = value
            .as_str()
            .ok_or_else(|| format!("atom `{name}` is not a string"))?;
        if name.is_empty() || canonical.is_empty() {
            return Err("an atom name or text is empty".to_owned());
        }
        if let Some(previous) = atoms.insert(canonical.to_owned(), name.clone()) {
            return Err(format!(
                "atoms `{previous}` and `{name}` share the canonical text `{canonical}`"
            ));
        }
    }
    Ok(atoms)
}

/// Read a JSON object.
fn object(value: &Json, what: Label) -> Result<&Map<String, Json>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{} is not a JSON object", what.0))
}
