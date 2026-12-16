//! The correspondence and preservation lemmas for the tenant-write companion.
//!
//! Three groups, each proved from the definitions rather than assumed:
//!
//! - `L-ATOMS`: the request meaning agrees with the fact meaning at `alpha`, and
//!   `unlocked` is the complement of `locked`, by case analysis on all six
//!   constructors.
//! - `L-FOLDS`: the executable folds agree with the quantified declarative
//!   relations, by induction on the remaining length, with an empty body true
//!   and an empty rule list false. These are the two directions that stop a pair
//!   of constant-`false` evaluators from satisfying the contract by agreeing.
//! - `L-ABSTRACTION`: the universal `eval_request p r == eval_facts p (alpha r)`.
//!
//! The order and multiplicity results follow from the quantified meaning, so they
//! are stated over membership rather than by rewriting the sequence.

use vstd::prelude::*;

verus! {

use crate::spec::*;

/// `L-ATOMS`: the request meaning agrees with the fact meaning at `alpha`.
pub proof fn lemma_atom_preserved(atom: Atom, r: Request)
    ensures request_atom_holds(atom, r) == fact_atom_holds(atom, alpha(r)),
{
    // Case analysis over all six constructors; each is definitional.
}

/// `L-COMPLEMENT`: no request satisfies both `locked` and `unlocked`.
pub proof fn lemma_locked_unlocked_exclusive(r: Request)
    ensures !(request_atom_holds(Atom::Locked, r) && request_atom_holds(Atom::Unlocked, r)),
{
}

/// `L-COMPLEMENT` on the fact side.
pub proof fn lemma_fact_locked_unlocked_exclusive(f: Facts)
    ensures !(fact_atom_holds(Atom::Locked, f) && fact_atom_holds(Atom::Unlocked, f)),
{
}

/// `L-FOLDS`: the body fold holds exactly when every member holds.
pub proof fn lemma_eval_body_complete(holds: spec_fn(Atom) -> bool, atoms: Seq<Atom>, index: int)
    requires 0 <= index <= atoms.len(),
    ensures eval_body(holds, atoms, index) == (
        forall|i: int| index <= i < atoms.len() ==> #[trigger] holds(atoms[i])
    ),
    decreases atoms.len() - index,
{
    if index < atoms.len() {
        lemma_eval_body_complete(holds, atoms, index + 1);
    }
}

/// `L-FOLDS`: the rule fold holds exactly when some member rule holds.
pub proof fn lemma_eval_rules_complete(holds: spec_fn(Atom) -> bool, rules: Seq<Rule>, index: int)
    requires 0 <= index <= rules.len(),
    ensures eval_rules(holds, rules, index) == (
        exists|i: int|
            index <= i < rules.len() && #[trigger] rule_holds(holds, rules[i])
    ),
    decreases rules.len() - index,
{
    if index < rules.len() {
        lemma_eval_body_complete(holds, rule_atoms(rules[index]), 0);
        assert(rule_holds(holds, rules[index]) == eval_body(holds, rule_atoms(rules[index]), 0));
        lemma_eval_rules_complete(holds, rules, index + 1);
    }
}

/// `L-FOLDS`: an empty rule list evaluates false.
pub proof fn lemma_empty_policy_denies(holds: spec_fn(Atom) -> bool, policy: Policy)
    requires policy.rules.len() == 0,
    ensures !eval_rules(holds, policy.rules, 0), !policy_holds(holds, policy)
{
    lemma_eval_rules_complete(holds, policy.rules, 0);
}

/// `L-FOLDS`: an empty body evaluates true, so a head-only rule holds exactly
/// when its head holds.
pub proof fn lemma_empty_body_true(holds: spec_fn(Atom) -> bool)
    ensures eval_body(holds, seq![], 0),
{
}

/// `L-FOLDS`: the request fold agrees with the request declarative relation.
pub proof fn lemma_fold_is_declarative_request(policy: Policy, r: Request)
    ensures eval_request(policy, r) == decl_request(policy, r),
{
    lemma_eval_rules_complete(
        |atom: Atom| request_atom_holds(atom, r),
        policy.rules,
        0,
    );
}

/// `L-FOLDS`: the fact fold agrees with the fact declarative relation.
pub proof fn lemma_fold_is_declarative_facts(policy: Policy, f: Facts)
    ensures eval_facts(policy, f) == decl_facts(policy, f),
{
    lemma_eval_rules_complete(|atom: Atom| fact_atom_holds(atom, f), policy.rules, 0);
}

/// Lift a pointwise-equal atom function through the body fold.
pub proof fn lemma_eval_body_congr(
    atoms: Seq<Atom>,
    left: spec_fn(Atom) -> bool,
    right: spec_fn(Atom) -> bool,
    index: int,
)
    requires
        0 <= index <= atoms.len(),
        forall|i: int| index <= i < atoms.len() ==> #[trigger] left(atoms[i]) == right(atoms[i]),
    ensures eval_body(left, atoms, index) == eval_body(right, atoms, index),
    decreases atoms.len() - index,
{
    if index < atoms.len() {
        lemma_eval_body_congr(atoms, left, right, index + 1);
    }
}

/// Lift a pointwise-equal atom function through the rule fold.
pub proof fn lemma_eval_rules_congr(
    rules: Seq<Rule>,
    left: spec_fn(Atom) -> bool,
    right: spec_fn(Atom) -> bool,
    index: int,
)
    requires
        0 <= index <= rules.len(),
        forall|atom: Atom| #[trigger] left(atom) == right(atom),
    ensures eval_rules(left, rules, index) == eval_rules(right, rules, index),
    decreases rules.len() - index,
{
    if index < rules.len() {
        lemma_eval_body_congr(rule_atoms(rules[index]), left, right, 0);
        lemma_eval_rules_congr(rules, left, right, index + 1);
    }
}

/// `L-ABSTRACTION`: evaluation is preserved by the abstraction.
///
/// The statement is unconditional. Tenant equality is computed inside `alpha`
/// and is never a premise, so the theorem covers cross-tenant requests as
/// readily as same-tenant ones.
pub proof fn abstraction_preserves(policy: Policy, r: Request)
    ensures eval_request(policy, r) == eval_facts(policy, alpha(r)),
{
    lemma_eval_rules_congr(
        policy.rules,
        |atom: Atom| request_atom_holds(atom, r),
        |atom: Atom| fact_atom_holds(atom, alpha(r)),
        0,
    );
}

/// The declarative form of `L-ABSTRACTION`.
pub proof fn declarative_abstraction_preserves(policy: Policy, r: Request)
    ensures decl_request(policy, r) == decl_facts(policy, alpha(r)),
{
    abstraction_preserves(policy, r);
    lemma_fold_is_declarative_request(policy, r);
    lemma_fold_is_declarative_facts(policy, alpha(r));
}

/// `L-EXTENSIONAL`: whether a body holds depends only on which atoms it
/// contains, so duplicating or reordering atoms cannot change the decision.
///
/// The premise is membership equivalence between the two bodies, not a positional
/// comparison, so it is stated over `occurs` rather than by rewriting a sequence.
pub proof fn lemma_body_holds_by_members(
    holds: spec_fn(Atom) -> bool,
    left: Seq<Atom>,
    right: Seq<Atom>,
)
    requires same_members(left, right),
    ensures body_holds(holds, left) == body_holds(holds, right),
{
    if body_holds(holds, left) {
        assert forall|i: int| 0 <= i < right.len() implies #[trigger] holds(right[i]) by {
            let atom = right[i];
            assert(occurs(atom, right));
            assert(occurs(atom, left));
            let j = choose|j: int| 0 <= j < left.len() && left[j] == atom;
            assert(#[trigger] holds(left[j]));
        }
    }
    if body_holds(holds, right) {
        assert forall|i: int| 0 <= i < left.len() implies #[trigger] holds(left[i]) by {
            let atom = left[i];
            assert(occurs(atom, left));
            assert(occurs(atom, right));
            let j = choose|j: int| 0 <= j < right.len() && right[j] == atom;
            assert(#[trigger] holds(right[j]));
        }
    }
}

}
