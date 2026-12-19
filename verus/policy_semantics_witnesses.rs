//! Concrete witnesses that keep the companion specification from being vacuous.
//!
//! A universal statement is satisfied by a specification nobody can inhabit, so
//! these witnesses exhibit, over the model: both outcomes of every atom; a policy
//! that allows and one that denies; a policy that allows and one that denies the
//! same request once an atom is removed; two distinct requests with one
//! abstraction; and a body holding both `locked` and `unlocked`.
//!
//! Each decision is discharged through the fold lemmas over a hand-authored
//! request and policy, so a witness cannot be satisfied by assuming the fold's
//! own value. The witnesses establish non-vacuity and information loss; they do
//! not establish full fact-vector coverage, which is 2.2.2's obligation.

use vstd::prelude::*;

verus! {

use crate::spec::*;
use crate::lemmas::*;

/// The atom function of a concrete request, as a specification closure.
pub open spec fn request_atoms_of(r: Request) -> spec_fn(Atom) -> bool {
    |atom: Atom| request_atom_holds(atom, r)
}

/// `L-WITNESSES`: the baseline allows the same-tenant administrator write.
pub proof fn lemma_baseline_allows()
    ensures eval_request(baseline(), same_tenant_admin()),
{
    let r = same_tenant_admin();
    let rule = Rule { head: Atom::SameTenant, tail: seq![Atom::WriteAction, Atom::AdminRole] };
    let rules = seq![
        rule,
        Rule {
            head: Atom::SameTenant,
            tail: seq![Atom::WriteAction, Atom::OwnsResource, Atom::Unlocked],
        },
    ];
    assert(rules == baseline().rules);
    lemma_eval_body_complete(request_atoms_of(r), rule_atoms(rule), 0);
    lemma_eval_rules_complete(request_atoms_of(r), rules, 0);
}

/// `L-WITNESSES`: the baseline allows the same-tenant owner write of an unlocked
/// resource, through its second rule.
pub proof fn lemma_baseline_allows_owner()
    ensures eval_request(baseline(), owner_unlocked()),
{
    let r = owner_unlocked();
    let rules = baseline().rules;
    lemma_fold_is_declarative_request(baseline(), r);
    lemma_eval_body_complete(request_atoms_of(r), rule_atoms(rules[0]), 0);
    lemma_eval_body_complete(request_atoms_of(r), rule_atoms(rules[1]), 0);
    assert(rules[1].head == Atom::SameTenant);
    assert(rule_holds(request_atoms_of(r), rules[1]));
}

/// `L-WITNESSES`: the baseline denies the cross-tenant administrator write.
pub proof fn lemma_baseline_denies_cross_tenant()
    ensures !eval_request(baseline(), cross_tenant_admin()),
{
    let r = cross_tenant_admin();
    let rules = baseline().rules;
    lemma_eval_body_complete(request_atoms_of(r), rule_atoms(rules[0]), 0);
    lemma_eval_body_complete(request_atoms_of(r), rule_atoms(rules[1]), 0);
    lemma_eval_rules_complete(request_atoms_of(r), rules, 0);
}

/// `L-WITNESSES`: the weakened rule allows the cross-tenant write the baseline
/// denies. This is the tenant guard's contribution, as a semantic example.
pub proof fn lemma_weakened_allows_cross_tenant()
    ensures
        eval_request(weakened_admin(), cross_tenant_admin()),
        !eval_request(baseline(), cross_tenant_admin()),
{
    lemma_baseline_denies_cross_tenant();
    let r = cross_tenant_admin();
    let p = weakened_admin();
    lemma_eval_body_complete(request_atoms_of(r), rule_atoms(p.rules[0]), 0);
    lemma_eval_rules_complete(request_atoms_of(r), p.rules, 0);
}

/// `L-WITNESSES`: the empty policy denies every request, universally.
pub proof fn lemma_empty_policy_denies_everything(r: Request)
    ensures !eval_request(empty_policy(), r),
{
    lemma_empty_policy_denies(request_atoms_of(r), empty_policy());
}

/// `L-COMPLEMENT`: a body with both `locked` and `unlocked` denies.
///
/// The two atoms cannot both hold, so the conjunction of the body's fold is
/// false. The contradiction is Boolean negation, not a consistency premise
/// excluding requests.
pub proof fn lemma_contradictory_denies(r: Request)
    ensures !eval_request(contradictory(), r),
{
    lemma_fold_is_declarative_request(contradictory(), r);
    lemma_locked_unlocked_exclusive(r);
    let atoms = seq![Atom::Locked, Atom::Unlocked];
    lemma_eval_body_complete(request_atoms_of(r), atoms, 0);
    assert(rule_atoms(contradictory().rules[0]) == atoms);
    assert(decl_request(contradictory(), r) == (
        exists|i: int| 0 <= i < contradictory().rules.len()
            && #[trigger] rule_holds(request_atoms_of(r), contradictory().rules[i])
    ));
    if decl_request(contradictory(), r) {
        let i = choose|i: int|
            0 <= i < contradictory().rules.len()
                && #[trigger] rule_holds(request_atoms_of(r), contradictory().rules[i]);
        assert(i == 0);
        assert(rule_holds(request_atoms_of(r), contradictory().rules[0]) == body_holds(request_atoms_of(r), atoms));
        assert(#[trigger] request_atoms_of(r)(atoms[0]));
        assert(#[trigger] request_atoms_of(r)(atoms[1]));
        assert(request_atom_holds(Atom::Locked, r));
        assert(request_atom_holds(Atom::Unlocked, r));
        assert(false);
    }
}

/// `L-WITNESSES`: two distinct requests share one abstraction.
pub proof fn lemma_alpha_collision()
    ensures
        alpha(same_tenant_admin()) == alpha(colliding_admin()),
        same_tenant_admin() != colliding_admin(),
{
}

/// `L-WITNESSES`: the colliding request decides the same, because the atoms it
/// differs on are ones the baseline does not observe.
pub proof fn lemma_alpha_collision_agrees()
    ensures
        eval_request(baseline(), same_tenant_admin())
            == eval_request(baseline(), colliding_admin()),
{
    abstraction_preserves(baseline(), same_tenant_admin());
    abstraction_preserves(baseline(), colliding_admin());
}

/// `L-WITNESSES`: both outcomes for every atom, over concrete requests.
pub proof fn lemma_atom_witnesses()
    ensures
        request_atom_holds(Atom::SameTenant, same_tenant_admin()),
        !request_atom_holds(Atom::SameTenant, cross_tenant_admin()),
        request_atom_holds(Atom::WriteAction, same_tenant_admin()),
        !request_atom_holds(Atom::WriteAction, member_read()),
        request_atom_holds(Atom::AdminRole, same_tenant_admin()),
        !request_atom_holds(Atom::AdminRole, member_read()),
        !request_atom_holds(Atom::OwnsResource, same_tenant_admin()),
        request_atom_holds(Atom::OwnsResource, owner_unlocked()),
        request_atom_holds(Atom::Locked, same_tenant_admin()),
        !request_atom_holds(Atom::Locked, owner_unlocked()),
        !request_atom_holds(Atom::Unlocked, same_tenant_admin()),
        request_atom_holds(Atom::Unlocked, owner_unlocked()),
{
}

/// `L-SHAPE`: a rule's atom projection is never empty, for any head and tail.
pub proof fn lemma_rule_atoms_nonempty(rule: Rule)
    ensures rule_atoms(rule).len() > 0,
{
}

}
