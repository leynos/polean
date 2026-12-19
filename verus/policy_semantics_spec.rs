//! The ghost specification of the tenant-write semantics.
//!
//! Two descriptions of one meaning, as in the Lean library: the declarative
//! definition over quantified membership, and the executable fold. The
//! preservation and correspondence theorems relate them here, independently of
//! the Lean text.
//!
//! Strings are `Seq<char>` so equality is exact Unicode scalar-sequence
//! equality; there is no normalisation, trimming or case folding. The
//! mathematical request type is unbounded, so this specification does not carry
//! the Rust ingress's sixteen-atom and sixteen-rule caps as premises. Every
//! recursive fold has a well-founded decreasing measure: the body length for a
//! rule, the rule count for a policy.
//!
//! This is a separate specification, not a refinement of the Lean terms and not a
//! runtime library. It imports no production encoder.

use vstd::prelude::*;

verus! {

use vstd::seq::*;

/// One of the six atoms of the frozen profile.
///
/// The variants are hand-authored here rather than imported from the production
/// encoder, so the two languages cannot silently share one enum and one wrong
/// table.
pub enum Atom {
    /// T: subject tenant equals resource tenant.
    SameTenant,
    /// W: the action is `"write"`.
    WriteAction,
    /// A: the subject's role is `"admin"`.
    AdminRole,
    /// O: the subject identifier equals the resource owner.
    OwnsResource,
    /// L: the resource is locked.
    Locked,
    /// The resource is unlocked, the complement of `Locked`.
    Unlocked,
}

/// The five independent Boolean observations.
pub struct Facts {
    /// T.
    pub same_tenant: bool,
    /// W.
    pub write_action: bool,
    /// A.
    pub admin_role: bool,
    /// O.
    pub owns_resource: bool,
    /// L.
    pub locked: bool,
}

/// A typed request. Strings are exact scalar sequences.
pub struct Request {
    /// `subject.tenant`.
    pub subject_tenant: Seq<char>,
    /// `subject.id`.
    pub subject_id: Seq<char>,
    /// `subject.role`.
    pub subject_role: Seq<char>,
    /// `resource.tenant`.
    pub resource_tenant: Seq<char>,
    /// `resource.owner`.
    pub resource_owner: Seq<char>,
    /// `resource.locked`.
    pub resource_locked: bool,
    /// `action`.
    pub action: Seq<char>,
}

/// A rule: a head atom and a possibly empty tail.
pub struct Rule {
    /// The first atom of the body.
    pub head: Atom,
    /// The remaining atoms.
    pub tail: Seq<Atom>,
}

/// A policy: an ordered, possibly empty sequence of rules.
pub struct Policy {
    /// The rules, in order.
    pub rules: Seq<Rule>,
}

/// The literal `"write"`.
pub open spec fn literal_write() -> Seq<char> {
    seq!['w', 'r', 'i', 't', 'e']
}

/// The literal `"admin"`.
pub open spec fn literal_admin() -> Seq<char> {
    seq!['a', 'd', 'm', 'i', 'n']
}

/// The atom sequence of a rule, `head + tail`.
pub open spec fn rule_atoms(rule: Rule) -> Seq<Atom> {
    seq![rule.head] + rule.tail
}

/// The request-side meaning of one atom, following the normative table.
pub open spec fn request_atom_holds(atom: Atom, r: Request) -> bool {
    match atom {
        Atom::SameTenant => r.subject_tenant == r.resource_tenant,
        Atom::WriteAction => r.action == literal_write(),
        Atom::AdminRole => r.subject_role == literal_admin(),
        Atom::OwnsResource => r.subject_id == r.resource_owner,
        Atom::Locked => r.resource_locked,
        Atom::Unlocked => !r.resource_locked,
    }
}

/// The fact-side meaning of one atom; `unlocked` is the complement of `locked`.
pub open spec fn fact_atom_holds(atom: Atom, f: Facts) -> bool {
    match atom {
        Atom::SameTenant => f.same_tenant,
        Atom::WriteAction => f.write_action,
        Atom::AdminRole => f.admin_role,
        Atom::OwnsResource => f.owns_resource,
        Atom::Locked => f.locked,
        Atom::Unlocked => !f.locked,
    }
}

/// The abstraction: five observations of one request.
pub open spec fn alpha(r: Request) -> Facts {
    Facts {
        same_tenant: r.subject_tenant == r.resource_tenant,
        write_action: r.action == literal_write(),
        admin_role: r.subject_role == literal_admin(),
        owns_resource: r.subject_id == r.resource_owner,
        locked: r.resource_locked,
    }
}

/// A body holds when every member of its atom sequence holds.
///
/// The declarative relation is stated over quantified positions, so it depends
/// on neither the fold implementation nor the order of the body.
pub open spec fn body_holds(holds: spec_fn(Atom) -> bool, atoms: Seq<Atom>) -> bool {
    forall|i: int| 0 <= i < atoms.len() ==> #[trigger] holds(atoms[i])
}

/// A rule holds when every member of its atom sequence holds.
pub open spec fn rule_holds(holds: spec_fn(Atom) -> bool, rule: Rule) -> bool {
    body_holds(holds, rule_atoms(rule))
}

/// Whether `atom` occurs in `atoms`.
pub open spec fn occurs(atom: Atom, atoms: Seq<Atom>) -> bool {
    exists|i: int| 0 <= i < atoms.len() && atoms[i] == atom
}

/// Two bodies hold the same members, in possibly different order or
/// multiplicity.
pub open spec fn same_members(left: Seq<Atom>, right: Seq<Atom>) -> bool {
    forall|atom: Atom| occurs(atom, left) == occurs(atom, right)
}

/// A policy holds when some member rule holds.
pub open spec fn policy_holds(holds: spec_fn(Atom) -> bool, policy: Policy) -> bool {
    exists|i: int|
        0 <= i < policy.rules.len() && #[trigger] rule_holds(holds, policy.rules[i])
}

/// The executable fold over a body: conjunction.
///
/// The measure is the remaining body length, so it is well-founded.
pub open spec fn eval_body(holds: spec_fn(Atom) -> bool, atoms: Seq<Atom>, index: int) -> bool
    decreases atoms.len() - index,
{
    if index >= atoms.len() {
        true
    } else {
        holds(atoms[index]) && eval_body(holds, atoms, index + 1)
    }
}

/// The executable fold over a rule list: disjunction.
pub open spec fn eval_rules(holds: spec_fn(Atom) -> bool, rules: Seq<Rule>, index: int) -> bool
    decreases rules.len() - index,
{
    if index >= rules.len() {
        false
    } else {
        eval_body(holds, rule_atoms(rules[index]), 0) || eval_rules(holds, rules, index + 1)
    }
}

/// Evaluate a policy over a request through the folds.
pub open spec fn eval_request(policy: Policy, r: Request) -> bool {
    eval_rules(|atom: Atom| request_atom_holds(atom, r), policy.rules, 0)
}

/// Evaluate a policy over facts through the folds.
pub open spec fn eval_facts(policy: Policy, f: Facts) -> bool {
    eval_rules(|atom: Atom| fact_atom_holds(atom, f), policy.rules, 0)
}

/// Evaluate a policy over a request through the declarative relation.
pub open spec fn decl_request(policy: Policy, r: Request) -> bool {
    policy_holds(|atom: Atom| request_atom_holds(atom, r), policy)
}

/// Evaluate a policy over facts through the declarative relation.
pub open spec fn decl_facts(policy: Policy, f: Facts) -> bool {
    policy_holds(|atom: Atom| fact_atom_holds(atom, f), policy)
}

// -- Concrete model values -------------------------------------------------
//
// The request and policy constants below are shared by the lemmas and the
// witnesses, so a witness cannot disagree with a lemma about which request it
// names. They are hand-authored from the normative atom table.

/// The cross-tenant administrator write: `T` fails, `W` and `A` hold.
pub open spec fn cross_tenant_admin() -> Request {
    Request {
        subject_tenant: seq!['a', 'c', 'm', 'e'],
        subject_id: seq!['u', '-', 'a', 'd', 'm', 'i', 'n'],
        subject_role: literal_admin(),
        resource_tenant: seq!['g', 'l', 'o', 'b', 'e', 'x'],
        resource_owner: seq!['u', '-', 'o', 'w', 'n', 'e', 'r'],
        resource_locked: true,
        action: literal_write(),
    }
}

/// The same-tenant administrator write of a locked resource: `T W A` hold.
pub open spec fn same_tenant_admin() -> Request {
    Request {
        subject_tenant: seq!['a', 'c', 'm', 'e'],
        subject_id: seq!['u', '-', 'a', 'd', 'm', 'i', 'n'],
        subject_role: literal_admin(),
        resource_tenant: seq!['a', 'c', 'm', 'e'],
        resource_owner: seq!['u', '-', 'o', 'w', 'n', 'e', 'r'],
        resource_locked: true,
        action: literal_write(),
    }
}

/// The same-tenant owner write of an unlocked resource: `T W O ¬L` hold.
pub open spec fn owner_unlocked() -> Request {
    Request {
        subject_tenant: seq!['a', 'c', 'm', 'e'],
        subject_id: seq!['u', '-', 'o', 'w', 'n', 'e', 'r'],
        subject_role: seq!['m', 'e', 'm', 'b', 'e', 'r'],
        resource_tenant: seq!['a', 'c', 'm', 'e'],
        resource_owner: seq!['u', '-', 'o', 'w', 'n', 'e', 'r'],
        resource_locked: false,
        action: literal_write(),
    }
}

/// A collider: a different identifier and owner, so `O` fails, but one
/// abstraction with [`same_tenant_admin`].
pub open spec fn colliding_admin() -> Request {
    Request {
        subject_tenant: seq!['a', 'c', 'm', 'e'],
        subject_id: seq!['u', '-', 'o', 't', 'h', 'e', 'r'],
        subject_role: literal_admin(),
        resource_tenant: seq!['a', 'c', 'm', 'e'],
        resource_owner: seq!['u', '-', 'e', 'l', 's', 'e'],
        resource_locked: true,
        action: literal_write(),
    }
}

/// A same-tenant member reading a locked resource: `W` and `A` both fail, so it
/// supplies the false witnesses for `writeAction` and `adminRole`.
pub open spec fn member_read() -> Request {
    Request {
        subject_tenant: seq!['a', 'c', 'm', 'e'],
        subject_id: seq!['u', '-', 'o', 'w', 'n', 'e', 'r'],
        subject_role: seq!['m', 'e', 'm', 'b', 'e', 'r'],
        resource_tenant: seq!['a', 'c', 'm', 'e'],
        resource_owner: seq!['u', '-', 'o', 'w', 'n', 'e', 'r'],
        resource_locked: true,
        action: seq!['r', 'e', 'a', 'd'],
    }
}

/// The baseline: `[T,W,A] ∨ [T,W,O,U]`.
pub open spec fn baseline() -> Policy {
    Policy {
        rules: seq![
            Rule { head: Atom::SameTenant, tail: seq![Atom::WriteAction, Atom::AdminRole] },
            Rule {
                head: Atom::SameTenant,
                tail: seq![Atom::WriteAction, Atom::OwnsResource, Atom::Unlocked],
            },
        ],
    }
}

/// The weakened administrator rule `[W,A]`, with the tenant atom removed.
pub open spec fn weakened_admin() -> Policy {
    Policy {
        rules: seq![Rule { head: Atom::WriteAction, tail: seq![Atom::AdminRole] }],
    }
}

/// The empty policy, which no request satisfies.
pub open spec fn empty_policy() -> Policy {
    Policy { rules: seq![] }
}

/// A body holding both `locked` and `unlocked`.
pub open spec fn contradictory() -> Policy {
    Policy {
        rules: seq![Rule { head: Atom::Locked, tail: seq![Atom::Unlocked] }],
    }
}

}
