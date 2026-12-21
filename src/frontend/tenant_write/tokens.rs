//! The header constants and byte-token table of `polean.tenant-write.v0`.
//!
//! The header constants name the fixed package, import, rule name, and default
//! value. The token table spells each registered atom as the exact bytes the
//! canonical renderer emits. It is written here independently of the operand
//! shape table in [`super::atoms`] and of `contracts/profile.json`, so a
//! contract test can show that all three agree rather than one deriving from
//! another.
//!
//! Every byte in both tables is printable ASCII, and no token contains `#`,
//! which is what lets the verified recognizer wrapper's whole-source
//! conclusions apply to every rendered policy.

use crate::ir::Atom;

/// The package name the profile admits.
pub(super) const PACKAGE: &str = "authz";
/// The import path the profile admits.
pub(super) const IMPORT: &str = "rego.v1";
/// The rule name the profile's entrypoint names.
pub(super) const RULE_NAME: &str = "allow";
/// The value the profile's default rule assigns.
pub(super) const DEFAULT: bool = false;

/// The token for a boolean true.
const TRUE: &[u8] = b"true";
/// The token for a boolean false.
const FALSE: &[u8] = b"false";
/// The token the default rule assigns.
const DEFAULT_TOKEN: &[u8] = if DEFAULT { TRUE } else { FALSE };

/// The bytes of the package name.
const PACKAGE_BYTES: &[u8] = PACKAGE.as_bytes();
/// The bytes of the import path.
const IMPORT_BYTES: &[u8] = IMPORT.as_bytes();
/// The bytes of the rule name.
const RULE_NAME_BYTES: &[u8] = RULE_NAME.as_bytes();

/// The fixed header tokens, in order.
pub(super) const HEADER: [&[u8]; 8] = [
    b"package",
    PACKAGE_BYTES,
    b"import",
    IMPORT_BYTES,
    b"default",
    RULE_NAME_BYTES,
    b":=",
    DEFAULT_TOKEN,
];

/// The tokens that open one rule group.
pub(super) const RULE_OPEN: [&[u8]; 3] = [RULE_NAME_BYTES, b"if", b"{"];

/// The token that closes one rule group.
pub(super) const RULE_CLOSE: &[u8] = b"}";

/// The exact tokens of one registered atom, in canonical order.
///
/// The match is exhaustive over [`Atom`], so every atom has a token list and
/// the renderer is total.
#[must_use]
pub(super) const fn atom_tokens(atom: Atom) -> [&'static [u8]; 3] {
    match atom {
        Atom::SameTenant => [b"input.subject.tenant", b"==", b"input.resource.tenant"],
        Atom::WriteAction => [b"input.action", b"==", b"\"write\""],
        Atom::AdminRole => [b"input.subject.role", b"==", b"\"admin\""],
        Atom::OwnsResource => [b"input.subject.id", b"==", b"input.resource.owner"],
        Atom::Locked => [b"input.resource.locked", b"==", TRUE],
        Atom::Unlocked => [b"input.resource.locked", b"==", FALSE],
    }
}
